// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android.ui

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.OpenableColumns
import android.provider.Settings as AndroidSettings
import android.text.format.DateUtils
import android.text.format.Formatter
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Code
import androidx.compose.material.icons.filled.ContentPaste
import androidx.compose.material.icons.filled.Description
import androidx.compose.material.icons.filled.Devices
import androidx.compose.material.icons.filled.FileOpen
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Gavel
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.QrCode
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material.icons.outlined.History
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.inlines.android.AppLanguage
import app.inlines.android.AppSettings
import app.inlines.android.BuildConfig
import app.inlines.android.MainActivity
import app.inlines.android.NodeController
import app.inlines.android.R
import app.inlines.android.UnusedFolder
import app.inlines.core.Device
import app.inlines.core.FileVersion
import app.inlines.core.Vault
import app.inlines.core.VaultFile
import app.inlines.core.previewInvite
import app.inlines.core.securityInfo
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.launch

private const val REPO = "https://github.com/Solo-in-Code/InLines"

private enum class Tab(val label: Int, val icon: ImageVector) {
    Vaults(R.string.tab_vaults, Icons.Filled.Lock),
    Devices(R.string.tab_devices, Icons.Filled.Devices),
    Settings(R.string.tab_settings, Icons.Filled.Settings),
}

/** "1 database", "3 databases" in the app's language. */
@Composable
private fun plural(id: Int, n: Int): String = LocalContext.current.resources.getQuantityString(id, n, n)

