// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android.ui

import android.graphics.Bitmap
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Devices
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.Security
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material.icons.outlined.History
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import android.os.Build
import android.text.format.DateUtils
import android.text.format.Formatter
import app.inlines.android.MainActivity
import app.inlines.android.NodeController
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

private val Brand = Color(0xFF0E7C86)

private const val REPO = "https://github.com/Solo-in-Code/InLines"
private val LINKS = listOf(
    "Source code" to REPO,
    "License: GNU GPL v3 or later" to "$REPO/blob/main/LICENSE",
    "App store permission" to "$REPO/blob/main/APP_STORE_EXCEPTION.md",
)

@Composable
fun InLinesTheme(content: @Composable () -> Unit) {
    val ctx = LocalContext.current
    val dark = androidx.compose.foundation.isSystemInDarkTheme()
    val scheme = when {
        Build.VERSION.SDK_INT >= 31 -> if (dark) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx)
        dark -> darkColorScheme(primary = Brand)
        else -> lightColorScheme(primary = Brand)
    }
    MaterialTheme(colorScheme = scheme, content = content)
}

private enum class Tab(val label: String) { Vaults("Vaults"), Devices("Devices"), Security("Security") }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InLinesUi(c: NodeController) {
    val s by c.state.collectAsStateWithLifecycle()
    var tab by remember { mutableStateOf(Tab.Vaults) }
    val snackbar = remember { SnackbarHostState() }
    val invite by MainActivity.pendingInvite.collectAsStateWithLifecycle()

    LaunchedEffect(s.notice) {
        s.notice?.let { snackbar.showSnackbar(it); c.clearNotice() }
    }

    InLinesTheme {
        Scaffold(
            topBar = { TopAppBar(title = { Text("InLines · ${tab.label}") }) },
            snackbarHost = { SnackbarHost(snackbar) },
            bottomBar = {
                NavigationBar {
                    NavigationBarItem(tab == Tab.Vaults, { tab = Tab.Vaults }, { Icon(Icons.Filled.Lock, null) }, label = { Text("Vaults") })
                    NavigationBarItem(tab == Tab.Devices, { tab = Tab.Devices }, { Icon(Icons.Filled.Devices, null) }, label = { Text("Devices") })
                    NavigationBarItem(tab == Tab.Security, { tab = Tab.Security }, { Icon(Icons.Filled.Security, null) }, label = { Text("Security") })
                }
            },
        ) { pad ->
            Box(Modifier.padding(pad).fillMaxSize()) {
                when {
                    s.startupError != null -> Message("InLines cannot start", s.startupError!!)
                    !s.ready -> Message("Starting…", "")
                    else -> when (tab) {
                        Tab.Vaults -> VaultsScreen(c)
                        Tab.Devices -> DevicesScreen(c)
                        Tab.Security -> SecurityScreen(c)
                    }
                }
            }
        }
        s.offers.firstOrNull()?.let { o ->
            AlertDialog(
                onDismissRequest = {},
                title = { Text("Accept shared vault?") },
                text = { Text("${o.deviceName} wants to share the vault “${o.label}”. Only accept vaults from your own devices.") },
                confirmButton = { Button({ c.accept(o) }) { Text("Accept") } },
                dismissButton = { TextButton({ c.dismiss(o) }) { Text("Ignore") } },
            )
        }
        invite?.let { uri -> JoinConfirm(c, uri) { MainActivity.pendingInvite.value = null } }
    }
}

