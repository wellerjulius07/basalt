package de.basalt.handy

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import org.json.JSONObject
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.temporal.TemporalAdjusters

/** Angefangener Text überlebt das Schließen des Blatts und der App */
object Draft {
    var keep: (String) -> Unit = {}
    var text = ""
        set(t) { if (t != field) { field = t; keep(t) } }
    fun from(c: android.content.Context) {
        val p = Store.prefs(c)
        keep = {}
        text = p.getString("entwurf", "") ?: ""
        keep = { p.edit().putString("entwurf", it).apply() }
    }
}

@Composable
fun PanelContent(p: Panel, m: Model, now: LocalDateTime, a: Actions, send: (JSONObject, String) -> Unit, open: (Panel) -> Unit, close: () -> Unit) = Column {
    val d = now.toLocalDate()
    when (p) {
        is Panel.Log -> LogForm(m, now, p.kind, p.text, { open(Panel.Start(it)) }) { ops, t -> ops.forEach { send(it, t) }; close() }
        is Panel.Start -> {
            var kind by remember { mutableStateOf(p.kind) }
            var text by remember { mutableStateOf("") }
            Head2("Stoppuhr")
            Chips { for (k in CLOCKS) Chip(k.label, kind == k, k.icon, k.tint()) { kind = k } }
            Input(text, { text = it }, "Woran? (freiwillig)", Modifier.fillMaxWidth().padding(vertical = 14.dp))
            Small("Beim Stoppen steht die Dauer im Log.")
            Big("Starten", Modifier.fillMaxWidth().padding(top = 14.dp)) { a.clock(Clock(Instant.now(), kind, text.trim())); close() }
        }
        is Panel.OfTask -> {
            Head2(p.task.short, p.task.title.takeIf { !it.startsWith("neu") })
            if (p.task.note.startsWith("neu")) Small("Ist noch unterwegs zum PC.") else {
                Choice(Ico.CHECK, "Erledigt") { send(Ops.tick(p.task, true), "Erledigt: ${p.task.short}"); close() }
                Choice(Ico.PENCIL, "Umbenennen") { open(Panel.Rename(p.task)) }
                Days(d, p.task.day) { to -> send(Ops.move(p.task, to), if (to == null) "Ohne Datum: ${p.task.short}" else "${Words.day(to, d)}: ${p.task.short}"); close() }
            }
        }
        is Panel.OfItem -> {
            val i = p.item
            Head2(i.text, listOfNotNull(Words.day(i.day, d), i.time?.toString(), i.kind.label).joinToString(" · "))
            if (m.canTick(i, d)) {
                if (i.open) {
                    Choice(Ico.CHECK, "Erledigt") { send(Ops.tick(i, true), "Erledigt: ${i.text}"); close() }
                    if (i.note == null) Choice(Ico.SKIP, "Heute auslassen") { send(Ops.tick(i, true, true), "Ausgelassen: ${i.text}"); close() }
                } else Choice(Ico.X, "Doch wieder offen") { send(Ops.tick(i, false, i.skip), "Wieder offen: ${i.text}"); close() }
            }
            if (i.kind in CLOCKS && m.clock == null) Choice(Ico.TIMER, "Uhr starten") { a.clock(Clock(Instant.now(), i.kind, i.text)); close() }
            Choice(Ico.PENCIL, "Etwas dazu loggen") { open(Panel.Log(i.kind, i.text + " ")) }
            Small(when (i.from) { "routine" -> "Kommt aus der Notiz „Routinen“ am PC."; "kalender" -> "Kommt aus dem Kalender."; "frist" -> "Frist aus deinen Notizen."; else -> "" }, Modifier.padding(top = 10.dp))
        }
        is Panel.OfEntry -> {
            val e = p.entry
            Head2(e.text, "${Words.day(e.day, d)} · ${e.time}" + (e.kind?.let { " · ${it.label}" } ?: ""))
            val same = Words.same(m.log, e)
            if (same.isNotEmpty()) Column(Modifier.padding(bottom = 10.dp)) { Small("Davor"); same.forEach { Row(Modifier.padding(top = 3.dp)) { Small(it.text, Modifier.weight(1f), Weiss); Small(Words.day(it.day, d)) } } }
            if (e.op != null) Small("Ist noch unterwegs zum PC.")
            else {
                Choice(Ico.PENCIL, "Ändern") { open(Panel.Edit(e)) }
                if (e.kind != null && e.kind != Kind.GEWICHT) Choice(Ico.AGAIN, "Noch einmal loggen") { send(Ops.log(Words.bare(e.text), e.kind), "Geloggt: ${Words.bare(e.text)}"); close() }
                Choice(Ico.TRASH, "Löschen", Rot) { send(Ops.delete(e), "Gelöscht: ${e.text}"); close() }
            }
        }
        is Panel.Dates -> {
            val n = if (p.tasks.size == 1) "1 Aufgabe" else "${p.tasks.size} Aufgaben"
            Head2("$n verschieben")
            Days(d, null) { to -> p.tasks.filter { it.day != to }.forEach { send(Ops.move(it, to), "$n: ${to?.let { x -> Words.day(x, d) }}") }; close() }
        }
        is Panel.Rename -> {
            var text by remember { mutableStateOf(p.task.text) }
            Head2("Aufgabe umbenennen", p.task.title)
            Input(text, { text = it }, "Aufgabe", Modifier.fillMaxWidth(), 4)
            Big("Speichern", Modifier.fillMaxWidth().padding(top = 14.dp)) { if (text.isNotBlank()) { if (text.trim() != p.task.text) send(Ops.rename(p.task, text), "Umbenannt"); close() } }
        }
        is Panel.NewNote -> {
            var title by rememberSaveable { mutableStateOf("") }
            var text by rememberSaveable { mutableStateOf("") }
            var hint by remember { mutableStateOf<String?>(null) }
            Head2(if (p.to == null) "Neue Notiz" else "Ergänzen", if (p.to == null) "Landet in deiner Inbox" else "Kommt ans Ende von „${p.to.title}“")
            if (p.to == null) Input(title, { title = it; hint = null }, "Titel", Modifier.fillMaxWidth().padding(bottom = 10.dp))
            Input(text, { text = it; hint = null }, "Text", Modifier.fillMaxWidth(), 10)
            hint?.let { Small(it, Modifier.padding(top = 8.dp), Rot) }
            Big("Speichern", Modifier.fillMaxWidth().padding(top = 14.dp)) {
                hint = when {
                    p.to == null && title.isBlank() -> "Die Notiz braucht einen Titel."
                    p.to == null && title.any { it in "\\/:*?\"<>|#^[]" } -> "Im Titel gehen diese Zeichen nicht: \\ / : * ? \" < > | # ^ [ ]"
                    p.to != null && text.isBlank() -> "Da steht noch nichts."
                    text.length > 12_000 -> "Das ist zu lang für das Handy."
                    else -> null
                }
                if (hint == null) { if (p.to == null) send(Ops.note(title, text), "Angelegt: ${title.trim()}") else send(Ops.append(p.to.path, text), "Ergänzt: ${p.to.title}"); close() }
            }
        }
        is Panel.OfLift -> {
            val l = p.all
            Head2(p.name, "In den letzten acht Wochen")
            if (l.size > 1) Curve(l.map { it.day to it.kg }, "${p.name} von ${Words.weight(l.first().kg)} auf ${Words.weight(l.last().kg)}")
            l.takeLast(10).reversed().forEach { Row(Modifier.padding(vertical = 5.dp)) { Text("${Words.weight(it.kg)} ${it.rest}".trim(), Modifier.weight(1f)); Small(Words.day(it.day, d)) } }
            Big("Loggen", Modifier.fillMaxWidth().padding(top = 14.dp)) { open(Panel.Log(Kind.TRAINING, "${p.name} ${Words.weight(l.last().kg)} ${l.last().rest}".trim())) }
        }
        is Panel.OfRoutine -> {
            val r = p.routine
            val l = Words.missed(r, m.log, d)
            Head2(r.text, if (l.isEmpty()) "In den letzten sieben Tagen fehlt nichts." else "Vergessen abzuhaken? Hier lässt es sich nachtragen.")
            l.forEach { x -> Choice(Ico.CHECK, Words.day(x, d)) { send(Ops.late(r, x), "Nachgetragen: ${r.text}, ${Words.day(x, d)}"); close() } }
        }
        is Panel.Edit -> {
            val e = p.entry
            var text by remember { mutableStateOf(e.text) }
            var kind by remember { mutableStateOf(e.kind ?: Kind.NOTIZ) }
            var time by remember { mutableStateOf(e.time) }
            var hint by remember { mutableStateOf<String?>(null) }
            Head2("Log ändern", Words.day(e.day, d))
            Input(text, { text = it; hint = null }, "Text", Modifier.fillMaxWidth(), 5)
            Input(time, { time = it; hint = null }, "Uhrzeit", Modifier.fillMaxWidth().padding(vertical = 10.dp))
            Chips { for (k in Kind.entries - Kind.AUFGABE) Chip(k.label, kind == k, k.icon, k.tint()) { kind = k } }
            hint?.let { Small(it, Modifier.padding(top = 10.dp), Rot) }
            Big("Speichern", Modifier.fillMaxWidth().padding(top = 16.dp)) {
                val t = runCatching { LocalTime.parse(time.trim().padStart(5, '0')) }.getOrNull()
                hint = Store.lacks(text, kind) ?: if (t == null) "Die Uhrzeit braucht die Form 18:40." else null
                if (hint == null) { send(Ops.edit(e, text, kind, "%02d:%02d".format(t!!.hour, t.minute)), "Geändert"); close() }
            }
        }
        is Panel.FixStuck -> {
            val s = p.stuck
            val op = p.op
            val kind = op?.optString("op") ?: ""
            val editable = op != null && kind in listOf("nachtragen", "neu", "anhaengen", "aufgabe", "umbenennen", "bessern")
            var title by remember(s.id) { mutableStateOf(op?.optString("titel") ?: "") }
            var text by remember(s.id) {
                mutableStateOf(
                    when (kind) {
                        "bessern" -> op?.optJSONObject("neu")?.optString("text") ?: s.text
                        "umbenennen" -> op?.optString("neu") ?: s.text
                        else -> op?.optString("text")?.ifEmpty { s.text } ?: s.text
                    }
                )
            }
            var hint by remember(s.id) { mutableStateOf<String?>(null) }
            Head2("Eintrag kam nicht an", s.reason)
            if (editable) {
                if (kind == "neu") Input(title, { title = it; hint = null }, "Titel", Modifier.fillMaxWidth().padding(bottom = 10.dp))
                Input(text, { text = it; hint = null }, "Text", Modifier.fillMaxWidth(), 6)
                hint?.let { Small(it, Modifier.padding(top = 8.dp), Rot) }
                Big("Erneut senden", Modifier.fillMaxWidth().padding(top = 14.dp)) {
                    hint = when {
                        kind == "neu" && title.isBlank() -> "Die Notiz braucht einen Titel."
                        kind == "nachtragen" -> Store.lacks(text, op?.text("art")?.let(Kind::of))
                        text.isBlank() -> "Da steht noch nichts."
                        else -> null
                    }
                    if (hint == null) {
                        a.retry(s.id, Ops.withEditedText(op!!, text, if (kind == "neu") title else null))
                        close()
                    }
                }
            }
            Box(Modifier.padding(top = 8.dp)) { Choice(Ico.TRASH, "Verwerfen", Rot) { a.drop(s.id); close() } }
        }
    }
}

