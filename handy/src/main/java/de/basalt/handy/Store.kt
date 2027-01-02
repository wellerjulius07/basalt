package de.basalt.handy

import android.content.Context
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import java.util.Locale

/** Arten wie am PC: Kennung, Name, Zeichen aus der Phosphor-Schrift, Farbe */
enum class Kind(val id: String, val label: String, val icon: String, val color: Long) {
    TRAINING("training", "Training", "\uE0B6", 0xFFB79BE8),
    KAJAK("kajak", "Kajak", "\uE6DE", 0xFF7FB4E6),
    GEWICHT("gewicht", "Gewicht", "\uE750", 0xFF7FD0B6),
    CONTENT("content", "Content", "\uE8C2", 0xFFE8A35C),
    LERNEN("lernen", "Lernen", "\uE62C", 0xFFD9CF7A),
    IDEE("idee", "Idee", "\uE2DC", 0xFFFFE0A8),
    AUFGABE("aufgabe", "Aufgabe", "\uE186", 0xFFE58AA5),
    NOTIZ("notiz", "Notiz", "\uE34C", 0xFF9AA3B8);

    companion object {
        fun of(id: String?) = entries.find { it.id == id } ?: NOTIZ
    }
}

data class Item(val day: LocalDate, val time: LocalTime?, val text: String, val kind: Kind, val done: Boolean, val from: String, val note: String?, val tick: Boolean, val skip: Boolean = false) {
    val key get() = "$day|${time ?: ""}|$text|${note ?: ""}"
    val open get() = !done && !skip
}
data class Entry(val day: LocalDate, val time: String, val kind: Kind?, val text: String, val op: String? = null)
data class Task(val area: String, val note: String, val text: String, val day: LocalDate?, val short: String) {
    val key get() = "$note|$text"
    val title get() = note.substringAfterLast('/').removeSuffix(".md")
}
data class Routine(val text: String, val time: LocalTime?, val kind: Kind, val days: List<Boolean>)
data class Stuck(val id: String, val text: String, val reason: String)
data class Clock(val since: Instant, val kind: Kind, val text: String)

/** Einstellungen am Handy */
data class Settings(val remind: Boolean = false, val lead: Int = 0, val morning: Boolean = false, val morningAt: Int = 7, val evening: Boolean = false, val lock: Boolean = false, val hide: Boolean = false, val weekendAt: Int = 0, val theme: Int = 0, val weight: Boolean = true, val pause: LocalDate? = null)

/** Alles, was die Oberfläche zeigt: letzter Stand vom PC, darüber die eigenen Einträge, die noch unterwegs sind */
data class Model(
    val linked: Boolean = false,
    val host: String = "",
    val items: List<Item> = emptyList(),
    val tasks: List<Task> = emptyList(),
    val routines: List<Routine> = emptyList(),
    val limits: List<Pair<LocalDate, String>> = emptyList(),
    val log: List<Entry> = emptyList(),
    val weight: List<Pair<LocalDate, Double>> = emptyList(),
    val goal: Double? = null,
    val rhythm: List<String> = emptyList(),
    val stand: Instant? = null,
    val calendar: String? = null,
    val waiting: Int = 0,
    val stuck: List<Stuck> = emptyList(),
    val error: String? = null,
    val set: Settings = Settings(),
    val clock: Clock? = null,
    /** Nummer einer neueren Fassung auf der Zwischenstation */
    val update: Int? = null,
) {
    /** Heute samt liegengebliebenen Aufgaben. Rechnet selbst, damit die Liste auch nach Mitternacht ohne PC stimmt. */
    fun today(d: LocalDate) = items.filter { it.day == d || late(it, d) }.sortedWith(compareBy({ it.day }, { it.time ?: LocalTime.MIN }, { it.text }))
    fun late(i: Item, d: LocalDate) = i.day < d && i.open && (i.from == "aufgabe" || i.from == "frist")
    fun on(d: LocalDate) = items.filter { it.day == d }.sortedWith(compareBy({ it.time ?: LocalTime.MIN }, { it.text }))
    fun canTick(i: Item, d: LocalDate) = i.tick && (i.day == d || i.from == "aufgabe")
    /** Was als Nächstes dran ist: bis zu einer Stunde nach der Uhrzeit gilt etwas noch als dran */
    fun next(now: LocalDateTime): Item? = today(now.toLocalDate()).filter { it.open && it.day == now.toLocalDate() && it.time != null && it.time >= now.toLocalTime().let { t -> if (t.hour == 0) LocalTime.MIN else t.minusHours(1) } }.minByOrNull { it.time!! }
}