@Composable
fun InLinesUi(c: NodeController) {
    val s by c.state.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(Tab.Vaults) }
    var openVault by rememberSaveable { mutableStateOf<String?>(null) }
    val snackbar = remember { SnackbarHostState() }
    val invite by MainActivity.pendingInvite.collectAsStateWithLifecycle()
    val ctx = LocalContext.current

    // Android 13+: the background notification needs permission (asked while it is on).
    val notifications = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    LaunchedEffect(AppSettings.backgroundSync) {
        if (AppSettings.backgroundSync && Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    LaunchedEffect(s.notice) {
        s.notice?.let { snackbar.showSnackbar(it); c.clearNotice() }
    }
    BackHandler(enabled = openVault != null) { openVault = null }

    InLinesTheme {
        val col = IL.colors
        Scaffold(
            containerColor = col.background,
            contentColor = col.text,
            snackbarHost = { SnackbarHost(snackbar) },
            bottomBar = {
                Column {
                    HorizontalDivider(thickness = 0.5.dp, color = col.separator)
                    NavigationBar(containerColor = col.background, tonalElevation = 0.dp) {
                        for (t in Tab.entries) {
                            NavigationBarItem(
                                selected = tab == t,
                                onClick = { if (tab == t) openVault = null else tab = t },
                                icon = { Icon(t.icon, contentDescription = null) },
                                label = { Text(stringResource(t.label), fontWeight = if (tab == t) FontWeight.SemiBold else FontWeight.Normal) },
                                colors = NavigationBarItemDefaults.colors(
                                    selectedIconColor = col.accent,
                                    selectedTextColor = col.accent,
                                    indicatorColor = col.accent.copy(alpha = 0.14f),
                                    unselectedIconColor = col.secondaryText,
                                    unselectedTextColor = col.secondaryText,
                                ),
                            )
                        }
                    }
                }
            },
        ) { pad ->
            Box(Modifier.padding(pad).fillMaxSize()) {
                when {
                    s.startupError != null -> Message(stringResource(R.string.cannot_start), s.startupError!!)
                    !s.ready -> Message(stringResource(R.string.starting), "")
                    else -> when (tab) {
                        Tab.Vaults -> {
                            val current = s.vaults.firstOrNull { it.id == openVault }
                            if (current != null) {
                                VaultDetail(c, current, s.files[current.id] ?: emptyList(), s.devices) { openVault = null }
                            } else {
                                VaultsScreen(c) { openVault = it }
                            }
                        }
                        Tab.Devices -> DevicesScreen(c)
                        Tab.Settings -> SettingsScreen(c)
                    }
                }
            }
        }
        s.offers.firstOrNull()?.let { o ->
            AlertDialog(
                onDismissRequest = {},
                title = { Text(stringResource(R.string.offer_title)) },
                text = { Text(stringResource(R.string.offer_text, o.deviceName, o.label)) },
                confirmButton = { TextButton({ c.accept(o) }) { Text(stringResource(R.string.accept), fontWeight = FontWeight.SemiBold) } },
                dismissButton = { TextButton({ c.dismiss(o) }) { Text(stringResource(R.string.ignore)) } },
            )
        }
        invite?.let { uri -> JoinConfirm(c, uri) { MainActivity.pendingInvite.value = null } }
    }
}

@Composable
private fun Message(title: String, body: String) {
    val col = IL.colors
    Column(Modifier.fillMaxSize().padding(32.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
        Text(title, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, color = col.text)
        Spacer(Modifier.height(6.dp))
        Text(body, fontSize = 15.sp, color = col.secondaryText)
    }
}

/** Space under the last section. */
private fun LazyListScope.bottomSpace() = item { Spacer(Modifier.height(32.dp)) }

// ---------------------------------------------------------------- Vaults

@Composable
private fun VaultsScreen(c: NodeController, open: (String) -> Unit) {
    val s by c.state.collectAsStateWithLifecycle()
    var newVault by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf<UnusedFolder?>(null) }
    val col = IL.colors
    LazyColumn(Modifier.fillMaxSize()) {
        item { LargeTitle(stringResource(R.string.tab_vaults)) }
        item { SectionHeader(stringResource(R.string.your_vaults)) }
        val n = s.vaults.size + 1
        itemsIndexed(s.vaults, key = { _, v -> v.id }) { i, v ->
            val live = (s.files[v.id] ?: emptyList()).count { !it.deleted }
            val shared = if (v.deviceIds.isEmpty()) stringResource(R.string.not_shared) else plural(R.plurals.shared_with_count, v.deviceIds.size)
            GroupedRow(i, n, onClick = { open(v.id) }, dividerStart = 66.dp) {
                IconTile(if (v.lastError == null) Icons.Filled.Lock else Icons.Filled.Warning)
                TitleText(v.label, plural(R.plurals.databases_count, live) + " · " + shared)
                Chevron()
            }
        }
        item { ActionRow(stringResource(R.string.new_vault), n - 1, n, Icons.Filled.Add) { newVault = true } }
        item {
            SectionFooter(stringResource(R.string.vaults_footer))
        }
        if (s.unusedFolders.isNotEmpty()) {
            item { SectionHeader(stringResource(R.string.unused_folders)) }
            val m = s.unusedFolders.size
            itemsIndexed(s.unusedFolders, key = { _, f -> "u" + f.path }) { i, f ->
                GroupedRow(i, m, onClick = { deleting = f }, dividerStart = 66.dp) {
                    IconTile(Icons.Filled.Folder)
                    TitleText(f.name, plural(R.plurals.databases_count, f.databases))
                    Text(stringResource(R.string.delete), fontSize = 17.sp, color = col.red)
                }
            }
            item {
                SectionFooter(stringResource(R.string.unused_footer))
            }
        }
        bottomSpace()
    }
    if (newVault) {
        val defaultName = stringResource(R.string.default_vault_name)
        var name by remember { mutableStateOf(defaultName) }
        AlertDialog(
            onDismissRequest = { newVault = false },
            title = { Text(stringResource(R.string.new_vault)) },
            text = { OutlinedTextField(name, { name = it }, label = { Text(stringResource(R.string.name)) }, singleLine = true) },
            confirmButton = {
                TextButton({ c.addVault(name); newVault = false }, enabled = name.isNotBlank()) { Text(stringResource(R.string.create), fontWeight = FontWeight.SemiBold) }
            },
            dismissButton = { TextButton({ newVault = false }) { Text(stringResource(R.string.cancel)) } },
        )
    }
    deleting?.let { f ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text(stringResource(R.string.delete_folder_title, f.name)) },
            text = { Text(stringResource(R.string.delete_folder_text)) },
            confirmButton = { TextButton({ c.deleteUnusedFolder(f); deleting = null }) { Text(stringResource(R.string.delete), color = col.red, fontWeight = FontWeight.SemiBold) } },
            dismissButton = { TextButton({ deleting = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}

@Composable
private fun VaultDetail(c: NodeController, v: Vault, files: List<VaultFile>, devices: List<Device>, back: () -> Unit) {
    val ctx = LocalContext.current
    val col = IL.colors
    var history by remember { mutableStateOf<String?>(null) }
    var confirmRemove by remember { mutableStateOf(false) }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            val name = ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            } ?: "Imported.kdbx"
            c.importInto(v, uri, name)
        }
    }
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            Row(Modifier.padding(start = 12.dp, top = 8.dp)) { GlassButton(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back_to_vaults), back) }
            LargeTitle(v.label)
            v.lastError?.let { SectionError(it) }
        }
        item { SectionHeader(stringResource(R.string.databases)) }
        val live = files.filter { !it.deleted }
        val n = live.size + 1
        itemsIndexed(live, key = { _, f -> f.name }) { i, f ->
            val sync = when {
                f.peersConnected == 0u -> stringResource(R.string.sync_no_device)
                f.peersInSync == f.peersConnected -> stringResource(R.string.sync_in_sync)
                else -> stringResource(R.string.sync_progress, f.peersInSync.toInt(), f.peersConnected.toInt())
            }
            GroupedRow(i, n) {
                if (f.name.contains(" (conflict ")) {
                    Icon(Icons.Filled.Warning, stringResource(R.string.conflict), tint = col.yellow, modifier = Modifier.size(22.dp))
                    Spacer(Modifier.size(12.dp))
                }
                TitleText(
                    f.name,
                    "${Formatter.formatShortFileSize(ctx, f.size.toLong())} · ${DateUtils.getRelativeTimeSpanString(f.modifiedMs)} · $sync",
                )
                IconButton({ history = f.name }) { Icon(Icons.Outlined.History, stringResource(R.string.history), tint = col.accent) }
            }
        }
        item {
            ActionRow(stringResource(R.string.import_kdbx), n - 1, n, Icons.Filled.FileOpen) {
                importer.launch(arrayOf("application/octet-stream", "application/x-keepass2", "*/*"))
            }
        }
        item {
            SectionFooter(stringResource(R.string.vault_footer))
        }
        item { SectionHeader(stringResource(R.string.shared_with)) }
        if (devices.isEmpty()) {
            item { GroupedRow(0, 1) { Text(stringResource(R.string.pair_first), fontSize = 17.sp, color = col.secondaryText) } }
        }
        itemsIndexed(devices, key = { _, d -> "d" + d.id }) { i, d ->
            SwitchRow(d.name, v.deviceIds.contains(d.id), i, devices.size, subtitle = d.shortId) { on -> c.setShared(v, d, on) }
        }
        item { Spacer(Modifier.height(26.dp)) }
        item { ActionRow(stringResource(R.string.stop_sync), 0, 1, destructive = true) { confirmRemove = true } }
        bottomSpace()
    }
    history?.let { name -> HistoryDialog(c, v.id, name) { history = null } }
    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            title = { Text(stringResource(R.string.stop_title, v.label)) },
            text = { Text(stringResource(R.string.stop_text)) },
            confirmButton = {
                Column(horizontalAlignment = Alignment.End) {
                    TextButton({ c.removeVault(v, deleteFiles = false); confirmRemove = false; back() }) {
                        Text(stringResource(R.string.stop_keep), fontWeight = FontWeight.SemiBold)
                    }
                    TextButton({ c.removeVault(v, deleteFiles = true); confirmRemove = false; back() }) {
                        Text(stringResource(R.string.stop_delete), color = col.red)
                    }
                    TextButton({ confirmRemove = false }) { Text(stringResource(R.string.cancel)) }
                }
            },
        )
    }
}

