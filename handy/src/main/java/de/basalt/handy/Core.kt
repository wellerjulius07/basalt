package de.basalt.handy

import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.security.GeneralSecurityException
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** Verbindung zur Zwischenstation. Zugang und Inhaltsschlüssel entstehen aus dem Schlüssel im QR-Code, genau wie am PC. */
class Link(val base: String, private val master: ByteArray) {
    val token: String = enc(hmac("basalt zugang"))
    val key: ByteArray = hmac("basalt inhalt")
    val code: String get() = "$base/#${enc(master)}"

    private fun hmac(name: String): ByteArray = Mac.getInstance("HmacSHA256").run { init(SecretKeySpec(master, "HmacSHA256")); doFinal(name.toByteArray()) }

    fun seal(about: String, text: String): String {
        val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
        return enc(nonce + cipher(Cipher.ENCRYPT_MODE, nonce, about).doFinal(text.toByteArray()))
    }

    @Throws(GeneralSecurityException::class)
    fun open(about: String, blob: String): String {
        val b = try { Base64.getUrlDecoder().decode(blob) } catch (_: IllegalArgumentException) { ByteArray(0) }
        if (b.size < 28) throw GeneralSecurityException("zu kurz")
        return String(cipher(Cipher.DECRYPT_MODE, b.copyOf(12), about).doFinal(b, 12, b.size - 12))
    }

    private fun cipher(mode: Int, nonce: ByteArray, about: String) = Cipher.getInstance("AES/GCM/NoPadding").apply { init(mode, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce)); updateAAD(about.toByteArray()) }

    /** Antwort als JSON, `null` bei 204. Folgt keiner Umleitung, damit der Zugang nirgendwo anders landet. */
    fun call(method: String, path: String, body: JSONObject? = null): JSONObject? {
        val c = URL(base + path).openConnection() as HttpURLConnection
        try {
            c.requestMethod = method
            c.instanceFollowRedirects = false
            c.connectTimeout = 10_000
            c.readTimeout = 20_000
            c.setRequestProperty("Authorization", "Bearer $token")
            if (body != null) {
                c.doOutput = true
                c.setRequestProperty("Content-Type", "application/json")
                c.outputStream.use { it.write(body.toString().toByteArray()) }
            }
            return when (val n = c.responseCode) {
                204 -> null
                in 200..299 -> JSONObject(c.inputStream.use { String(it.readBytes()) })
                401 -> throw IOException("Der Zugang gilt nicht mehr. Verbinde das Handy neu.")
                else -> throw IOException("Die Zwischenstation antwortet mit Fehler $n.")
            }
        } finally {
            c.disconnect()
        }
    }

    companion object {
        fun enc(b: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(b)

        /** Nimmt den Link aus dem QR-Code (`https://…/#Schlüssel`) oder den Knopf der Seite (`basalt://verbinden?s=…&k=…`). */
        fun parse(text: String): Link? = try {
            val u = URI(text.trim())
            val (base, k) = if (u.scheme == "basalt") {
                val q = u.rawQuery.split("&").associate { it.substringBefore("=") to java.net.URLDecoder.decode(it.substringAfter("="), "UTF-8") }
                q.getValue("s") to q.getValue("k")
            } else text.trim().substringBefore("#") to u.fragment
            val b = URI(base.trimEnd('/'))
            val key = Base64.getUrlDecoder().decode(k)
            // ohne TLS nur auf demselben Gerät, zum Testen
            if ((b.scheme == "https" || (b.scheme == "http" && b.host == "127.0.0.1")) && !b.host.isNullOrEmpty() && b.userInfo == null && b.rawPath.isNullOrEmpty() && b.rawQuery == null && key.size == 32) Link(b.toString(), key) else null
        } catch (_: Exception) {
            null
        }
    }
}

fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }
fun JSONArray.strings(): List<String> = (0 until length()).map { getString(it) }
/** `optString` macht aus null den Text "null" */
fun JSONObject.text(k: String): String? = if (isNull(k)) null else optString(k)
