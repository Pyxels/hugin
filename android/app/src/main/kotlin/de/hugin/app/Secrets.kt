package de.hugin.app

import android.annotation.SuppressLint
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import de.hugin.bridge.BridgeException
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.KeyStoreException
import java.security.ProviderException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val KEYSTORE = "AndroidKeyStore"
private const val KEY = "secrets"
private const val CIPHER = "AES/GCM/NoPadding"
private const val TAG_BITS = 128
private const val IV_BYTES = 12

/** What is stored cannot be read, now or, when the Keystore has lost its key, ever again. */
class SecretUnreadable(cause: Exception) : Exception(cause)

/** What became of a key that was entered. */
sealed interface NewKey {
    data object Checking : NewKey

    data object Saved : NewKey

    /** [error] is null when the phone could not store it. */
    data class Refused(val error: BridgeException?) : NewKey
}

/** Small texts that only this phone can read: their key never leaves the Android Keystore. */
class Secrets(context: Context) {
    private val stored by lazy { context.getSharedPreferences("secrets", Context.MODE_PRIVATE) }

    /** Null when there is none. Throws [SecretUnreadable] when the Keystore does not decrypt it. */
    suspend fun read(name: String): String? =
        withContext(Dispatchers.IO) {
            try {
                stored.getString(name, null)?.let(::decrypt)
            } catch (e: GeneralSecurityException) {
                throw SecretUnreadable(e)
            } catch (e: ProviderException) {
                throw SecretUnreadable(e)
            }
        }

    /** Stores [values], null deletes. Returns false when that failed. */
    @SuppressLint("UseKtx") // Its `edit` does not say whether the commit failed.
    suspend fun write(values: Map<String, String?>): Boolean =
        withContext(Dispatchers.IO) {
            try {
                val editor = stored.edit()
                values.forEach { (name, value) -> editor.putString(name, value?.let(::encrypt)) }
                // Through a variable, or lint takes the result for unused.
                val isStored = editor.commit()
                isStored
            } catch (_: GeneralSecurityException) {
                false
            } catch (_: ProviderException) {
                false
            }
        }

    private fun encrypt(text: String): String {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key() ?: newKey())
        return Base64.encodeToString(cipher.iv + cipher.doFinal(text.toByteArray()), Base64.NO_WRAP)
    }

    private fun decrypt(text: String): String {
        val bytes = Base64.decode(text, Base64.NO_WRAP)
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(
            Cipher.DECRYPT_MODE,
            key() ?: throw KeyStoreException(),
            GCMParameterSpec(TAG_BITS, bytes, 0, IV_BYTES),
        )
        return String(cipher.doFinal(bytes, IV_BYTES, bytes.size - IV_BYTES))
    }

    private fun key(): SecretKey? =
        KeyStore.getInstance(KEYSTORE).apply { load(null) }.getKey(KEY, null) as SecretKey?

    private fun newKey(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        generator.init(
            KeyGenParameterSpec.Builder(KEY, purposes)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        )
        return generator.generateKey()
    }
}
