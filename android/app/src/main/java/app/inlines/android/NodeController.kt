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
    val notice: String? = null,
)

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

    /** Private folder whose sub-folders are vaults (exposed by VaultDocumentsProvider). */
    val vaultsRoot: File get() = File(context.filesDir, "vaults").apply { mkdirs() }

    private val listener = object : EventListener {
        override fun onEvent(event: NodeEvent) {
            when (event) {
                is NodeEvent.DevicePaired -> notice("Paired with ${event.name}")
                is NodeEvent.ConflictCreated -> notice(
                    "Conflict on ${event.name}: the other version was saved as “${event.conflictName}”. Merge it in your KeePass app.",
                )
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

    // Foreground: run. Background: finish current transfers, then stop.
    override fun onStart(owner: LifecycleOwner) {
        stopJob?.cancel()
        scope.launch { if (node == null) open().join() else startInternal() }
    }

    override fun onStop(owner: LifecycleOwner) {
        stopJob = scope.launch {
            delay(20_000)
            stopInternal()
        }
    }

    /** Called by [SyncWorker] while the app is in the background. */
    suspend fun backgroundSync() = withContext(io) {
        if (node == null) open().join()
        if (_state.value.running) return@withContext
        startInternal()
        delay(15_000)
        node?.syncNow()
        stopInternal()
    }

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
            )
        }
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

    private fun folderFor(label: String): File {
        // Labels can come from other devices: derive a safe single folder name.
        val safe = app.inlines.core.safeFolderName(label)
        var f = File(vaultsRoot, safe)
        var i = 2
        while (f.exists() && (f.listFiles()?.isNotEmpty() == true)) f = File(vaultsRoot, "$safe $i").also { i++ }
        check(f.canonicalPath.startsWith(vaultsRoot.canonicalPath + File.separator)) { "unsafe vault folder" }
        f.mkdirs()
        return f
    }

    fun addVault(label: String) = perform { it.addVault(label, folderFor(label).absolutePath) }
    fun removeVault(v: Vault) = perform { it.removeVault(v.id) }
    fun accept(o: VaultOffer) = perform { it.acceptOffer(o.deviceId, o.vaultId, folderFor(o.label).absolutePath) }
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
        require(!name.contains('/') && !name.startsWith(".")) { "bad file name" }
        val dir = File(v.path)
        val tmp = File(dir, ".import-${System.nanoTime()}.tmp")
        context.contentResolver.openInputStream(uri)?.use { input ->
            tmp.outputStream().use { out -> input.copyTo(out); out.fd.sync() }
        } ?: error("cannot read the selected file")
        val target = File(dir, name)
        if (target.exists()) { tmp.delete(); error("$name already exists in this vault") }
        tmp.renameTo(target)
        it.rescan()
    }

    companion object {
        fun describe(e: Throwable): String = when (e) {
            is InLinesException.Failed -> e.reason
            is InLinesException.InvalidInput -> e.reason
            is InLinesException.NotFound -> e.reason
            is InLinesException.Security -> e.reason
            else -> e.message ?: e.toString()
        }
    }
}
