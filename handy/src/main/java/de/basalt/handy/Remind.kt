package de.basalt.handy

import android.Manifest
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.PendingIntent.FLAG_IMMUTABLE
import android.app.PendingIntent.FLAG_UPDATE_CURRENT
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import androidx.core.content.edit
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit

/** Ein Auftrag an [Events], eindeutig je Aktion und Eintrag */
fun event(c: Context, action: String, key: String): PendingIntent =
    PendingIntent.getBroadcast(c, 0, Intent(c, Events::class.java).setAction(action).setData(Uri.fromParts("basalt", key, null)), FLAG_IMMUTABLE or FLAG_UPDATE_CURRENT)
fun screen(c: Context, a: Class<*>, action: String? = null): PendingIntent = PendingIntent.getActivity(c, 0, Intent(c, a).setAction(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), FLAG_IMMUTABLE or FLAG_UPDATE_CURRENT)

/**
 * Erinnert an Routinen mit Uhrzeit; an Termine erinnert schon der Kalender.
 * Was zur selben Zeit ansteht, kommt als eine Meldung. Dazu auf Wunsch ein Blick auf den Tag am Morgen und Offenes am Abend.
 */
object Remind {
    private const val ROUTINE = "routinen"
    private const val DAY = "tag"
    private const val CLOCK = "uhr"
    private fun due(m: Model) = m.items.filter { it.from == "routine" && it.time != null && it.open }
    private fun slot(i: Item) = LocalDateTime.of(i.day, i.time).toString()
    private fun millis(t: LocalDateTime) = t.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()