@Composable
private fun Message(title: String, body: String) {
    Column(Modifier.fillMaxSize().padding(32.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
        Text(title, style = MaterialTheme.typography.titleLarge)
        Spacer(Modifier.padding(4.dp))
        Text(body, style = MaterialTheme.typography.bodyMedium)
    }
}

// ---------------------------------------------------------------- Vaults

@Composable
private fun VaultsScreen(c: NodeController) {
    val s by c.state.collectAsStateWithLifecycle()
    var newVault by remember { mutableStateOf(false) }
    var open by remember { mutableStateOf<String?>(null) }
    val current = s.vaults.firstOrNull { it.id == open }
    if (current != null) {
        VaultDetail(c, current, s.files[current.id] ?: emptyList(), s.devices) { open = null }
        return
    }
    LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Text(
                "A vault is a folder of KeePass databases. Open them from KeePassDX or Keepass2Android via “InLines vaults” in the file picker; changes sync automatically.",
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        items(s.vaults, key = { it.id }) { v ->
            val live = (s.files[v.id] ?: emptyList()).filter { !it.deleted }
            Card(Modifier.fillMaxWidth().clickable { open = v.id }) {
                ListItem(
                    leadingContent = { Icon(if (v.lastError == null) Icons.Filled.Lock else Icons.Filled.Warning, null) },
                    headlineContent = { Text(v.label) },
                    supportingContent = { Text("${live.size} database(s) · shared with ${v.deviceIds.size} device(s)") },
                )
            }
        }
        item {
            Button({ newVault = true }, Modifier.fillMaxWidth()) {
                Icon(Icons.Filled.Add, null); Spacer(Modifier.width(8.dp)); Text("New vault")
            }
        }
    }
    if (newVault) {
        var name by remember { mutableStateOf("Passwords") }
        AlertDialog(
            onDismissRequest = { newVault = false },
            title = { Text("New vault") },
            text = { OutlinedTextField(name, { name = it }, label = { Text("Name") }, singleLine = true) },
            confirmButton = { Button({ c.addVault(name); newVault = false }) { Text("Create") } },
            dismissButton = { TextButton({ newVault = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun VaultDetail(c: NodeController, v: Vault, files: List<VaultFile>, devices: List<Device>, back: () -> Unit) {
    val ctx = LocalContext.current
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
    LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(back) { Text("‹ Vaults") }
                Text(v.label, style = MaterialTheme.typography.titleLarge)
            }
            v.lastError?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        }
        item { Text("Databases", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 8.dp)) }
        val live = files.filter { !it.deleted }
        if (live.isEmpty()) item { Text("No .kdbx files yet.") }
        items(live, key = { it.name }) { f ->
            ListItem(
                leadingContent = { if (f.name.contains(" (conflict ")) Icon(Icons.Filled.Warning, "conflict") },
                headlineContent = { Text(f.name) },
                supportingContent = {
                    val sync = when {
                        f.peersConnected == 0u -> "no device connected"
                        f.peersInSync == f.peersConnected -> "in sync"
                        else -> "syncing ${f.peersInSync}/${f.peersConnected}"
                    }
                    Text("${Formatter.formatShortFileSize(ctx, f.size.toLong())} · ${DateUtils.getRelativeTimeSpanString(f.modifiedMs)} · $sync")
                },
                trailingContent = { IconButton({ history = f.name }) { Icon(Icons.Outlined.History, "History") } },
            )
        }
        item {
            TextButton({ importer.launch(arrayOf("application/octet-stream", "application/x-keepass2", "*/*")) }) {
                Text("Import a .kdbx file…")
            }
        }
        item { HorizontalDivider(); Text("Shared with", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 8.dp)) }
        if (devices.isEmpty()) item { Text("Pair a device first (Devices tab).") }
        items(devices, key = { "d" + it.id }) { d ->
            ListItem(
                headlineContent = { Text(d.name) },
                supportingContent = { Text(d.shortId, fontFamily = FontFamily.Monospace) },
                trailingContent = { Switch(v.deviceIds.contains(d.id), { on -> c.setShared(v, d, on) }) },
            )
        }
        item {
            HorizontalDivider()
            Text(
                "Only .kdbx files are synchronized. Every received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept.",
                style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(vertical = 8.dp),
            )
            TextButton({ confirmRemove = true }) { Text("Stop synchronizing", color = MaterialTheme.colorScheme.error) }
        }
    }
    history?.let { name -> HistoryDialog(c, v.id, name) { history = null } }
    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            title = { Text("Stop synchronizing “${v.label}”?") },
            text = { Text("The files stay on this device.") },
            confirmButton = { Button({ c.removeVault(v); confirmRemove = false; back() }) { Text("Stop") } },
            dismissButton = { TextButton({ confirmRemove = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun HistoryDialog(c: NodeController, vaultId: String, name: String, close: () -> Unit) {
    var versions by remember { mutableStateOf<List<FileVersion>?>(null) }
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
                                Text("sha256 ${v.sha256Prefix}…", fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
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
    val scope = rememberCoroutineScope()
    var invite by remember { mutableStateOf<String?>(null) }
    var joinText by remember { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<Device?>(null) }
    var name by remember(s.deviceName) { mutableStateOf(s.deviceName) }
    val scanner = rememberLauncherForActivityResult(ScanContract()) { r ->
        r.contents?.takeIf { it.startsWith("inlines://pair?") }?.let { MainActivity.pendingInvite.value = it }
    }

    LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Text("This device", style = MaterialTheme.typography.titleSmall)
            OutlinedTextField(
                name, { name = it }, label = { Text("Name") }, singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                trailingIcon = { if (name != s.deviceName) TextButton({ c.rename(name) }) { Text("Save") } },
            )
            Text("Device ID", style = MaterialTheme.typography.labelSmall, modifier = Modifier.padding(top = 8.dp))
            Text(s.deviceId, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
            if (s.addresses.isNotEmpty()) {
                Text("Reachable at", style = MaterialTheme.typography.labelSmall, modifier = Modifier.padding(top = 8.dp))
                Text(s.addresses.joinToString("\n"), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
            }
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button({ scope.launch { invite = c.createInvite() } }) { Icon(Icons.Filled.Add, null); Spacer(Modifier.width(6.dp)); Text("Pair") }
                Button({
                    scanner.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setBeepEnabled(false).setPrompt("Scan the InLines code"))
                }) { Icon(Icons.Filled.QrCodeScanner, null); Spacer(Modifier.width(6.dp)); Text("Scan") }
                TextButton({ joinText = "" }) { Text("Paste code") }
            }
        }
        item { Text("Paired devices", style = MaterialTheme.typography.titleSmall) }
        if (s.devices.isEmpty()) item { Text("No paired devices yet.") }
        items(s.devices, key = { it.id }) { d ->
            ListItem(
                leadingContent = {
                    Box(Modifier.size(10.dp).background(if (d.paused) Color.Gray else if (d.connected) Color(0xFF2E7D32) else Color(0xFFF9A825), CircleShape))
                },
                headlineContent = { Text(d.name) },
                supportingContent = {
                    Column {
                        Text("${d.shortId} · " + if (d.paused) "paused" else if (d.connected) "connected" else "not connected", fontFamily = FontFamily.Monospace)
                        val why = d.lastError
                        if (!d.connected && !d.paused && why != null) {
                            Text(why, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                        }
                        if (!d.connected && d.addresses.isNotEmpty()) {
                            Text("Trying: " + d.addresses.joinToString(", "), style = MaterialTheme.typography.bodySmall)
                        }
                    }
                },
                trailingContent = {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Switch(!d.paused, { on -> c.setPaused(d, !on) })
                        TextButton({ removing = d }) { Text("Remove") }
                    }
                },
            )
        }
        item {
            Text(
                "Only devices paired with a one-time invitation can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange.",
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }

    invite?.let { uri ->
        AlertDialog(
            onDismissRequest = { invite = null },
            title = { Text("Pair a device") },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Surface(shape = RoundedCornerShape(12.dp), color = Color.White) {
                        Image(qrBitmap(uri).asImageBitmap(), "Pairing code", Modifier.size(260.dp).padding(8.dp))
                    }
                    Spacer(Modifier.padding(4.dp))
                    Text("Scan with InLines on the other device. Works once, expires in 15 minutes.")
                    Text("This device: ${s.shortDeviceId}", fontFamily = FontFamily.Monospace)
                }
            },
            confirmButton = { TextButton({ invite = null }) { Text("Done") } },
        )
    }
    joinText?.let { t ->
        AlertDialog(
            onDismissRequest = { joinText = null },
            title = { Text("Paste invitation") },
            text = { OutlinedTextField(t, { joinText = it }, placeholder = { Text("inlines://pair?…") }) },
            confirmButton = { Button({ MainActivity.pendingInvite.value = t.trim(); joinText = null }) { Text("Continue") } },
            dismissButton = { TextButton({ joinText = null }) { Text("Cancel") } },
        )
    }
    removing?.let { d ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text("Remove ${d.name}?") },
            text = { Text("It will no longer be able to connect. You can pair it again later.") },
            confirmButton = { Button({ c.removeDevice(d); removing = null }) { Text("Remove") } },
            dismissButton = { TextButton({ removing = null }) { Text("Cancel") } },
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
                        Text(p.name, style = MaterialTheme.typography.titleMedium)
                        Text(p.shortId, fontFamily = FontFamily.Monospace)
                        Spacer(Modifier.padding(4.dp))
                        Text("Check that the other device shows the same ID.")
                    }
                },
                onFailure = { Text("This is not a valid InLines invitation.") },
            )
        },
        confirmButton = {
            if (preview.isSuccess) Button({ c.join(uri); done() }) { Text("Pair") }
        },
        dismissButton = { TextButton(done) { Text("Cancel") } },
    )
}