/** Kleine Linie ohne Achsen: zeigt nur, wohin es geht */
@Composable
private fun Curve(v: List<Pair<LocalDate, Double>>, say: String) {
    val col = Kind.TRAINING.tint()
    val (lo, hi) = v.minOf { it.second } to v.maxOf { it.second }
    val days = java.time.temporal.ChronoUnit.DAYS.between(v.first().first, v.last().first).coerceAtLeast(1).toFloat()
    androidx.compose.foundation.Canvas(Modifier.fillMaxWidth().height(72.dp).padding(vertical = 10.dp).semantics { contentDescription = say }) {
        val r = 4.dp.toPx()
        val at = v.map { (d, k) -> androidx.compose.ui.geometry.Offset(r + (size.width - 2 * r) * java.time.temporal.ChronoUnit.DAYS.between(v.first().first, d) / days, if (hi == lo) size.height / 2 else r + ((size.height - 2 * r) * (1 - (k - lo) / (hi - lo))).toFloat()) }
        at.zipWithNext { a, b -> drawLine(col, a, b, 2.5.dp.toPx(), androidx.compose.ui.graphics.StrokeCap.Round) }
        at.forEach { drawCircle(col, r, it) }
    }
}

@Composable
private fun Head2(t: String, sub: String? = null) = Column(Modifier.padding(bottom = 12.dp)) { Text(t, fontWeight = FontWeight.SemiBold); if (!sub.isNullOrEmpty()) Small(sub) }