/** Baut die Einträge für den PC */
object Ops {
    fun now(): String = Instant.now().truncatedTo(ChronoUnit.SECONDS).toString()
    private fun at(t: LocalDateTime) = t.atZone(ZoneId.systemDefault()).toInstant().truncatedTo(ChronoUnit.SECONDS).toString()

    fun log(text: String, kind: Kind?, at: LocalDateTime? = null): JSONObject = JSONObject().put("op", "nachtragen").put("text", text.trim()).put("erstellt", at?.let(::at) ?: now()).apply { kind?.let { put("art", it.id) } }
    fun task(text: String, day: LocalDate?) = log(if (day == null) text else "${Words.short(day)} $text", Kind.AUFGABE)
    fun tick(i: Item, on: Boolean, skip: Boolean = false): JSONObject = JSONObject().put("op", "haken").put("tag", i.day.toString()).put("text", i.text).put("art", i.kind.id).put("an", on).put("erstellt", now()).apply { i.time?.let { put("zeit", it.toString()) }; i.note?.let { put("notiz", it) }; if (skip) put("aus", true) }
    /** Routine an einem vergangenen Tag nachtragen */
    fun late(r: Routine, d: LocalDate) = tick(Item(d, r.time, r.text, r.kind, false, "routine", null, true), true)
    /** Neue Aufgabe zu den anderen in einer bestimmten Notiz */
    fun taskIn(note: String, text: String, day: LocalDate?): JSONObject = JSONObject().put("op", "aufgabe").put("notiz", note).put("text", (day?.let { Words.short(it) + " " } ?: "") + text.trim())
    fun rename(t: Task, to: String): JSONObject = JSONObject().put("op", "umbenennen").put("notiz", t.note).put("aufgabe", t.text).put("neu", to.trim())
    fun note(title: String, text: String): JSONObject = JSONObject().put("op", "neu").put("titel", title.trim()).put("text", text.trim())
    fun append(path: String, text: String): JSONObject = JSONObject().put("op", "anhaengen").put("notiz", path).put("text", text.trim())
    fun tick(t: Task, on: Boolean): JSONObject = JSONObject().put("op", "haken").put("notiz", t.note).put("text", t.short).put("aufgabe", t.text).put("an", on).put("erstellt", now())
    fun move(t: Task, to: LocalDate?): JSONObject = JSONObject().put("op", "verschieben").put("notiz", t.note).put("aufgabe", t.text).put("auf", to?.toString() ?: "")
    fun delete(e: Entry): JSONObject = JSONObject().put("op", "streichen").put("tag", e.day.toString()).put("zeit", e.time).put("text", e.text).put("art", e.kind?.id ?: "notiz")
    fun edit(e: Entry, text: String, kind: Kind, time: String): JSONObject = delete(e).put("op", "bessern").put("neu", JSONObject().put("text", text.trim()).put("art", kind.id).put("zeit", time))

    /** Übernimmt bearbeiteten Text/Titel in eine vorhandene Operation für einen erneuten Versuch */
    fun withEditedText(op: JSONObject, text: String, title: String? = null): JSONObject {
        val copy = JSONObject(op.toString())
        val clean = text.trim()
        when (copy.optString("op")) {
            "neu" -> {
                if (title != null) copy.put("titel", title.trim())
                copy.put("text", clean)
            }
            "bessern" -> {
                val neu = copy.optJSONObject("neu")?.let { JSONObject(it.toString()) } ?: JSONObject()
                neu.put("text", clean)
                copy.put("neu", neu)
            }
            "umbenennen" -> copy.put("neu", clean)
            else -> copy.put("text", clean)
        }
        return copy
    }
}