    /** Legt alle Wecker neu. Darf beliebig oft laufen, auch nach Neustart, Zeitumstellung und Update. */
    fun plan(c: Context) {
        val m = Store.model.value
        val am = c.getSystemService(AlarmManager::class.java)
        val p = c.getSharedPreferences("wecker", Context.MODE_PRIVATE)
        val now = LocalDateTime.now()
        val want = mutableMapOf<String, LocalDateTime>()
        if (m.set.remind) for (i in due(m)) want["r|${slot(i)}"] = LocalDateTime.of(i.day, i.time).minusMinutes(m.set.lead.toLong())
        for (k in 0L..1L) {
            val d = now.toLocalDate().plusDays(k)
            if (m.set.morning) want["m|$d"] = d.atTime(if (m.set.weekendAt > 0 && d.dayOfWeek.value > 5) m.set.weekendAt else m.set.morningAt, 0)
            if (m.set.evening) want["a|$d"] = d.atTime(21, 30)
        }
        // in der Pause schweigt alles; um Mitternacht braucht das Widget den neuen Tag
        m.set.pause?.let { p -> want.values.removeIf { it.toLocalDate() <= p } }
        want["n|${now.toLocalDate().plusDays(1)}"] = now.toLocalDate().plusDays(1).atTime(0, 1)
        m.clock?.let { want["u|"] = LocalDateTime.ofInstant(it.since, ZoneId.systemDefault()).plusHours(3) }
        val next = want.filterValues { it > now }
        for (k in p.getStringSet("keys", emptySet())!! - next.keys) am.cancel(event(c, "erinnern", k))
        for ((k, t) in next) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, millis(t), event(c, "erinnern", k))
        p.edit { putStringSet("keys", next.keys.toSet()) }
        // alles abgehakt: die Meldung ist überholt
        val nm = c.getSystemService(NotificationManager::class.java)
        val open = due(m).map { "r|${slot(it)}" }.toSet()
        nm.activeNotifications.filter { it.tag?.startsWith("r|") == true && it.tag !in open }.forEach { nm.cancel(it.tag, 1) }
    }

    private fun build(c: Context, channel: String, title: String, text: String): Notification.Builder {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannels(listOf(NotificationChannel(ROUTINE, "Routinen", NotificationManager.IMPORTANCE_HIGH), NotificationChannel(DAY, "Blick auf den Tag", NotificationManager.IMPORTANCE_DEFAULT), NotificationChannel(CLOCK, "Stoppuhr", NotificationManager.IMPORTANCE_LOW)))
        // auf dem Sperrbildschirm steht nur, dass etwas ansteht
        val short = Notification.Builder(c, channel).setSmallIcon(R.drawable.meldung).setContentTitle("Basalt").setContentText("Etwas steht an").build()
        return Notification.Builder(c, channel).setSmallIcon(R.drawable.meldung).setColor(c.getColor(R.color.glut)).setContentTitle(title).setContentText(text).setContentIntent(screen(c, MainActivity::class.java)).setAutoCancel(true).setVisibility(Notification.VISIBILITY_PRIVATE).setPublicVersion(short)
    }
    private fun action(name: String, i: PendingIntent) = Notification.Action.Builder(null, name, i).build()

    fun show(c: Context, key: String) {
        if (!allowed(c)) return
        val m = Store.model.value
        val d = LocalDate.now()
        val n = when (key.substringBefore("|")) {
            "r" -> {
                val l = due(m).filter { slot(it) == key.drop(2) }
                if (l.isEmpty()) return
                val t = l.first().time
                build(c, ROUTINE, if (l.size == 1) l[0].text else "${l.size} Routinen um $t", if (l.size == 1) "$t · ${l[0].kind.label}" else l.joinToString(", ") { it.text })
                    .addAction(action(if (l.size == 1) "Erledigt" else "Alle erledigt", event(c, "fertig", key))).addAction(action("In 30 Minuten", event(c, "spaeter", key))).apply { if (l.size == 1) addAction(action("Auslassen", event(c, "aus", key))) }
            }
            "m" -> {
                val l = m.today(d).filter { it.open }
                val soon = m.limits.filter { ChronoUnit.DAYS.between(d, it.first) in listOf(0L, 1L, 3L, 7L) }.map { "${it.second} ${Words.inDays(ChronoUnit.DAYS.between(d, it.first))}" }
                if (l.isEmpty() && soon.isEmpty()) return
                val lines = l.take(5).map { (it.time?.let { t -> "$t " } ?: "") + it.text } + soon
                build(c, DAY, if (l.isEmpty()) "Frist" else if (l.size == 1) "Heute: ${l[0].text}" else "Heute stehen ${l.size} Dinge an", lines.first()).setStyle(Notification.BigTextStyle().bigText(lines.joinToString("\n")))
            }
            "n" -> return Sync.changed(c)
            "u" -> build(c, DAY, "Läuft die Uhr noch?", "${m.clock?.text?.ifBlank { m.clock.kind.label } ?: return} seit drei Stunden").addAction(action("Fertig und loggen", event(c, "stopp", "uhr")))
            "t" -> build(c, ROUTINE, "Die Probe hat geklappt", "So melden sich deine Routinen.")
            else -> {
                val l = m.today(d).filter { it.open && it.day == d && it.tick }
                if (l.isEmpty()) return
                build(c, DAY, if (l.size == 1) "Noch offen: ${l[0].text}" else "Noch ${l.size} offen", "Abhaken, auslassen oder auf morgen legen").setStyle(Notification.BigTextStyle().bigText(l.take(6).joinToString("\n") { it.text }))
            }
        }
        c.getSystemService(NotificationManager::class.java).notify(key, 1, n.build())
    }

    fun later(c: Context, key: String) {
        c.getSystemService(NotificationManager::class.java).cancel(key, 1)
        c.getSystemService(AlarmManager::class.java).setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, System.currentTimeMillis() + 30 * 60_000, event(c, "nochmal", key))
    }

    /** „Erledigt“ oder „Auslassen“ aus der Meldung */
    fun done(c: Context, key: String, skip: Boolean) {
        due(Store.model.value).filter { slot(it) == key.drop(2) && it.day <= LocalDate.now() }.forEach { Store.add(c, Ops.tick(it, true, skip)) }
        c.getSystemService(NotificationManager::class.java).cancel(key, 1)
        Sync.soon(c, true)
    }

    /** Laufende Stoppuhr; Android zählt selbst, die App muss dafür nicht laufen */
    fun clock(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        val k = Store.model.value.clock ?: return nm.cancel("uhr", 2)
        if (!allowed(c)) return
        nm.notify("uhr", 2, build(c, CLOCK, k.text.ifBlank { k.kind.label }, "Läuft seit ${k.since.atZone(ZoneId.systemDefault()).toLocalTime().truncatedTo(ChronoUnit.MINUTES)}").setUsesChronometer(true).setShowWhen(true).setWhen(k.since.toEpochMilli()).setOngoing(true).setAutoCancel(false).setCategory(Notification.CATEGORY_STOPWATCH)
            .addAction(action("Fertig und loggen", event(c, "stopp", "uhr"))).build())
    }

    fun test(c: Context) = c.getSystemService(AlarmManager::class.java).setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, System.currentTimeMillis() + 60_000, event(c, "erinnern", "t|"))

    /** Was Android braucht, damit Erinnerungen pünktlich kommen */
    fun health(c: Context): List<Check> {
        val go = { a: String, d: Uri? -> { c.startActivity(Intent(a, d).putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, c.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
        val self = Uri.parse("package:${c.packageName}")
        val p = c.getSharedPreferences("wecker", Context.MODE_PRIVATE).getStringSet("keys", emptySet())!!.filter { it.startsWith("r|") || it.startsWith("m|") || it.startsWith("a|") }
        return listOf(
            Check("Benachrichtigungen", allowed(c) && c.getSystemService(NotificationManager::class.java).areNotificationsEnabled(), "Ohne Erlaubnis bleibt alles still", go(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS, null)),
            Check("Pünktliche Wecker", c.getSystemService(AlarmManager::class.java).canScheduleExactAlarms(), "Sonst kommen sie bis zu einer Stunde später", go(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, self)),
            Check("Akku", !c.getSystemService(android.app.ActivityManager::class.java).isBackgroundRestricted, "Die App darf nicht auf „Eingeschränkt“ stehen", go(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, self)),
            Check("Geplant", p.isNotEmpty(), if (p.isEmpty()) "Gerade steht nichts an" else "${p.size} Erinnerungen stehen bereit"),
        )
    }

    fun allowed(c: Context) = Build.VERSION.SDK_INT < 33 || c.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
}

/** Wecker, Knöpfe in Meldung und Widget, Neustart des Handys */
class Events : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        Store.refresh(c)
        val key = i.data?.schemeSpecificPart
        when (i.action) {
            "erinnern", "nochmal" -> Remind.show(c, key ?: return)
            "spaeter" -> Remind.later(c, key ?: return)
            "fertig" -> Remind.done(c, key ?: return, false)
            "aus" -> Remind.done(c, key ?: return, true)
            "stopp" -> { Store.stop(c); Remind.clock(c); Sync.soon(c, true); Tiles.refresh(c) }
            "haken" -> {
                val m = Store.model.value
                m.items.find { it.key == i.getStringExtra("key") && it.open && m.canTick(it, LocalDate.now()) }?.let { Store.add(c, Ops.tick(it, true)); Sync.soon(c) }
            }
            "installiert" -> Update.answer(c, i)
            else -> { Sync.changed(c); Remind.clock(c) }
        }
    }
}