/** Auf welchen Tag? Schließen ändert nichts, „Ohne Datum“ ist ein eigener Knopf. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Days(d: LocalDate, on: LocalDate?, pick: (LocalDate?) -> Unit) {
    var all by remember { mutableStateOf(false) }
    val sat = d.with(TemporalAdjusters.next(DayOfWeek.SATURDAY))
    val mon = d.with(TemporalAdjusters.next(DayOfWeek.MONDAY))
    listOf("Heute" to d, "Morgen" to d.plusDays(1), "Wochenende" to sat, "Nächste Woche" to mon).distinctBy { it.second }.filter { it.second != on }.forEach { (n, x) ->
        Box { Choice(if (x == d) Ico.SUN else Ico.RIGHT, n) { pick(x) }; Small(Words.short(x), Modifier.align(Alignment.CenterEnd).padding(end = 8.dp)) }
    }
    Choice(Ico.DATE, "Anderer Tag") { all = true }
    if (on != null) Choice(Ico.X, "Ohne Datum") { pick(null) }
    if (all) {
        val s = rememberDatePickerState((on ?: d).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli())
        DatePickerDialog({ all = false }, { Soft("Übernehmen") { all = false; s.selectedDateMillis?.let { pick(Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate()) } } }, dismissButton = { Soft("Abbrechen") { all = false } }) { DatePicker(s) }
    }
}

/** Das eine Eingabefeld: Plus-Knopf, Widget, Kachel, Teilen und Kurzbefehle landen alle hier. */
@Composable
fun LogForm(m: Model, now: LocalDateTime, first: Kind?, given: String, clock: ((Kind) -> Unit)?, plain: Boolean = false, send: (List<JSONObject>, String) -> Unit) {
    val d = now.toLocalDate()
    var kind by rememberSaveable { mutableStateOf(first) }
    var text by rememberSaveable { mutableStateOf(given.ifEmpty { if (first == null) Draft.text else "" }) }
    var hint by remember { mutableStateOf<String?>(null) }
    var day by rememberSaveable { mutableStateOf<String?>(null) }
    // erkannte Zeitangabe, die der Mensch wieder abgelehnt hat
    var plainTime by rememberSaveable { mutableStateOf("") }
    var split by rememberSaveable { mutableStateOf(false) }
    var into by rememberSaveable { mutableStateOf<String?>(null) }
    val task = kind == Kind.AUFGABE
    val lines = text.lines().map { it.trim().removePrefix("- ").trim() }.filter { it.isNotEmpty() }
    val found = if (text == plainTime || lines.size > 1) Words.Found(null, null, text.trim()) else Words.find(text, now, !task)
    val want = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { want.requestFocus() } }
    val last = m.weight.lastOrNull()?.second
    val say = { t: String -> text = t; hint = null; if (first == null) Draft.text = t }
    val go = {
        val many = split && lines.size > 1
        hint = (if (many) lines else listOf(found.text)).firstNotNullOfOrNull { Store.lacks(it, kind) }
        if (hint == null) {
            val at = if (found.date == null && found.time == null) null else (found.date ?: d).atTime(found.time ?: if (found.date == null || found.date == d) now.toLocalTime() else LocalTime.NOON)
            if (at != null && !task && at > now.plusMinutes(1)) hint = "Ein Log kann nicht in der Zukunft liegen."
            else {
                val due = found.date ?: day?.let(LocalDate::parse)
                val t = if (many) lines else listOf(found.text.lines().joinToString(" ") { it.trim() })
                Draft.text = ""
                send(t.map { if (task) into?.let { n -> Ops.taskIn(n, it, due) } ?: Ops.task(it, due) else Ops.log(it, kind, at) }, when { many -> "${t.size} Einträge geloggt"; task -> "Aufgabe angelegt" + (due?.let { ": ${Words.day(it, d)}" } ?: ""); else -> "Geloggt: ${t[0]}" })
            }
        }
    }
    Input(text, say, if (task) "Was ist zu tun?" else if (kind == Kind.GEWICHT) "Gewicht, zum Beispiel 72,8" else "Was hast du gemacht?", Modifier.fillMaxWidth().focusRequester(want), 6, kind == Kind.GEWICHT, go)
    hint?.let { Small(it, Modifier.padding(top = 8.dp), Rot) }

    Column(Modifier.padding(top = 12.dp), Arrangement.spacedBy(12.dp)) {
        // erkannte Zeit: antippen macht wieder normalen Text daraus
        if (found.date != null || found.time != null) Chips { Chip(listOfNotNull(found.date?.let { Words.day(it, d) }, found.time?.toString()).joinToString(" ") + "  ×", true, Ico.DATE) { plainTime = text } }
        if (lines.size > 1) Chips { Chip("Ein Eintrag", !split) { split = false }; Chip("${lines.size} Einträge", split) { split = true } }
        if (kind == Kind.GEWICHT && last != null) {
            val v = Regex("\\d{2,3}(?:[.,]\\d)?").find(text)?.value?.replace(',', '.')?.toDoubleOrNull() ?: last
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Round(Ico.MINUS, "0,1 weniger", color = Weiss, ground = Feld) { say(Words.kilo(v - 0.1).removeSuffix(" kg")) }
                Round(Ico.PLUS, "0,1 mehr", color = Weiss, ground = Feld) { say(Words.kilo(v + 0.1).removeSuffix(" kg")) }
                Small("zuletzt ${Words.kilo(last)}", Modifier.padding(start = 8.dp))
            }
        }
        if (task && found.date == null) Strip {
            val sat = d.with(TemporalAdjusters.nextOrSame(DayOfWeek.SATURDAY))
            for ((n, x) in listOf("Ohne Datum" to null, "Heute" to d, "Morgen" to d.plusDays(1), "Wochenende" to sat, "Montag" to d.with(TemporalAdjusters.next(DayOfWeek.MONDAY)))) Chip(n, day == x?.toString()) { day = x?.toString() }
        }
        // Notizen, in denen schon die meisten offenen Aufgaben stehen; getippte Wörter schieben passende nach vorn
        val homes = remember(m.tasks) { m.tasks.filter { !it.note.startsWith("neu") }.groupingBy { it.note }.eachCount().entries.sortedByDescending { it.value }.map { it.key } }
        if (!plain && task && homes.isNotEmpty()) {
            val words = found.text.lowercase().split(Regex("\\W+")).filter { it.length >= 4 }
            val name = { n: String -> n.substringAfterLast('/').removeSuffix(".md") }
            Strip { Chip("Tagesnotiz", into == null) { into = null }; for (n in (listOfNotNull(into) + homes.sortedByDescending { h -> words.count { it in name(h).lowercase() } }).distinct().take(4)) Chip(name(n), into == n) { into = n } }
        }
        if (!plain && !task && kind != Kind.GEWICHT) {
            val old = remember(text, m.log) { Words.lastTime(m.log, text) }
            if (old != null && old.text != text.trim()) Chips { Chip("${Words.day(old.day, d)}: ${old.text}", sign = Ico.AGAIN) { say(old.text); kind = old.kind } }
            val usual = remember(m.log, now.hour) { Words.usual(m.log, now) }
            if (text.isEmpty() && usual.isNotEmpty()) Strip { for ((k, t) in usual) Chip(t, sign = k.icon, tone = k.tint()) { Draft.text = ""; send(listOf(Ops.log(t, k)), "Geloggt: $t") } }
        }
        // wer „Neue Aufgabe“ gewählt hat, braucht die anderen Arten nicht
        if (first != Kind.AUFGABE) Strip { for (k in Kind.entries) Chip(k.label, kind == k, k.icon, k.tint()) { kind = if (kind == k) null else k; hint = null } }
        Row(Modifier.padding(top = 4.dp), Arrangement.spacedBy(10.dp)) {
            Big(if (task) "Anlegen" else "Loggen", Modifier.weight(1f), on = go)
            if (clock != null && m.clock == null && (kind == null || kind in CLOCKS)) Big("Stoppuhr", strong = false) { clock(kind ?: Kind.TRAINING) }
        }
    }
}