// ---------------------------------------------------------------- Security

@Composable
private fun SecurityScreen(c: NodeController) {
    val s by c.state.collectAsStateWithLifecycle()
    val info = remember { securityInfo() }
    val uriHandler = androidx.compose.ui.platform.LocalUriHandler.current
    LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        item {
            Text(
                "InLines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server.",
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        item { ListItem(headlineContent = { Text("Key exchange") }, supportingContent = { Text(info.keyExchange) }) }
        item { ListItem(headlineContent = { Text("Device identity") }, supportingContent = { Text(info.signatures) }) }
        item { ListItem(headlineContent = { Text("Encryption") }, supportingContent = { Text(info.ciphers) }) }
        item { ListItem(headlineContent = { Text("Local state") }, supportingContent = { Text("${info.atRest} (Android Keystore)") }) }
        s.settings?.let { st ->
            item { HorizontalDivider(); Text("Settings", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 8.dp)) }
            item {
                ListItem(
                    headlineContent = { Text("Accept incoming connections") },
                    supportingContent = { Text(s.port?.let { "Port $it" } ?: "Not listening") },
                    trailingContent = { Switch(st.listen, { c.save(st.copy(listen = it)) }) },
                )
            }
            item {
                ListItem(
                    headlineContent = { Text("Find paired devices on this network") },
                    supportingContent = { Text("Rotating tags only your paired devices recognise") },
                    trailingContent = { Switch(st.discovery, { c.save(st.copy(discovery = it)) }) },
                )
            }
            item {
                ListItem(
                    headlineContent = { Text("Apply deletions from other devices") },
                    supportingContent = { Text("Deleted databases are always kept in the history") },
                    trailingContent = { Switch(st.propagateDeletes, { c.save(st.copy(propagateDeletes = it)) }) },
                )
            }
        }
        item { ListItem(headlineContent = { Text("Core version") }, supportingContent = { Text(info.coreVersion) }) }
        item { HorizontalDivider(); Text("About", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 8.dp)) }
        items(LINKS) { (title, url) ->
            ListItem(
                headlineContent = { Text(title) },
                supportingContent = { Text(url, style = MaterialTheme.typography.bodySmall) },
                modifier = Modifier.clickable { uriHandler.openUri(url) },
            )
        }
    }
}
