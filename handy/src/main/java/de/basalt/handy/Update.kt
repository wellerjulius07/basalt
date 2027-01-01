package de.basalt.handy

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.provider.Settings
import androidx.core.content.edit
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/** Neue Fassung von der eigenen Zwischenstation. Android nimmt sie nur an, wenn sie mit demselben Schlüssel signiert ist. */
object Update {
    private const val DAY = 24 * 3600_000L

    /** Fragt höchstens alle sechs Stunden nach */
    fun look(c: Context, now: Boolean = false) {
        val p = Store.prefs(c)
        if (!now && System.currentTimeMillis() - p.getLong("geschaut", 0) < DAY / 4) return
        val l = Store.link(c) ?: return
        try {
            val j = JSONObject(String(load(l.base + "/basalt.json", 10_000)))
            p.edit(commit = true) { putInt("neu", j.getInt("nummer")); putString("summe", j.getString("sha256")); putLong("geschaut", System.currentTimeMillis()) }
            Store.refresh(c)
        } catch (_: Exception) {
            // beim nächsten Mal; ein fehlendes Update ist kein Fehler, der stören muss
        }
    }

    private fun load(u: String, max: Int): ByteArray {
        val c = URL(u).openConnection() as HttpURLConnection
        try {
            c.instanceFollowRedirects = false
            c.connectTimeout = 10_000
            c.readTimeout = 30_000
            check(c.responseCode == 200)
            val o = java.io.ByteArrayOutputStream()
            c.inputStream.use { s -> val b = ByteArray(65536); while (true) { val n = s.read(b); if (n < 0) break; o.write(b, 0, n); check(o.size() <= max) } }
            return o.toByteArray()
        } finally {
            c.disconnect()
        }
    }

    /** Lädt, prüft und übergibt an Android. Antwort: was schiefging, sonst null. Läuft nicht auf dem Hauptfaden. */
    fun install(c: Context): String? {
        val l = Store.link(c) ?: return "Erst mit dem PC verbinden."
        if (!c.packageManager.canRequestPackageInstalls()) {
            c.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${c.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return "Erlaube Basalt, Apps zu installieren, und tippe dann noch einmal."
        }
        return try {
            val apk = load(l.base + "/basalt.apk", 40_000_000)
            val sum = MessageDigest.getInstance("SHA-256").digest(apk).joinToString("") { "%02x".format(it) }
            if (sum != Store.prefs(c).getString("summe", null)) return "Die Datei ist nicht vollständig angekommen. Versuch es noch einmal."
            val pi = c.packageManager.packageInstaller
            val id = pi.createSession(PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply { setAppPackageName(c.packageName) })
            pi.openSession(id).use { s ->
                s.openWrite("basalt", 0, apk.size.toLong()).use { it.write(apk); s.fsync(it) }
                s.commit(PendingIntent.getBroadcast(c, id, Intent(c, Events::class.java).setAction("installiert"), PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT).intentSender)
            }
            null
        } catch (_: Exception) {
            "Das Update ließ sich nicht laden."
        }
    }

    /** Android fragt beim Menschen nach */
    fun answer(c: Context, i: Intent) {
        if (i.getIntExtra(PackageInstaller.EXTRA_STATUS, 0) != PackageInstaller.STATUS_PENDING_USER_ACTION) return
        @Suppress("DEPRECATION") val ask = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
        c.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

}