/** Gemerkter Zustand. Alles liegt im privaten Speicher der App. */
object Store {
    val model = MutableStateFlow(Model())
    /** So lange lässt sich ein Eintrag einfach zurücknehmen, bevor er hinausgeht */
    const val HOLD = 5_000L

    fun prefs(c: Context) = c.applicationContext.getSharedPreferences("basalt", Context.MODE_PRIVATE)
    private fun ops(c: Context): List<JSONObject> = JSONArray(prefs(c).getString("ops", "[]")).objects()

    fun link(c: Context): Link? = prefs(c).getString("link", null)?.let(Safe::open)?.let(Link::parse)

    @Synchronized
    fun connect(c: Context, l: Link) {
        val same = link(c)?.code == l.code
        // ein anderer PC kennt den alten Stand nicht; eigene Einträge, die noch warten, gehen mit
        prefs(c).edit(commit = true) { putString("link", Safe.close(l.code)); if (!same) { remove("stand"); remove("nr"); remove("nnr"); putString("ops", JSONArray(ops(c).map { it.put("sent", false) }).toString()) } }
        refresh(c)
    }

    @Synchronized
    fun disconnect(c: Context) {
        prefs(c).edit(commit = true) { listOf("link", "stand", "nr", "error", "nnr", "ops", "neu", "summe", "geschaut").forEach(::remove) }
        Notes.save(c, "[]")
        refresh(c)
    }

    fun refresh(c: Context) { model.value = read(c) }

    @Synchronized
    fun add(c: Context, op: JSONObject): String {
        val id = Link.enc(ByteArray(12).also { java.security.SecureRandom().nextBytes(it) })
        val o = JSONObject().put("id", id).put("op", op).put("sent", false).put("am", System.currentTimeMillis())
        prefs(c).edit(commit = true) { putString("ops", JSONArray(ops(c) + o).toString()) }
        refresh(c)
        return id
    }

    /** Nimmt einen Eintrag zurück, solange er noch hier liegt */
    @Synchronized
    fun undo(c: Context, id: String): Boolean {
        if (sent(c, id)) return false
        update(c) { it.getString("id") != id }
        return true
    }

    @Synchronized
    fun update(c: Context, f: (JSONObject) -> Boolean) {
        prefs(c).edit(commit = true) { putString("ops", JSONArray(ops(c).filter(f)).toString()) }
        refresh(c)
    }

    @Synchronized
    fun unsent(c: Context, all: Boolean = true) = ops(c).filter { !it.getBoolean("sent") }.let { l -> if (all) l else l.takeWhile { System.currentTimeMillis() - it.optLong("am") >= HOLD } }
    fun sent(c: Context, id: String) = ops(c).any { it.getString("id") == id && it.getBoolean("sent") }
    fun opOf(c: Context, id: String): JSONObject? = ops(c).find { it.getString("id") == id }?.optJSONObject("op")?.let { JSONObject(it.toString()) }

    /** Ersetzt einen abgelehnten Eintrag lokal durch eine korrigierte Fassung mit neuer Kennung */
    @Synchronized
    fun requeue(c: Context, oldId: String, newOp: JSONObject): String {
        val id = Link.enc(ByteArray(12).also { java.security.SecureRandom().nextBytes(it) })
        val fresh = JSONObject().put("id", id).put("op", newOp).put("sent", false).put("am", System.currentTimeMillis())
        prefs(c).edit(commit = true) { putString("ops", JSONArray(ops(c).filter { it.getString("id") != oldId } + fresh).toString()) }
        refresh(c)
        return id
    }

