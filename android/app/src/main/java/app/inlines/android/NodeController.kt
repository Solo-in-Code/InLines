// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import android.provider.Settings
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import app.inlines.core.Device
import app.inlines.core.EventListener
import app.inlines.core.FileVersion
import app.inlines.core.InLinesException
import app.inlines.core.InLinesNode
import app.inlines.core.NodeEvent
import app.inlines.core.NodeSettings
import app.inlines.core.Vault
import app.inlines.core.VaultFile
import app.inlines.core.VaultOffer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.Executors

data class UiState(
    val ready: Boolean = false,
    val startupError: String? = null,
    val running: Boolean = false,
    val deviceId: String = "",
    val shortDeviceId: String = "",
    val deviceName: String = "",
    val devices: List<Device> = emptyList(),
    val vaults: List<Vault> = emptyList(),
    val files: Map<String, List<VaultFile>> = emptyMap(),
    val offers: List<VaultOffer> = emptyList(),
    val settings: NodeSettings? = null,
    val port: UShort? = null,
    val addresses: List<String> = emptyList(),
    /** Folders on this phone that no vault uses any more (after "Stop synchronizing"). */
    val unusedFolders: List<UnusedFolder> = emptyList(),
    val notice: String? = null,
)

data class UnusedFolder(val name: String, val path: String, val databases: Int)

/**
 * Owns the single [InLinesNode] of the process. Every core call runs on one
 * background thread; the UI observes [state].
 */
class NodeController(private val context: Context) : DefaultLifecycleObserver {
    private val io = Executors.newSingleThreadExecutor { r -> Thread(r, "inlines-core") }.asCoroutineDispatcher()
    private val scope = CoroutineScope(SupervisorJob() + io)
    private val _state = MutableStateFlow(UiState())
    val state: StateFlow<UiState> = _state

    private var node: InLinesNode? = null
    private var multicastLock: WifiManager.MulticastLock? = null
    private var stopJob: Job? = null
    private var visible = false
    private var pinned = false

    /** Private folder whose sub-folders are vaults (exposed by VaultDocumentsProvider). */
    val vaultsRoot: File get() = File(context.filesDir, "vaults").apply { mkdirs() }

    private val listener = object : EventListener {
        override fun onEvent(event: NodeEvent) {
            when (event) {
                is NodeEvent.DevicePaired -> notice(str(R.string.paired_with, event.name))
                is NodeEvent.ConflictCreated -> notice(str(R.string.conflict_notice, event.name, event.conflictName))
                else -> {}
            }
            refresh()
        }
    }

