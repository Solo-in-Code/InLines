// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android.ui

import android.Manifest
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.inlines.android.AppSettings
import app.inlines.android.BuildConfig
import app.inlines.android.MainActivity
import app.inlines.android.NodeController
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

private enum class Tab(val label: String, val icon: ImageVector) {
    Vaults("Vaults", Icons.Filled.Lock),
    Devices("Devices", Icons.Filled.Devices),
    Settings("Settings", Icons.Filled.Settings),
}

private fun count(n: Int, one: String, many: String) = if (n == 1) "1 $one" else "$n $many"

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
                                label = { Text(t.label, fontWeight = if (tab == t) FontWeight.SemiBold else FontWeight.Normal) },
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
                    s.startupError != null -> Message("InLines cannot start", s.startupError!!)
                    !s.ready -> Message("Starting…", "")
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
                title = { Text("Accept shared vault?") },
                text = { Text("${o.deviceName} wants to share the vault “${o.label}”. Only accept vaults from your own devices.") },
                confirmButton = { TextButton({ c.accept(o) }) { Text("Accept", fontWeight = FontWeight.SemiBold) } },
                dismissButton = { TextButton({ c.dismiss(o) }) { Text("Ignore") } },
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
        item { LargeTitle("Vaults") }
        item { SectionHeader("Your vaults") }
        val n = s.vaults.size + 1
        itemsIndexed(s.vaults, key = { _, v -> v.id }) { i, v ->
            val live = (s.files[v.id] ?: emptyList()).count { !it.deleted }
            val shared = if (v.deviceIds.isEmpty()) "not shared yet" else "shared with " + count(v.deviceIds.size, "device", "devices")
            GroupedRow(i, n, onClick = { open(v.id) }, dividerStart = 66.dp) {
                IconTile(if (v.lastError == null) Icons.Filled.Lock else Icons.Filled.Warning)
                TitleText(v.label, count(live, "database", "databases") + " · " + shared)
                Chevron()
            }
        }
        item { ActionRow("New vault", n - 1, n, Icons.Filled.Add) { newVault = true } }
        item {
            SectionFooter(
                "A vault is a folder of KeePass databases. Open them from KeePassDX or Keepass2Android via “InLines vaults” in the file picker; saved changes are synchronized automatically.",
            )
        }
        if (s.unusedFolders.isNotEmpty()) {
            item { SectionHeader("Folders not synchronized") }
            val m = s.unusedFolders.size
            itemsIndexed(s.unusedFolders, key = { _, f -> "u" + f.path }) { i, f ->
                GroupedRow(i, m, onClick = { deleting = f }, dividerStart = 66.dp) {
                    IconTile(Icons.Filled.Folder)
                    TitleText(f.name, count(f.databases, "database", "databases"))
                    Text("Delete", fontSize = 17.sp, color = col.red)
                }
            }
            item {
                SectionFooter(
                    "These folders stayed on this phone after you stopped synchronizing them. If the same vault is shared with this phone again, its folder is used again.",
                )
            }
        }
        bottomSpace()
    }
    if (newVault) {
        var name by remember { mutableStateOf("Passwords") }
        AlertDialog(
            onDismissRequest = { newVault = false },
            title = { Text("New vault") },
            text = { OutlinedTextField(name, { name = it }, label = { Text("Name") }, singleLine = true) },
            confirmButton = {
                TextButton({ c.addVault(name); newVault = false }, enabled = name.isNotBlank()) { Text("Create", fontWeight = FontWeight.SemiBold) }
            },
            dismissButton = { TextButton({ newVault = false }) { Text("Cancel") } },
        )
    }
    deleting?.let { f ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text("Delete “${f.name}”?") },
            text = {
                Text(
                    "The folder and its ${count(f.databases, "database", "databases")} will be deleted from this phone. " +
                        "This cannot be undone here; copies on your other devices are not affected.",
                )
            },
            confirmButton = { TextButton({ c.deleteUnusedFolder(f); deleting = null }) { Text("Delete", color = col.red, fontWeight = FontWeight.SemiBold) } },
            dismissButton = { TextButton({ deleting = null }) { Text("Cancel") } },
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
            Row(Modifier.padding(start = 12.dp, top = 8.dp)) { GlassButton(Icons.AutoMirrored.Filled.ArrowBack, "Vaults", back) }
            LargeTitle(v.label)
            v.lastError?.let { SectionError(it) }
        }
        item { SectionHeader("Databases") }
        val live = files.filter { !it.deleted }
        val n = live.size + 1
        itemsIndexed(live, key = { _, f -> f.name }) { i, f ->
            val sync = when {
                f.peersConnected == 0u -> "no device connected"
                f.peersInSync == f.peersConnected -> "in sync"
                else -> "syncing ${f.peersInSync}/${f.peersConnected}"
            }
            GroupedRow(i, n) {
                if (f.name.contains(" (conflict ")) {
                    Icon(Icons.Filled.Warning, "Conflict", tint = col.yellow, modifier = Modifier.size(22.dp))
                    Spacer(Modifier.size(12.dp))
                }
                TitleText(
                    f.name,
                    "${Formatter.formatShortFileSize(ctx, f.size.toLong())} · ${DateUtils.getRelativeTimeSpanString(f.modifiedMs)} · $sync",
                )
                IconButton({ history = f.name }) { Icon(Icons.Outlined.History, "History", tint = col.accent) }
            }
        }
        item {
            ActionRow("Import a .kdbx file…", n - 1, n, Icons.Filled.FileOpen) {
                importer.launch(arrayOf("application/octet-stream", "application/x-keepass2", "*/*"))
            }
        }
        item {
            SectionFooter(
                "Only .kdbx files are synchronized. Every received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept.",
            )
        }
        item { SectionHeader("Shared with") }
        if (devices.isEmpty()) {
            item { GroupedRow(0, 1) { Text("Pair a device first (Devices tab).", fontSize = 17.sp, color = col.secondaryText) } }
        }
        itemsIndexed(devices, key = { _, d -> "d" + d.id }) { i, d ->
            SwitchRow(d.name, v.deviceIds.contains(d.id), i, devices.size, subtitle = d.shortId) { on -> c.setShared(v, d, on) }
        }
        item { Spacer(Modifier.height(26.dp)) }
        item { ActionRow("Stop synchronizing", 0, 1, destructive = true) { confirmRemove = true } }
        bottomSpace()
    }
    history?.let { name -> HistoryDialog(c, v.id, name) { history = null } }
    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            title = { Text("Stop synchronizing “${v.label}”?") },
            text = { Text("Your other devices keep their copies. You can keep the files on this phone, or delete them from this phone.") },
            confirmButton = {
                Column(horizontalAlignment = Alignment.End) {
                    TextButton({ c.removeVault(v, deleteFiles = false); confirmRemove = false; back() }) {
                        Text("Stop, keep the files", fontWeight = FontWeight.SemiBold)
                    }
                    TextButton({ c.removeVault(v, deleteFiles = true); confirmRemove = false; back() }) {
                        Text("Stop and delete from this phone", color = col.red)
                    }
                    TextButton({ confirmRemove = false }) { Text("Cancel") }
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
        title = { Text("Version history") },
        text = {
            Column {
                val list = versions
                when {
                    list == null -> Text("Loading…")
                    list.isEmpty() -> Text("No earlier versions yet.")
                    else -> list.forEach { v ->
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(DateUtils.getRelativeTimeSpanString(v.savedMs).toString())
                                Text("sha256 ${v.sha256Prefix}…", fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = col.secondaryText)
                            }
                            TextButton({ c.restore(vaultId, v.file); close() }) { Text("Restore") }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(close) { Text("Close") } },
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
        item { LargeTitle("Devices") }
        item {
            SectionHeader("This device")
            GroupedRow(0, 3) {
                FormField(name, { name = it }, "Name")
                if (name != s.deviceName && name.isNotBlank()) {
                    TextButton({ c.rename(name) }) { Text("Save", fontWeight = FontWeight.SemiBold) }
                }
            }
            ValueRow("Device ID", s.deviceId, 1, 3, monospace = true)
            ValueRow("Reachable at", s.addresses.joinToString("\n").ifEmpty { "Not listening" }, 2, 3, monospace = true)
        }
        item {
            SectionHeader("Pair a device")
            ActionRow("Show a pairing code", 0, 3, Icons.Filled.QrCode) { scope.launch { invite = c.createInvite() } }
            ActionRow("Scan a pairing code", 1, 3, Icons.Filled.QrCodeScanner) {
                scanner.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setBeepEnabled(false).setPrompt("Scan the InLines code"))
            }
            ActionRow("Paste a pairing code", 2, 3, Icons.Filled.ContentPaste) { joinText = "" }
            SectionFooter("Show the code on one device and scan it with the other. A code works once and expires in 15 minutes.")
        }
        item { SectionHeader("Paired devices") }
        if (s.devices.isEmpty()) {
            item { GroupedRow(0, 1) { Text("No paired devices yet.", fontSize = 17.sp, color = col.secondaryText) } }
        }
        itemsIndexed(s.devices, key = { _, d -> d.id }) { i, d ->
            GroupedRow(i, s.devices.size, onClick = { selected = d }, dividerStart = 40.dp) {
                StatusDot(if (d.paused) col.tertiaryText else if (d.connected) col.green else col.yellow)
                TitleText(d.name, "${d.shortId} · " + if (d.paused) "paused" else if (d.connected) "connected" else "not connected", monospaceSubtitle = false) {
                    val why = d.lastError
                    if (!d.connected && !d.paused && why != null) Text(why, fontSize = 13.sp, color = col.red)
                    if (!d.connected && !d.paused && d.addresses.isNotEmpty()) {
                        Text("Trying: " + d.addresses.joinToString(", "), fontSize = 13.sp, color = col.secondaryText)
                    }
                }
                GreenSwitch(!d.paused) { on -> c.setPaused(d, !on) }
            }
        }
        item {
            SectionFooter(
                "Only devices paired with a one-time code can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange. Switch a device off to pause it; tap it to remove it.",
            )
        }
        bottomSpace()
    }

    invite?.let { uri ->
        AlertDialog(
            onDismissRequest = { invite = null },
            title = { Text("Pair a device") },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Surface(shape = RoundedCornerShape(16.dp), color = Color.White) {
                        Image(qrBitmap(uri).asImageBitmap(), "Pairing code", Modifier.size(260.dp).padding(8.dp))
                    }
                    Spacer(Modifier.height(8.dp))
                    Text("Scan with InLines on the other device. Works once, expires in 15 minutes.")
                    Text("This device: ${s.shortDeviceId}", fontFamily = FontFamily.Monospace)
                }
            },
            confirmButton = { TextButton({ invite = null }) { Text("Done", fontWeight = FontWeight.SemiBold) } },
        )
    }
    joinText?.let { t ->
        AlertDialog(
            onDismissRequest = { joinText = null },
            title = { Text("Paste pairing code") },
            text = { OutlinedTextField(t, { joinText = it }, placeholder = { Text("inlines://pair?…") }) },
            confirmButton = { TextButton({ MainActivity.pendingInvite.value = t.trim(); joinText = null }) { Text("Continue", fontWeight = FontWeight.SemiBold) } },
            dismissButton = { TextButton({ joinText = null }) { Text("Cancel") } },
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
                    Text("Remove it so it can no longer connect. You can pair it again later.")
                }
            },
            confirmButton = { TextButton({ c.removeDevice(d); selected = null }) { Text("Remove device", color = col.red, fontWeight = FontWeight.SemiBold) } },
            dismissButton = { TextButton({ selected = null }) { Text("Close") } },
        )
    }
}

