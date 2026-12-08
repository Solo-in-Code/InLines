// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.database.Cursor
import android.database.MatrixCursor
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract.Document
import android.provider.DocumentsContract.Root
import android.provider.DocumentsProvider
import java.io.File
import java.io.FileNotFoundException

/**
 * Makes vault folders available to KeePass apps through the system file
 * picker, so a database can be opened and saved **in place** while In Lines
 * keeps it synchronized. No storage permission is needed by either app.
 *
 * Document IDs are paths relative to the vaults root; every ID is resolved
 * and checked to stay inside that root, and only `.kdbx` files are shown or
 * can be created.
 */
class VaultDocumentsProvider : DocumentsProvider() {
    private val root: File by lazy { File(requireNotNull(context).filesDir, "vaults").apply { mkdirs() } }
    private val handler by lazy { Handler(Looper.getMainLooper()) }

    override fun onCreate(): Boolean = true

    private fun resolve(docId: String): File {
        if (docId == ROOT_ID) return root
        if (docId.contains("..") || docId.startsWith("/") || docId.contains('\\')) throw FileNotFoundException(docId)
        val f = File(root, docId).canonicalFile
        if (!f.path.startsWith(root.canonicalPath + File.separator)) throw FileNotFoundException(docId)
        return f
    }

    private fun idOf(f: File): String =
        if (f.canonicalPath == root.canonicalPath) ROOT_ID else f.canonicalPath.removePrefix(root.canonicalPath + File.separator)

    private fun visible(f: File) = !f.name.startsWith(".") && (f.isDirectory || f.name.endsWith(".kdbx", ignoreCase = true))

    override fun queryRoots(projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: ROOT_COLUMNS)
        c.newRow().apply {
            add(Root.COLUMN_ROOT_ID, ROOT_ID)
            add(Root.COLUMN_DOCUMENT_ID, ROOT_ID)
            add(Root.COLUMN_TITLE, requireNotNull(context).getString(R.string.provider_root))
            add(Root.COLUMN_FLAGS, Root.FLAG_LOCAL_ONLY or Root.FLAG_SUPPORTS_CREATE or Root.FLAG_SUPPORTS_IS_CHILD)
            add(Root.COLUMN_ICON, R.mipmap.ic_launcher)
            add(Root.COLUMN_AVAILABLE_BYTES, root.freeSpace)
        }
        return c
    }

    private fun addRow(c: MatrixCursor, f: File) {
        val isDir = f.isDirectory
        var flags = 0
        if (isDir && f != root) flags = flags or Document.FLAG_DIR_SUPPORTS_CREATE
        if (!isDir) flags = flags or Document.FLAG_SUPPORTS_WRITE or Document.FLAG_SUPPORTS_DELETE
        c.newRow().apply {
            add(Document.COLUMN_DOCUMENT_ID, idOf(f))
            add(Document.COLUMN_DISPLAY_NAME, if (f == root) "In Lines" else f.name)
            add(Document.COLUMN_MIME_TYPE, if (isDir) Document.MIME_TYPE_DIR else KDBX_MIME)
            add(Document.COLUMN_SIZE, if (isDir) null else f.length())
            add(Document.COLUMN_LAST_MODIFIED, f.lastModified())
            add(Document.COLUMN_FLAGS, flags)
        }
    }

    override fun queryDocument(documentId: String, projection: Array<out String>?): Cursor =
        MatrixCursor(projection ?: DOC_COLUMNS).also { addRow(it, resolve(documentId)) }

    override fun queryChildDocuments(parentId: String, projection: Array<out String>?, sortOrder: String?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        resolve(parentId).listFiles()?.filter(::visible)?.sortedBy { it.name.lowercase() }?.forEach { addRow(c, it) }
        return c
    }

    override fun isChildDocument(parentId: String, documentId: String): Boolean = try {
        val p = resolve(parentId).canonicalPath
        resolve(documentId).canonicalPath.startsWith(p + File.separator)
    } catch (e: FileNotFoundException) {
        false
    }

    override fun openDocument(documentId: String, mode: String, signal: CancellationSignal?): ParcelFileDescriptor {
        val f = resolve(documentId)
        if (f.isDirectory || !f.name.endsWith(".kdbx", true)) throw FileNotFoundException(documentId)
        val m = ParcelFileDescriptor.parseMode(mode)
        val writing = mode.contains('w')
        return if (writing) {
            // In Lines notices the change when the KeePass app closes the file.
            ParcelFileDescriptor.open(f, m, handler) { InLinesApplication.controller?.rescan() }
        } else {
            ParcelFileDescriptor.open(f, m)
        }
    }

    override fun createDocument(parentId: String, mimeType: String, displayName: String): String {
        val dir = resolve(parentId)
        if (dir == root || !dir.isDirectory) throw FileNotFoundException("create files inside a vault folder")
        var name = displayName.replace('/', '_').trimStart('.')
        if (!name.endsWith(".kdbx", true)) name += ".kdbx"
        var f = File(dir, name)
        var i = 2
        while (f.exists()) f = File(dir, name.removeSuffix(".kdbx") + " ($i).kdbx").also { i++ }
        if (!f.createNewFile()) throw FileNotFoundException(name)
        return idOf(f)
    }

    override fun deleteDocument(documentId: String) {
        val f = resolve(documentId)
        if (f.isDirectory || !f.delete()) throw FileNotFoundException(documentId)
        InLinesApplication.controller?.rescan()
    }

    companion object {
        private const val ROOT_ID = "root"
        private const val KDBX_MIME = "application/x-keepass2"
        private val ROOT_COLUMNS = arrayOf(
            Root.COLUMN_ROOT_ID, Root.COLUMN_DOCUMENT_ID, Root.COLUMN_TITLE,
            Root.COLUMN_FLAGS, Root.COLUMN_ICON, Root.COLUMN_AVAILABLE_BYTES,
        )
        private val DOC_COLUMNS = arrayOf(
            Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE,
            Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED, Document.COLUMN_FLAGS,
        )
    }
}