@Composable
private fun HistoryDialog(c: NodeController, vaultId: String, name: String, close: () -> Unit) {
    var versions by remember { mutableStateOf<List<FileVersion>?>(null) }
    val col = IL.colors
    LaunchedEffect(name) { versions = c.versions(vaultId, name) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(stringResource(R.string.version_history)) },
        text = {
            Column {
                val list = versions
                when {
                    list == null -> Text(stringResource(R.string.loading))
                    list.isEmpty() -> Text(stringResource(R.string.no_versions))
                    else -> list.forEach { v ->
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(DateUtils.getRelativeTimeSpanString(v.savedMs).toString())
                                Text("sha256 ${v.sha256Prefix}…", fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = col.secondaryText)
                            }
                            TextButton({ c.restore(vaultId, v.file); close() }) { Text(stringResource(R.string.restore)) }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(close) { Text(stringResource(R.string.close)) } },
    )
}

// ---------------------------------------------------------------- Devices

private fun qrBitmap(text: String, size: Int = 720): Bitmap {
    val m = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, size, size, mapOf(EncodeHintType.MARGIN to 2))
    val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    for (x in 0 until size) for (y in 0 until size) {
        bmp.setPixel(x, y, if (m[x, y]) android.graphics.Color.BLACK else android.graphics.Color.WHITE)
    }
    return bmp
}