    fun nr(c: Context) = prefs(c).getLong("nr", 0)
    /** Welche Fassung der Notizen der PC zuletzt geschickt hat; 0: keine freigegeben */
    fun wanted(c: Context) = prefs(c).getString("stand", null)?.let { JSONObject(it).optLong("notizen", 0) } ?: 0

    /** Neuer Stand vom PC; was er als erledigt meldet, wartet nicht mehr */
    @Synchronized
    fun stand(c: Context, nr: Long, j: JSONObject) {
        val done = j.optJSONArray("erledigt")?.strings()?.toSet() ?: emptySet()
        prefs(c).edit(commit = true) {
            putString("stand", j.toString())
            putLong("nr", nr)
            putString("ops", JSONArray(ops(c).filter { it.getString("id") !in done }).toString())
        }
        refresh(c)
    }

    fun error(c: Context, e: String?) {
        if (e != prefs(c).getString("error", null)) prefs(c).edit { putString("error", e) }
        refresh(c)
    }

    fun set(c: Context, s: Settings) {
        prefs(c).edit(commit = true) { putBoolean("remind", s.remind); putInt("lead", s.lead); putBoolean("morning", s.morning); putInt("morningAt", s.morningAt); putBoolean("evening", s.evening); putBoolean("lock", s.lock); putBoolean("hide", s.hide); putInt("weekendAt", s.weekendAt); putInt("theme", s.theme); putBoolean("weight", s.weight); putString("pause", s.pause?.toString()) }
        refresh(c)
    }

    fun clock(c: Context, k: Clock?) {
        prefs(c).edit(commit = true) { if (k == null) remove("clock") else putString("clock", JSONObject().put("since", k.since.toEpochMilli()).put("art", k.kind.id).put("text", k.text).toString()) }
        refresh(c)
    }

    /** Stoppt die Uhr und loggt die Dauer. Unter einer Minute zählt nichts. */
    fun stop(c: Context): String? {
        val k = prefs(c).getString("clock", null)?.let(::JSONObject)?.let(::clockOf) ?: return null
        clock(c, null)
        val min = Math.round(java.time.Duration.between(k.since, Instant.now()).seconds / 60.0).toInt()
        return if (min < 1) null else add(c, Ops.log("${k.text.ifBlank { k.kind.label }} ${Words.span(min)}", k.kind))
    }
    private fun clockOf(j: JSONObject) = Clock(Instant.ofEpochMilli(j.getLong("since")), Kind.of(j.text("art")), j.getString("text"))

    /** Was einem Log noch fehlt, sonst null */
    fun lacks(text: String, kind: Kind?): String? {
        val t = text.trim()
        if (t.isEmpty()) return "Da steht noch nichts."
        if (t.length > 2000) return "Das ist zu lang für einen Log."
        val w = t.lowercase().split(Regex("\\s+"))
        if ((kind == Kind.GEWICHT || (kind == null && w.size == 1 && w[0] in listOf("gewicht", "gewogen", "waage"))) && !Regex("\\d{2,3}").containsMatchIn(t)) return "Zum Gewicht fehlt die Zahl, zum Beispiel 72,8."
        return null
    }

    fun settings(c: Context) = prefs(c).run { Settings(getBoolean("remind", false), getInt("lead", 0), getBoolean("morning", false), getInt("morningAt", 7), getBoolean("evening", false), getBoolean("lock", false), getBoolean("hide", false), getInt("weekendAt", 0), getInt("theme", 0), getBoolean("weight", true), getString("pause", null)?.let(LocalDate::parse)) }

