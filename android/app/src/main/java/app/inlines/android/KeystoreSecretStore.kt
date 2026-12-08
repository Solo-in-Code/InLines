// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import app.inlines.core.PlatformSecretStore
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The core's secrets (identity seed, storage key), encrypted with a
 * non-exportable AES-256 key held by the Android Keystore (StrongBox when
 * the device has one). The encrypted blobs live in no-backup storage.
 */
class KeystoreSecretStore(context: Context) : PlatformSecretStore {
    private val dir = File(context.noBackupFilesDir, "secrets").apply { mkdirs() }
    private val strongBox = Build.VERSION.SDK_INT >= 28 &&
        context.packageManager.hasSystemFeature(PackageManager.FEATURE_STRONGBOX_KEYSTORE)

    private fun masterKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        fun spec(useStrongBox: Boolean) = KeyGenParameterSpec.Builder(
            ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .apply { if (useStrongBox && Build.VERSION.SDK_INT >= 28) setIsStrongBoxBacked(true) }
            .build()
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        return try {
            gen.init(spec(strongBox)); gen.generateKey()
        } catch (e: Exception) {
            // StrongBox advertised but unusable: fall back to the TEE.
            if (strongBox) {
                gen.init(spec(false)); gen.generateKey()
            } else throw e
        }
    }

    private fun file(key: String): File {
        require(key.all { it.isLetterOrDigit() || it == '-' }) { "bad key name" }
        return File(dir, "$key.bin")
    }

    override fun get(key: String): ByteArray? {
        val f = file(key)
        if (!f.exists()) return null
        return try {
            val blob = f.readBytes()
            val c = Cipher.getInstance(TRANSFORM)
            c.init(Cipher.DECRYPT_MODE, masterKey(), GCMParameterSpec(128, blob, 0, IV_LEN))
            c.updateAAD(key.toByteArray())
            c.doFinal(blob, IV_LEN, blob.size - IV_LEN)
        } catch (e: Exception) {
            null
        }
    }

    override fun set(key: String, value: ByteArray): Boolean = try {
        val c = Cipher.getInstance(TRANSFORM)
        c.init(Cipher.ENCRYPT_MODE, masterKey())
        c.updateAAD(key.toByteArray())
        val ct = c.doFinal(value)
        val tmp = File(dir, ".$key.tmp")
        tmp.outputStream().use { out ->
            out.write(c.iv)
            out.write(ct)
            out.fd.sync()
        }
        tmp.renameTo(file(key))
    } catch (e: Exception) {
        false
    }

    override fun delete(key: String): Boolean {
        val f = file(key)
        return !f.exists() || f.delete()
    }

    companion object {
        private const val ALIAS = "app.inlines.master"
        private const val TRANSFORM = "AES/GCM/NoPadding"
        private const val IV_LEN = 12
    }
}