@Composable
private fun DevicesScreen(c: NodeController) {
    val s by c.state.collectAsStateWithLifecycle()
    val col = IL.colors
    val scope = rememberCoroutineScope()
    var invite by remember { mutableStateOf<String?>(null) }
    var joinText by remember { mutableStateOf<String?>(null) }
    var selected by remember { mutableStateOf<Device?>(null) }
    var name by remember(s.deviceName) { mutableStateOf(s.deviceName) }
    val scanner = rememberLauncherForActivityResult(ScanContract()) { r ->
        r.contents?.takeIf { it.startsWith("inlines://pair?") }?.let { MainActivity.pendingInvite.value = it }
    }

    LazyColumn(Modifier.fillMaxSize()) {
        item { LargeTitle(stringResource(R.string.tab_devices)) }
        item {
            val notListening = stringResource(R.string.not_listening)
            SectionHeader(stringResource(R.string.this_device))
            GroupedRow(0, 3) {
                FormField(name, { name = it }, stringResource(R.string.name))
                if (name != s.deviceName && name.isNotBlank()) {
                    TextButton({ c.rename(name) }) { Text(stringResource(R.string.save), fontWeight = FontWeight.SemiBold) }
                }
            }
            ValueRow(stringResource(R.string.device_id), s.deviceId, 1, 3, monospace = true)
            ValueRow(stringResource(R.string.reachable_at), s.addresses.joinToString("\n").ifEmpty { notListening }, 2, 3, monospace = true)
        }
        item {
            val scanPrompt = stringResource(R.string.scan_prompt)
            SectionHeader(stringResource(R.string.pair_a_device))
            ActionRow(stringResource(R.string.show_code), 0, 3, Icons.Filled.QrCode) { scope.launch { invite = c.createInvite() } }
            ActionRow(stringResource(R.string.scan_code), 1, 3, Icons.Filled.QrCodeScanner) {
                scanner.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setBeepEnabled(false).setPrompt(scanPrompt))
            }
            ActionRow(stringResource(R.string.paste_code), 2, 3, Icons.Filled.ContentPaste) { joinText = "" }
            SectionFooter(stringResource(R.string.pair_footer))
        }
        item { SectionHeader(stringResource(R.string.paired_devices)) }
        if (s.devices.isEmpty()) {
            item { GroupedRow(0, 1) { Text(stringResource(R.string.no_devices), fontSize = 17.sp, color = col.secondaryText) } }
        }
        itemsIndexed(s.devices, key = { _, d -> d.id }) { i, d ->
            GroupedRow(i, s.devices.size, onClick = { selected = d }, dividerStart = 40.dp) {
                StatusDot(if (d.paused) col.tertiaryText else if (d.connected) col.green else col.yellow)
                val status = stringResource(if (d.paused) R.string.status_paused else if (d.connected) R.string.status_connected else R.string.status_not_connected)
                TitleText(d.name, "${d.shortId} · $status") {
                    val why = d.lastError
                    if (!d.connected && !d.paused && why != null) Text(why, fontSize = 13.sp, color = col.red)
                    if (!d.connected && !d.paused && d.addresses.isNotEmpty()) {
                        Text(stringResource(R.string.trying, d.addresses.joinToString(", ")), fontSize = 13.sp, color = col.secondaryText)
                    }
                }
                GreenSwitch(!d.paused) { on -> c.setPaused(d, !on) }
            }
        }
        item {
            SectionFooter(stringResource(R.string.devices_footer))
        }
        bottomSpace()
    }

    invite?.let { uri ->
        AlertDialog(
            onDismissRequest = { invite = null },
            title = { Text(stringResource(R.string.pair_a_device)) },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Surface(shape = RoundedCornerShape(16.dp), color = Color.White) {
                        Image(qrBitmap(uri).asImageBitmap(), stringResource(R.string.pairing_code), Modifier.size(260.dp).padding(8.dp))
                    }
                    Spacer(Modifier.height(8.dp))
                    Text(stringResource(R.string.qr_text))
                    Text(stringResource(R.string.this_device_is, s.shortDeviceId), fontFamily = FontFamily.Monospace)
                }
            },
            confirmButton = { TextButton({ invite = null }) { Text(stringResource(R.string.done), fontWeight = FontWeight.SemiBold) } },
        )
    }
    joinText?.let { t ->
        AlertDialog(
            onDismissRequest = { joinText = null },
            title = { Text(stringResource(R.string.paste_title)) },
            text = { OutlinedTextField(t, { joinText = it }, placeholder = { Text("inlines://pair?…") }) },
            confirmButton = { TextButton({ MainActivity.pendingInvite.value = t.trim(); joinText = null }) { Text(stringResource(R.string.continue_), fontWeight = FontWeight.SemiBold) } },
            dismissButton = { TextButton({ joinText = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
    selected?.let { d ->
        AlertDialog(
            onDismissRequest = { selected = null },
            title = { Text(d.name) },
            text = {
                Column {
                    Text(d.id, fontFamily = FontFamily.Monospace, fontSize = 13.sp, color = col.secondaryText)
                    Spacer(Modifier.height(8.dp))
                    Text(stringResource(R.string.remove_device_text))
                }
            },
            confirmButton = { TextButton({ c.removeDevice(d); selected = null }) { Text(stringResource(R.string.remove_device), color = col.red, fontWeight = FontWeight.SemiBold) } },
            dismissButton = { TextButton({ selected = null }) { Text(stringResource(R.string.close)) } },
        )
    }
}

@Composable
private fun JoinConfirm(c: NodeController, uri: String, done: () -> Unit) {
    val preview = remember(uri) { runCatching { previewInvite(uri) } }
    AlertDialog(
        onDismissRequest = done,
        title = { Text(stringResource(R.string.join_title)) },
        text = {
            preview.fold(
                onSuccess = { p ->
                    Column {
                        Text(p.name, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                        Text(p.shortId, fontFamily = FontFamily.Monospace)
                        Spacer(Modifier.height(8.dp))
                        Text(stringResource(R.string.join_check))
                    }
                },
                onFailure = { Text(stringResource(R.string.join_invalid)) },
            )
        },
        confirmButton = {
            if (preview.isSuccess) TextButton({ c.join(uri); done() }) { Text(stringResource(R.string.pair), fontWeight = FontWeight.SemiBold) }
        },
        dismissButton = { TextButton(done) { Text(stringResource(R.string.cancel)) } },
    )
}

// ---------------------------------------------------------------- Settings

private fun isUnrestricted(ctx: Context): Boolean =
    ctx.getSystemService(PowerManager::class.java)?.isIgnoringBatteryOptimizations(ctx.packageName) == true

/** Ask Android to let InLines run in the background without battery restrictions. */
private fun openBatterySettings(ctx: Context) {
    val pkg = Uri.parse("package:${ctx.packageName}")
    val tries = buildList {
        if (!isUnrestricted(ctx)) add(Intent(AndroidSettings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg))
        add(Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, pkg))
        add(Intent(AndroidSettings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
    }
    for (i in tries) {
        try {
            ctx.startActivity(i)
            return
        } catch (_: ActivityNotFoundException) {
        } catch (_: SecurityException) {
        }
    }
}

@Composable
private fun LinkRow(icon: ImageVector, label: String, index: Int, count: Int, url: String) {
    val uriHandler = androidx.compose.ui.platform.LocalUriHandler.current
    ActionRow(label, index, count, icon) { runCatching { uriHandler.openUri(url) } }
}

@Composable
private fun SettingsScreen(c: NodeController) {
    val s by c.state.collectAsStateWithLifecycle()
    val ctx = LocalContext.current
    val info = remember { securityInfo() }
    var unrestricted by remember { mutableStateOf(isUnrestricted(ctx)) }
    LifecycleResumeEffect(Unit) {
        unrestricted = isUnrestricted(ctx)
        onPauseOrDispose {}
    }

    LazyColumn(Modifier.fillMaxSize()) {
        item { LargeTitle(stringResource(R.string.tab_settings)) }
        item {
            SectionHeader(stringResource(R.string.background))
            SwitchRow(stringResource(R.string.bg_sync), AppSettings.backgroundSync, 0, 2) { AppSettings.changeBackgroundSync(ctx, it) }
            DetailRow(stringResource(R.string.battery_use), stringResource(if (unrestricted) R.string.battery_unrestricted else R.string.battery_optimized), 1, 2) { openBatterySettings(ctx) }
            SectionFooter(stringResource(R.string.bg_footer))
            SectionFooter(stringResource(R.string.bg_footer_oem))
        }
        s.settings?.let { st ->
            item {
                SectionHeader(stringResource(R.string.network))
                SwitchRow(
                    stringResource(R.string.accept_incoming), st.listen, 0, 3,
                    subtitle = s.port?.let { stringResource(R.string.port, it.toInt()) } ?: stringResource(R.string.not_listening),
                ) { c.save(st.copy(listen = it)) }
                SwitchRow(
                    stringResource(R.string.discovery), st.discovery, 1, 3,
                    subtitle = stringResource(R.string.discovery_sub),
                ) { c.save(st.copy(discovery = it)) }
                SwitchRow(
                    stringResource(R.string.propagate), st.propagateDeletes, 2, 3,
                    subtitle = stringResource(R.string.propagate_sub),
                ) { c.save(st.copy(propagateDeletes = it)) }
            }
        }
        item {
            SectionHeader(stringResource(R.string.screen_protection))
            SwitchRow(stringResource(R.string.block_screenshots), AppSettings.blockScreenshots, 0, 1) { AppSettings.changeBlockScreenshots(it) }
            SectionFooter(stringResource(R.string.block_footer))
        }
        item {
            SectionHeader(stringResource(R.string.display))
            PickerRow(
                stringResource(R.string.appearance), 0, 1,
                listOf(
                    AppSettings.Appearance.SYSTEM to stringResource(R.string.automatic),
                    AppSettings.Appearance.LIGHT to stringResource(R.string.light),
                    AppSettings.Appearance.DARK to stringResource(R.string.dark),
                ),
                AppSettings.appearance, AppSettings::changeAppearance,
            )
        }
        item {
            SectionHeader(stringResource(R.string.language))
            val activity = ctx as? Activity
            PickerRow(
                stringResource(R.string.language), 0, 1,
                listOf<Pair<String?, String>>(null to stringResource(R.string.same_as_phone)) +
                    AppLanguage.supported.map { it to AppLanguage.displayName(it) },
                remember { AppLanguage.chosen(ctx) },
                { tag -> if (activity != null && tag != AppLanguage.chosen(ctx)) AppLanguage.choose(activity, tag) },
            )
            // Android 13+ also has it in Android Settings.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) SectionFooter(stringResource(R.string.language_footer))
        }
        item {
            SectionHeader(stringResource(R.string.security))
            ValueRow(stringResource(R.string.key_exchange), info.keyExchange, 0, 4)
            ValueRow(stringResource(R.string.device_identity), info.signatures, 1, 4)
            ValueRow(stringResource(R.string.encryption), info.ciphers, 2, 4)
            ValueRow(stringResource(R.string.local_state), "${info.atRest} (Android Keystore)", 3, 4)
            SectionFooter(stringResource(R.string.security_footer))
        }
        item {
            SectionHeader(stringResource(R.string.about))
            DetailRow(stringResource(R.string.version), BuildConfig.VERSION_NAME, 0, 2)
            DetailRow(stringResource(R.string.core), info.coreVersion, 1, 2)
        }
        item {
            SectionHeader(stringResource(R.string.license))
            SectionFooter(stringResource(R.string.copyright))
            SectionFooter(stringResource(R.string.free_software))
            SectionFooter(stringResource(R.string.about_logo))
            Spacer(Modifier.height(12.dp))
            LinkRow(Icons.Filled.Description, stringResource(R.string.view_license), 0, 3, "https://www.gnu.org/licenses/gpl-3.0.html")
            LinkRow(Icons.Filled.Gavel, stringResource(R.string.app_store_permission), 1, 3, "$REPO/blob/main/APP_STORE_EXCEPTION.md")
            LinkRow(Icons.Filled.Code, stringResource(R.string.source_code), 2, 3, REPO)
        }
        bottomSpace()
    }
}