    fun open() = scope.launch {
        if (node != null) return@launch
        try {
            val name = Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)
                ?: "${Build.MANUFACTURER} ${Build.MODEL}"
            val dataDir = File(context.noBackupFilesDir, "node").apply { mkdirs() }
            node = InLinesNode(dataDir.absolutePath, name, KeystoreSecretStore(context), listener)
            _state.update { it.copy(ready = true) }
            startInternal()
        } catch (e: Exception) {
            _state.update { it.copy(startupError = describe(e)) }
        }
    }

    private fun startInternal() {
        val n = node ?: return
        if (_state.value.running) {
            refreshNow()
            return
        }
        if (multicastLock == null) {
            val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            multicastLock = wifi.createMulticastLock("inlines-discovery").apply { setReferenceCounted(false) }
        }
        multicastLock?.acquire()
        try {
            val port = n.start()
            _state.update { it.copy(running = true, port = port) }
        } catch (e: Exception) {
            notice(describe(e))
        }
        refreshNow()
    }

    private fun stopInternal() {
        node?.stop()
        multicastLock?.release()
        _state.update { it.copy(running = false) }
    }

    // Run while the app is visible or the background service keeps it running ([keepRunning]).
    // Otherwise finish current transfers, then stop.
    override fun onStart(owner: LifecycleOwner) {
        scope.launch {
            visible = true
            ensureRunning()
        }
    }

    override fun onStop(owner: LifecycleOwner) {
        scope.launch {
            visible = false
            if (!pinned) scheduleStop()
        }
    }

    /** Called by [SyncService]: keep synchronizing while the app is closed. */
    fun keepRunning(on: Boolean) = scope.launch {
        pinned = on
        if (on) ensureRunning() else if (!visible) scheduleStop()
    }

    private suspend fun ensureRunning() {
        stopJob?.cancel()
        stopJob = null
        if (node == null) open().join() else startInternal()
    }

    private fun scheduleStop() {
        stopJob?.cancel()
        stopJob = scope.launch {
            delay(20_000)
            if (!visible && !pinned) stopInternal()
        }
    }

    /** Called by [SyncWorker] while the app is in the background. */
    suspend fun backgroundSync() = withContext(io) {
        if (node == null) open().join()
        if (_state.value.running) return@withContext
        startInternal()
        delay(15_000)
        node?.syncNow()
        if (!visible && !pinned) stopInternal()
    }

    /** A text in the app's language (Settings → Language). */
    private fun str(id: Int, vararg args: Any): String = AppLanguage.wrap(context).getString(id, *args)

    private fun notice(msg: String) = _state.update { it.copy(notice = msg) }
    fun clearNotice() = _state.update { it.copy(notice = null) }

    fun refresh() = scope.launch { refreshNow() }

    private fun refreshNow() {
        val n = node ?: return
        val vaults = n.vaults()
        val files = vaults.associate { v -> v.id to (runCatching { n.files(v.id) }.getOrNull() ?: emptyList()) }
        _state.update {
            it.copy(
                deviceId = n.deviceId(),
                shortDeviceId = n.shortDeviceId(),
                deviceName = n.deviceName(),
                devices = n.devices(),
                vaults = vaults,
                files = files,
                offers = n.pendingOffers(),
                settings = n.settings(),
                port = n.listeningPort(),
                addresses = n.localAddresses(),
                unusedFolders = unusedFolders(vaults),
            )
        }
    }

    // ------------------------------------------------------------ vault folders
    //
    // Each vault folder this app creates holds a hidden marker file with the
    // vault's ID (hidden from KeePass apps and never synchronized). When the
    // same vault is shared with this phone again after "Stop synchronizing",
    // its old folder is used again instead of a new "Name 2" copy.

    private fun markerOf(dir: File): String? =
        runCatching { File(dir, MARKER).readText().trim() }.getOrNull()?.takeIf { it.isNotEmpty() }

    private fun mark(dir: File, vaultId: String) {
        if (!insideRoot(dir) || markerOf(dir) == vaultId) return
        runCatching { File(dir, MARKER).writeText(vaultId) }
    }

    private fun insideRoot(f: File): Boolean =
        runCatching { f.canonicalPath.startsWith(vaultsRoot.canonicalPath + File.separator) }.getOrDefault(false)

    private fun canonical(path: String): String = runCatching { File(path).canonicalPath }.getOrDefault(path)

    private fun unusedFolders(vaults: List<Vault>): List<UnusedFolder> {
        // Folders made before markers existed get one now.
        vaults.forEach { v -> File(v.path).takeIf(::insideRoot)?.let { mark(it, v.id) } }
        val used = vaults.map { canonical(it.path) }.toSet()
        return vaultsRoot.listFiles { f -> f.isDirectory }.orEmpty()
            .filter { canonical(it.path) !in used }
            .sortedBy { it.name.lowercase() }
            .map { d -> UnusedFolder(d.name, d.path, d.listFiles { f -> f.name.endsWith(".kdbx", true) }?.size ?: 0) }
    }

    /** A new, empty folder for a vault: "Name", or "Name 2", "Name 3"… if that is taken. */
    private fun newFolder(label: String, used: Set<String>): File {
        // Labels can come from other devices: derive a safe single folder name.
        val safe = app.inlines.core.safeFolderName(label)
        var f = File(vaultsRoot, safe)
        var i = 2
        while (f.exists() && (canonical(f.path) in used || markerOf(f) != null || f.listFiles()?.isNotEmpty() == true)) {
            f = File(vaultsRoot, "$safe $i").also { i++ }
        }
        check(insideRoot(f)) { "unsafe vault folder" }
        f.mkdirs()
        return f
    }

    /** The folder for a vault shared by another device. */
    private fun folderForShared(n: InLinesNode, label: String, vaultId: String): File {
        val vaults = n.vaults()
        vaults.firstOrNull { it.id == vaultId }?.let { return File(it.path) } // already synchronized here
        val used = vaults.map { canonical(it.path) }.toSet()
        val free = vaultsRoot.listFiles { f -> f.isDirectory }.orEmpty().filter { canonical(it.path) !in used }
        // 1. The folder this vault used before it was stopped on this phone.
        free.firstOrNull { markerOf(it) == vaultId }?.let { return it }
        // 2. A folder with the same name, from before markers existed. Files that differ from
        //    the other device's are kept as conflict copies, so nothing can be lost.
        val safe = app.inlines.core.safeFolderName(label)
        free.firstOrNull { it.name == safe && markerOf(it) == null }?.let { return it }
        return newFolder(label, used)
    }

    /** Delete a folder under the vaults root (never follows links out of it). */
    private fun deleteFolder(dir: File) {
        check(insideRoot(dir)) { "unsafe folder" }
        java.nio.file.Files.walkFileTree(
            dir.toPath(),
            object : java.nio.file.SimpleFileVisitor<java.nio.file.Path>() {
                override fun visitFile(file: java.nio.file.Path, attrs: java.nio.file.attribute.BasicFileAttributes) =
                    java.nio.file.FileVisitResult.CONTINUE.also { java.nio.file.Files.delete(file) }

                override fun postVisitDirectory(d: java.nio.file.Path, e: java.io.IOException?) =
                    java.nio.file.FileVisitResult.CONTINUE.also { java.nio.file.Files.delete(d) }
            },
        )
    }

    private fun perform(block: (InLinesNode) -> Unit) = scope.launch {
        val n = node ?: return@launch
        try {
            block(n)
        } catch (e: Exception) {
            notice(describe(e))
        }
        refreshNow()
    }

    suspend fun createInvite(): String? = withContext(io) {
        runCatching { node?.createInvite(emptyList()) }.getOrNull()
    }

    suspend fun versions(vaultId: String, name: String): List<FileVersion> = withContext(io) {
        runCatching { node?.versions(vaultId, name) }.getOrNull() ?: emptyList()
    }

    fun join(uri: String) = perform { it.acceptInvite(uri) }

    fun addVault(label: String) = perform { n ->
        val dir = newFolder(label, n.vaults().map { canonical(it.path) }.toSet())
        mark(dir, n.addVault(label, dir.absolutePath))
    }

    /** Stop synchronizing; with [deleteFiles] also delete the vault's folder from this phone. */
    fun removeVault(v: Vault, deleteFiles: Boolean) = perform { n ->
        n.removeVault(v.id)
        val dir = File(v.path)
        if (deleteFiles && insideRoot(dir)) deleteFolder(dir)
    }

    fun deleteUnusedFolder(f: UnusedFolder) = perform { n ->
        val dir = File(f.path)
        check(n.vaults().none { canonical(it.path) == canonical(dir.path) }) { "this folder is in use" }
        deleteFolder(dir)
    }

    fun accept(o: VaultOffer) = perform { n ->
        val dir = folderForShared(n, o.label, o.vaultId)
        n.acceptOffer(o.deviceId, o.vaultId, dir.absolutePath)
        mark(dir, o.vaultId)
    }
    fun dismiss(o: VaultOffer) = perform { it.dismissOffer(o.deviceId, o.vaultId) }
    fun setShared(v: Vault, d: Device, on: Boolean) = perform {
        if (on) it.shareVault(v.id, d.id) else it.unshareVault(v.id, d.id)
    }
    fun removeDevice(d: Device) = perform { it.removeDevice(d.id) }
    fun setPaused(d: Device, paused: Boolean) = perform { it.setDevicePaused(d.id, paused) }
    fun rename(name: String) = perform { it.setDeviceName(name) }
    fun save(s: NodeSettings) = perform { it.setSettings(s) }
    fun restore(vaultId: String, file: String) = perform { it.restoreVersion(vaultId, file) }
    fun rescan() = scope.launch { node?.rescan() }

    /** Copy an existing database (picked with the system picker) into a vault. */
    fun importInto(v: Vault, uri: android.net.Uri, displayName: String) = perform {
        val name = if (displayName.endsWith(".kdbx", true)) displayName else "$displayName.kdbx"
        require(!name.contains('/') && !name.startsWith(".")) { str(R.string.bad_file_name) }
        val dir = File(v.path)
        val tmp = File(dir, ".import-${System.nanoTime()}.tmp")
        context.contentResolver.openInputStream(uri)?.use { input ->
            tmp.outputStream().use { out -> input.copyTo(out); out.fd.sync() }
        } ?: error(str(R.string.cannot_read_file))
        val target = File(dir, name)
        if (target.exists()) { tmp.delete(); error(str(R.string.already_in_vault, name)) }
        tmp.renameTo(target)
        it.rescan()
    }

    companion object {
        private const val MARKER = ".inlines-vault"

        fun describe(e: Throwable): String = when (e) {
            is InLinesException.Failed -> e.reason
            is InLinesException.InvalidInput -> e.reason
            is InLinesException.NotFound -> e.reason
            is InLinesException.Security -> e.reason
            else -> e.message ?: e.toString()
        }
    }
}