private fun TileService.open(action: String?) {
    val i = Intent(this, LogActivity::class.java).setAction(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated")
    if (Build.VERSION.SDK_INT >= 34) startActivityAndCollapse(screen(this, LogActivity::class.java, action)) else startActivityAndCollapse(i)
}

class LogTile : TileService() {
    override fun onClick() = unlockAndRun { open(null) }
}

/** Zweite Kachel: Stoppuhr starten, beim nächsten Tipp stoppen und loggen */
class ClockTile : TileService() {
    override fun onStartListening() = draw()
    override fun onClick() {
        Store.refresh(this)
        if (Store.model.value.clock == null) unlockAndRun { open("uhr") }
        else { Store.stop(this); Remind.clock(this); Sync.soon(this, true); draw() }
    }
    private fun draw() {
        Store.refresh(this)
        val k = Store.model.value.clock
        qsTile?.run {
            state = if (k == null) Tile.STATE_INACTIVE else Tile.STATE_ACTIVE
            label = k?.text?.ifBlank { k.kind.label } ?: "Stoppuhr"
            subtitle = k?.let { "seit ${it.since.atZone(ZoneId.systemDefault()).toLocalTime().truncatedTo(ChronoUnit.MINUTES)}" }
            updateTile()
        }
    }
}
object Tiles {
    /** Ohne angelegte Kachel gibt es nichts aufzufrischen */
    fun refresh(c: Context) { runCatching { TileService.requestListeningState(c, android.content.ComponentName(c, ClockTile::class.java)) } }
}