    private fun read(c: Context): Model {
        val p = prefs(c)
        val l = link(c)
        val s = p.getString("stand", null)?.let { JSONObject(it) } ?: JSONObject()
        val all = ops(c)
        val list = { k: String -> s.optJSONArray(k)?.objects() ?: emptyList() }
        var items = list("posten").map { Item(LocalDate.parse(it.getString("tag")), it.text("zeit")?.let(LocalTime::parse), it.getString("text"), Kind.of(it.text("art")), it.getBoolean("fertig"), it.getString("von"), it.text("notiz"), it.optBoolean("haken"), it.optBoolean("aus")) }
        var tasks = list("aufgaben").map { Task(it.getString("bereich"), it.getString("notiz"), it.getString("text"), it.text("tag")?.let(LocalDate::parse), it.text("kurz") ?: it.getString("text")) }
        var log = list("log").map { Entry(LocalDate.parse(it.getString("tag")), it.getString("zeit"), Kind.of(it.text("art")), it.getString("text")) }
        for (o in all) {
            val op = o.getJSONObject("op")
            val (id, text, note) = Triple(o.getString("id"), op.text("text") ?: "", op.text("notiz"))
            when (op.getString("op")) {
                "haken" -> {
                    val (on, skip) = op.getBoolean("an") to op.optBoolean("aus")
                    val full = op.text("aufgabe")
                    val t = tasks.find { it.note == note && if (full != null) it.text == full else it.short == text && it.day?.toString() == op.text("tag") }
                    if (t != null && on) tasks = tasks - t
                    val hit = { i: Item -> i.note == note && i.text == text && if (full != null) i.day == t?.day else i.day.toString() == op.text("tag") && i.time?.toString() == op.text("zeit") }
                    items = items.map { if (hit(it)) it.copy(done = on && !skip, skip = on && skip) else it }
                    val day = op.text("tag")?.let(LocalDate::parse)
                    if (note == null && on && !skip && day != null && day < LocalDate.now()) log = log + Entry(day, op.text("zeit") ?: "12:00", Kind.of(op.text("art")), text + (op.text("zeit")?.let { " ($it)" } ?: ""), id)
                }
                "verschieben" -> {
                    val to = op.text("auf")?.takeIf { it.isNotEmpty() }?.let(LocalDate::parse)
                    val t = tasks.find { it.note == note && it.text == op.getString("aufgabe") } ?: continue
                    tasks = tasks.map { if (it === t) it.copy(text = Words.moved(it.text, to), day = to) else it }
                    items = items.filterNot { it.note == note && it.text == t.short && it.day == t.day } + listOfNotNull(to?.let { Item(it, null, t.short, items.find { i -> i.note == note && i.text == t.short }?.kind ?: Kind.NOTIZ, false, "aufgabe", note, true) })
                }
                "aufgabe" -> Words.find(text, LocalDateTime.now(), false).let { f -> tasks = tasks + Task(tasks.find { it.note == note }?.area ?: "Tagesnotizen", note!!, text, f.date, f.text) }
                "umbenennen" -> {
                    val t = tasks.find { it.note == note && it.text == op.getString("aufgabe") } ?: continue
                    val f = Words.find(op.getString("neu"), LocalDateTime.now(), false)
                    tasks = tasks.map { if (it === t) it.copy(text = op.getString("neu"), day = f.date, short = f.text) else it }
                    items = items.map { if (it.note == note && it.text == t.short && it.day == t.day) it.copy(text = f.text, day = f.date ?: it.day) else it }
                }
                "neu", "anhaengen" -> {}
                "streichen", "bessern" -> {
                    val e = log.find { it.op == null && it.day.toString() == op.getString("tag") && it.time == op.getString("zeit") && it.text == text && it.kind == Kind.of(op.text("art")) } ?: continue
                    val n = op.optJSONObject("neu")
                    log = log.mapNotNull { if (it !== e) it else n?.let { x -> Entry(e.day, x.getString("zeit"), Kind.of(x.text("art")), x.getString("text"), id) } }
                    // ein gestrichener Haken ist wieder offen
                    if (n == null) items = items.map { if (it.day == e.day && it.note == null && e.text == it.text + (it.time?.let { z -> " ($z)" } ?: "")) it.copy(done = false) else it }
                }
                else -> {
                    val t = Instant.parse(op.getString("erstellt")).atZone(ZoneId.systemDefault())
                    val k = op.text("art")?.let(Kind::of)
                    if (k == Kind.AUFGABE) Words.find(text, LocalDateTime.now(), false).let { f -> tasks = tasks + Task("Tagesnotizen", "neu/$id", text, f.date, f.text) }
                    else log = log + Entry(t.toLocalDate(), "%02d:%02d".format(Locale.ROOT, t.hour, t.minute), k, text, id)
                }
            }
        }
        val mine = all.associate { it.getString("id") to it.getJSONObject("op").let { o -> o.text("titel") ?: o.text("text")?.ifEmpty { null } ?: o.text("aufgabe") ?: "" } }
        val d = LocalDate.now()
        return Model(
            linked = l != null,
            host = l?.base?.removePrefix("https://") ?: "",
            items = items,
            tasks = tasks,
            routines = list("routinen").map { r -> Routine(r.getString("text"), r.text("zeit")?.let(LocalTime::parse), Kind.of(r.text("art")), r.getJSONArray("tage").let { a -> (0..6).map(a::getBoolean) }) },
            limits = list("fristen").map { LocalDate.parse(it.getString("tag")) to it.getString("text") },
            log = log.sortedWith(compareBy({ it.day }, { it.time })),
            weight = (s.optJSONArray("gewicht") ?: JSONArray()).let { a -> (0 until a.length()).map { a.getJSONArray(it) } }.map { LocalDate.parse(it.getString(0)) to it.getDouble(1) },
            goal = s.optDouble("ziel").takeIf { !it.isNaN() },
            rhythm = if (s.text("heute") == d.toString()) s.optJSONArray("rhythmus")?.strings() ?: emptyList() else emptyList(),
            stand = s.text("stand")?.let { OffsetDateTime.parse(it).toInstant() },
            calendar = s.text("kalender"),
            waiting = all.size,
            stuck = list("haengt").mapNotNull { h -> mine[h.getString("id")]?.let { Stuck(h.getString("id"), it, h.getString("grund")) } },
            error = p.getString("error", null),
            set = settings(c),
            clock = p.getString("clock", null)?.let { clockOf(JSONObject(it)) },
            update = p.getInt("neu", 0).takeIf { it > BuildConfig.VERSION_CODE },
        )
    }
}