@Composable
private fun JoinConfirm(c: NodeController, uri: String, done: () -> Unit) {
    val preview = remember(uri) { runCatching { previewInvite(uri) } }
    AlertDialog(
        onDismissRequest = done,
        title = { Text("Pair with this device?") },
        text = {
            preview.fold(
                onSuccess = { p ->
                    Column {
                        Text(p.name, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                        Text(p.shortId, fontFamily = FontFamily.Monospace)
                        Spacer(Modifier.height(8.dp))
                        Text("Check that the other device shows the same ID.")
                    }
                },
                onFailure = { Text("This is not a valid InLines pairing code.") },
            )
        },
        confirmButton = {
            if (preview.isSuccess) TextButton({ c.join(uri); done() }) { Text("Pair", fontWeight = FontWeight.SemiBold) }
        },
        dismissButton = { TextButton(done) { Text("Cancel") } },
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
        item { LargeTitle("Settings") }
        item {
            SectionHeader("Background")
            SwitchRow("Synchronize in the background", AppSettings.backgroundSync, 0, 2) { AppSettings.changeBackgroundSync(ctx, it) }
            DetailRow("Battery use", if (unrestricted) "Not restricted" else "Optimized", 1, 2) { openBatterySettings(ctx) }
            SectionFooter(
                "InLines keeps running with a small notification, so changes from your other devices arrive while the app is closed and after the phone restarts. Set battery use to Not restricted so Android does not stop it.",
            )
            SectionFooter(
                "Xiaomi (MIUI, HyperOS): also turn on Autostart for InLines in Settings → Apps. Samsung: add InLines to Never sleeping apps in Settings → Battery → Background usage limits.",
            )
        }
        s.settings?.let { st ->
            item {
                SectionHeader("Network")
                SwitchRow(
                    "Accept incoming connections", st.listen, 0, 3,
                    subtitle = s.port?.let { "Port $it" } ?: "Not listening",
                ) { c.save(st.copy(listen = it)) }
                SwitchRow(
                    "Find paired devices on this network", st.discovery, 1, 3,
                    subtitle = "Rotating tags only your paired devices recognise",
                ) { c.save(st.copy(discovery = it)) }
                SwitchRow(
                    "Apply deletions from other devices", st.propagateDeletes, 2, 3,
                    subtitle = "Deleted databases are always kept in the history",
                ) { c.save(st.copy(propagateDeletes = it)) }
            }
        }
        item {
            SectionHeader("Screen protection")
            SwitchRow("Block screenshots", AppSettings.blockScreenshots, 0, 1) { AppSettings.changeBlockScreenshots(it) }
            SectionFooter("Hides InLines from screenshots, screen recordings and the recent apps preview, so pairing codes and device IDs stay private.")
        }
        item {
            SectionHeader("Display")
            PickerRow(
                "Appearance", 0, 1,
                listOf(
                    AppSettings.Appearance.SYSTEM to "Automatic",
                    AppSettings.Appearance.LIGHT to "Light",
                    AppSettings.Appearance.DARK to "Dark",
                ),
                AppSettings.appearance, AppSettings::changeAppearance,
            )
        }
        item {
            SectionHeader("Security")
            ValueRow("Key exchange", info.keyExchange, 0, 4)
            ValueRow("Device identity", info.signatures, 1, 4)
            ValueRow("Encryption", info.ciphers, 2, 4)
            ValueRow("Local state", "${info.atRest} (Android Keystore)", 3, 4)
            SectionFooter(
                "InLines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server.",
            )
        }
        item {
            SectionHeader("About")
            DetailRow("Version", BuildConfig.VERSION_NAME, 0, 2)
            DetailRow("Core", info.coreVersion, 1, 2)
        }
        item {
            SectionHeader("License")
            SectionFooter("© 2026 the InLines contributors")
            SectionFooter(
                "InLines is free software: you can redistribute it and/or modify it under the GNU General Public License, version 3 or later, with an additional permission for app stores.",
            )
            SectionFooter("The InLines logo is not covered by the GPL.")
            Spacer(Modifier.height(12.dp))
            LinkRow(Icons.Filled.Description, "View the license", 0, 3, "https://www.gnu.org/licenses/gpl-3.0.html")
            LinkRow(Icons.Filled.Gavel, "App store permission", 1, 3, "$REPO/blob/main/APP_STORE_EXCEPTION.md")
            LinkRow(Icons.Filled.Code, "Source code", 2, 3, REPO)
        }
        bottomSpace()
    }
}
