package de.basalt.handy

import android.content.Context
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.util.concurrent.TimeUnit

object Sync {
    /** Schickt Wartendes, holt den neuesten Stand. `all`: auch was gerade erst eingegeben wurde. Antwort: hat es geklappt? */
    @Synchronized
    fun run(c: Context, all: Boolean = true): Boolean {
        val l = Store.link(c) ?: return true
        val e = try {
            for (part in Store.unsent(c, all).chunked(50)) {
                val items = part.map { JSONObject().put("id", it.getString("id")).put("blob", l.seal("op:${it.getString("id")}", it.getJSONObject("op").toString())) }
                // erst vormerken, dann senden: sonst ließe sich zurücknehmen, was schon unterwegs ist
                val ids = part.map { it.getString("id") }.toSet()
                Store.update(c) { if (it.getString("id") in ids) it.put("sent", true); true }
                try {
                    l.call("POST", "/v1/ops", JSONObject().put("items", JSONArray(items)))
                } catch (x: IOException) {
                    Store.update(c) { if (it.getString("id") in ids) it.put("sent", false); true }
                    throw x
                }
            }
            l.call("GET", "/v1/state?nr=${Store.nr(c)}")?.let { Store.stand(c, it.getLong("nr"), JSONObject(l.open("stand", it.getString("blob")))) }
            val want = Store.wanted(c)
            if (want > 0 && want != Store.prefs(c).getLong("nnr", 0)) l.call("GET", "/v1/notes?nr=0")?.let {
                Notes.save(c, l.open("notizen", it.getString("blob")))
                Store.prefs(c).edit().putLong("nnr", it.getLong("nr")).apply()
            }
            null
        } catch (x: IOException) {
            // „Unable to resolve host …“ hilft niemandem
            x.message?.takeIf { it.endsWith(".") } ?: OFFLINE
        } catch (_: Exception) {
            "Der Stand vom PC ist nicht lesbar. Verbinde das Handy neu."
        }
        Store.error(c, e)
        changed(c)
        return e == null
    }
    const val OFFLINE = "Kein Netz. Einträge warten hier."

    /** Nach jeder Änderung: Widget und Erinnerungen passen sich an */
    fun changed(c: Context) {
        DayWidget.show(c)
        Remind.plan(c)
    }

    /** Nach einer Eingabe: senden, sobald sie sich nicht mehr zurücknehmen lässt; ohne Netz, wenn es wieder da ist */
    fun soon(c: Context, now: Boolean = false) {
        changed(c)
        WorkManager.getInstance(c).enqueueUniqueWork("senden", ExistingWorkPolicy.REPLACE, OneTimeWorkRequestBuilder<SyncWorker>().setConstraints(net).setInitialDelay(if (now) 0 else Store.HOLD + 500, TimeUnit.MILLISECONDS).setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS).build())
    }

    fun regularly(c: Context) {
        WorkManager.getInstance(c).enqueueUniquePeriodicWork("abgleich", ExistingPeriodicWorkPolicy.KEEP, PeriodicWorkRequestBuilder<SyncWorker>(15, TimeUnit.MINUTES).setConstraints(net).build())
    }

    /** Verwirft einen Eintrag, den der PC nicht annimmt */
    fun drop(c: Context, id: String) {
        val l = Store.link(c)
        if (l != null && Store.sent(c, id)) {
            try { l.call("POST", "/v1/ops/done", JSONObject().put("ids", JSONArray(listOf(id)))) } catch (_: IOException) { Store.error(c, "Kein Netz, der Eintrag bleibt noch stehen."); return }
        }
        Store.update(c) { it.getString("id") != id }
    }

    /** Ersetzt einen abgelehnten Eintrag durch eine korrigierte Fassung und schickt sie sofort wieder los */
    @Synchronized
    fun retry(c: Context, oldId: String, newOp: JSONObject): String {
        val l = Store.link(c)
        if (l != null && Store.sent(c, oldId)) {
            runCatching { l.call("POST", "/v1/ops/done", JSONObject().put("ids", JSONArray(listOf(oldId)))) }
        }
        val newId = Store.requeue(c, oldId, newOp)
        soon(c, true)
        return newId
    }

    /** Trennt das Handy vom PC: leert optional die Zwischenstation (DELETE /v1/all), stoppt Hintergrundjobs und löscht lokale Daten. */
    @Synchronized
    fun disconnect(c: Context, wipeRelay: Boolean = true): Boolean {
        val l = Store.link(c)
        val wiped = if (wipeRelay && l != null) {
            try { l.call("DELETE", "/v1/all"); true } catch (_: IOException) { false }
        } else true
        runCatching {
            val wm = WorkManager.getInstance(c)
            wm.cancelUniqueWork("senden")
            wm.cancelUniqueWork("abgleich")
        }
        Store.disconnect(c)
        changed(c)
        return wiped
    }

    private val net = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()
}

class SyncWorker(c: Context, p: WorkerParameters) : Worker(c, p) {
    override fun doWork(): Result {
        if (!Sync.run(applicationContext)) return Result.retry()
        Update.look(applicationContext)
        return Result.success()
    }
}