/** Legt den Zugang verschlüsselt ab; den Schlüssel dazu gibt Androids Schlüsselspeicher nie heraus. */
object Safe {
    private const val NAME = "basalt"
    private fun key(): javax.crypto.SecretKey? = try {
        val ks = java.security.KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(NAME, null) as? javax.crypto.SecretKey) ?: javax.crypto.KeyGenerator.getInstance("AES", "AndroidKeyStore").run {
            init(android.security.keystore.KeyGenParameterSpec.Builder(NAME, 3).setBlockModes("GCM").setEncryptionPaddings("NoPadding").setKeySize(256).build())
            generateKey()
        }
    } catch (_: java.security.GeneralSecurityException) {
        null
    }

    fun close(t: String): String {
        // ohne Schlüsselspeicher (nur im Test) bleibt der private Speicher der App der Schutz
        val k = key() ?: return t
        val c = javax.crypto.Cipher.getInstance("AES/GCM/NoPadding").apply { init(javax.crypto.Cipher.ENCRYPT_MODE, k) }
        return "s:" + Link.enc(c.iv + c.doFinal(t.toByteArray()))
    }

    /** Ältere Fassungen haben den Link offen abgelegt, der bleibt lesbar */
    fun open(t: String): String? {
        if (!t.startsWith("s:")) return t
        return try {
            val b = java.util.Base64.getUrlDecoder().decode(t.drop(2))
            val c = javax.crypto.Cipher.getInstance("AES/GCM/NoPadding").apply { init(javax.crypto.Cipher.DECRYPT_MODE, key(), javax.crypto.spec.GCMParameterSpec(128, b, 0, 12)) }
            String(c.doFinal(b, 12, b.size - 12))
        } catch (_: Exception) {
            null
        }
    }
}