// ---------------------------------------------------------------- Einstellungen

/** Ein Punkt im Erinnerungs-Check */
class Check(val name: String, val ok: Boolean, val help: String, val fix: (() -> Unit)? = null)

@Composable
private fun Toggle(t: String, sub: String?, on: Boolean, set: (Boolean) -> Unit) = Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).toggleable(on, role = Role.Switch, onValueChange = set).padding(horizontal = 20.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
    Column(Modifier.weight(1f).padding(end = 16.dp)) { Text(t); if (sub != null) Small(sub) }
    Switch(on, null, colors = SwitchDefaults.colors(checkedThumbColor = Dunkel, checkedTrackColor = Glut, uncheckedThumbColor = Leise, uncheckedTrackColor = Feld, uncheckedBorderColor = Color.Transparent))
}

@Composable
fun SettingsPage(m: Model, a: Actions, now: LocalDateTime, close: () -> Unit) {
    BackHandler(onBack = close)
    val s = m.set
    val d = now.toLocalDate()
    Column(Modifier.fillMaxSize().background(Raum).statusBarsPadding().verticalScroll(rememberScrollState()).navigationBarsPadding().padding(bottom = 32.dp)) {
        Row(Modifier.fillMaxWidth().padding(start = 6.dp, top = 6.dp), verticalAlignment = Alignment.CenterVertically) { Round(Ico.BACK, "Zurück", color = Weiss, on = close); Title("Einstellungen", Modifier.padding(start = 4.dp)) }

        Head("Erinnern")
        Toggle("An Routinen erinnern", "Nur an offene, mit Uhrzeit. An Termine erinnert dein Kalender.", s.remind) { a.set(s.copy(remind = it)) }
        if (s.remind) Box(Modifier.padding(20.dp, 4.dp)) { Chips { for ((n, v) in listOf("Zur Uhrzeit" to 0, "10 min vorher" to 10, "30 min vorher" to 30, "1 h vorher" to 60)) Chip(n, s.lead == v) { a.set(s.copy(lead = v)) } } }
        Toggle("Morgens ein Blick auf den Tag", "Plan und nahe Fristen in einer Meldung", s.morning) { a.set(s.copy(morning = it)) }
        if (s.morning) Box(Modifier.padding(20.dp, 4.dp)) { Chips { for (h in 5..9) Chip("$h Uhr", s.morningAt == h) { a.set(s.copy(morningAt = h)) } } }
        if (s.morning) Column(Modifier.padding(20.dp, 8.dp)) { Small("Am Wochenende", Modifier.padding(bottom = 8.dp)); Chips { for ((n, h) in listOf("Genauso" to 0, "8 Uhr" to 8, "9 Uhr" to 9, "10 Uhr" to 10, "11 Uhr" to 11)) Chip(n, s.weekendAt == h) { a.set(s.copy(weekendAt = h)) } } }
        Toggle("Abends, was noch offen ist", "Um 21:30, nur wenn etwas offen ist", s.evening) { a.set(s.copy(evening = it)) }
        if (s.remind || s.morning || s.evening) {
            val until = s.pause?.takeIf { it >= d }
            Column(Modifier.padding(20.dp, 10.dp)) {
                Small(if (until == null) "Pause für Urlaub, Krankheit oder Prüfungen" else "Pause bis ${Words.day(until, d)}. Solange meldet sich nichts.", Modifier.padding(bottom = 8.dp))
                Chips { for ((n, x) in listOf("Keine" to null, "3 Tage" to 2L, "1 Woche" to 6L, "2 Wochen" to 13L)) Chip(n, until == x?.let { d.plusDays(it) }) { a.set(s.copy(pause = x?.let { d.plusDays(it) })) } }
            }
            var check by rememberSaveable { mutableStateOf(false) }
            val list = remember(check, now.minute) { a.health() }
            if (list.any { !it.ok } || check) {
                Head("Damit Erinnerungen ankommen")
                for (c in list) Line(c.name, sub = c.help, right = if (c.ok) "in Ordnung" else "", dot = if (c.ok) Kind.GEWICHT.tint() else Rot, tail = { if (!c.ok && c.fix != null) Soft("Beheben", c.fix) })
            }
            Row(Modifier.padding(horizontal = 8.dp)) { Soft("Probe in einer Minute") { a.test() }; if (!check) Soft("Alles prüfen") { check = true } }
        }

        Head("Aussehen")
        Column(Modifier.padding(horizontal = 20.dp)) { Chips { for ((n, v) in listOf("Dunkel" to 0, "Hell" to 1, "Wie das Handy" to 2)) Chip(n, s.theme == v) { a.set(s.copy(theme = v)) } } }
        Toggle("Gewicht zeigen", "Kurve und Trend auf der Seite „Woche“", s.weight) { a.set(s.copy(weight = it)) }
        Choice20(Ico.SUN, "Widget auf den Startbildschirm") { a.pin() }

        Head("Schutz")
        Toggle("App sperren", "Mit Fingerabdruck oder PIN. Loggen geht weiter ohne.", s.lock) { a.set(s.copy(lock = it)) }
        Toggle("In der App-Übersicht verbergen", null, s.hide) { a.set(s.copy(hide = it)) }

        Head("Abgleich")
        val z = ZoneId.systemDefault()
        Fact("PC zuletzt da", m.stand?.atZone(z)?.let { "${Words.day(it.toLocalDate(), d)} ${"%02d:%02d".format(it.hour, it.minute)}" } ?: "noch nie")
        Fact("Kalender geholt", m.calendar?.let { runCatching { LocalDateTime.parse(it) }.getOrNull() }?.let { "${Words.day(it.toLocalDate(), d)} ${it.toLocalTime()}" } ?: "noch nie")
        Fact("Unterwegs zum PC", if (m.waiting == 0) "nichts" else "${m.waiting}")
        Fact("Zwischenstation", if (m.error == null) "erreichbar" else "nicht erreichbar")
        Fact("Fassung", BuildConfig.VERSION_NAME)
        if (m.update != null) Choice20(Ico.DOWN, "Neue Fassung installieren", on = a.update)
        var sure by remember { mutableStateOf(false) }
        Choice20(Ico.X, if (sure) "Wirklich trennen? Noch einmal tippen" else "Vom PC trennen", Rot) { if (sure) a.disconnect() else sure = true }
        Spacer(Modifier.height(8.dp))
        Small("Über die Zwischenstation ${m.host} geht alles verschlüsselt. Aufgaben aus vertraulichen Notizen bleiben am PC.", Modifier.padding(horizontal = 20.dp))
    }
}

@Composable
private fun Fact(t: String, v: String) = Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 7.dp), Arrangement.spacedBy(12.dp)) { Text(t, Modifier.weight(1f)); Small(v) }
@Composable
private fun Choice20(sign: String, t: String, color: Color = Weiss, on: () -> Unit) = Box(Modifier.padding(horizontal = 16.dp)) { Choice(sign, t, color, on) }
