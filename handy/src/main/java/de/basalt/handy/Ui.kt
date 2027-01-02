package de.basalt.handy

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.time.Duration
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

/** Was die Oberfläche auslösen darf. Ohne Angaben tut sie nichts, das genügt für Bilder. */
class Actions(
    /** Trägt etwas ein; die Antwort braucht man zum Zurücknehmen */
    val send: (JSONObject) -> String = { "" },
    val undo: (String) -> Boolean = { true },
    val drop: (String) -> Unit = {},
    val retry: (String, JSONObject) -> Unit = { _, _ -> },
    val opOf: (String) -> JSONObject? = { null },
    val connect: (String) -> Boolean = { false },
    val disconnect: () -> Unit = {},
    val set: (Settings) -> Unit = {},
    val clock: (Clock) -> Unit = {},
    val stop: () -> Boolean = { true },
    val cancel: () -> Unit = {},
    val refresh: suspend () -> Unit = {},
    val pin: () -> Unit = {},
    val update: () -> Unit = {},
    val health: () -> List<Check> = { emptyList() },
    val test: () -> Unit = {},
)

/** Was gerade als Blatt von unten offen ist */
sealed interface Panel {
    data class Log(val kind: Kind? = null, val text: String = "") : Panel
    data class Start(val kind: Kind = Kind.TRAINING) : Panel
    data class OfTask(val task: Task) : Panel
    data class OfItem(val item: Item) : Panel
    data class OfEntry(val entry: Entry) : Panel
    data class Edit(val entry: Entry) : Panel
    data class OfRoutine(val routine: Routine) : Panel
    data class OfLift(val name: String, val all: List<Words.Lift>) : Panel
    data class Dates(val tasks: List<Task>) : Panel
    data class Rename(val task: Task) : Panel
    data class NewNote(val to: Note? = null) : Panel
    data class FixStuck(val stuck: Stuck, val op: JSONObject? = null) : Panel
}

private val DE = Locale.GERMAN
fun LocalDate.show(f: String): String = format(DateTimeFormatter.ofPattern(f, DE))

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Screen(m: Model, a: Actions, now: LocalDateTime = LocalDateTime.now(), start: Int = 0, first: Panel? = null, settings: Boolean = false, notes: List<Note> = emptyList(), reading: String? = null) {
    Box(Modifier.fillMaxSize().background(Raum)) {
        if (!m.linked) return@Box Connect(a)
        var tab by rememberSaveable { mutableIntStateOf(start) }
        var set by rememberSaveable { mutableStateOf(settings) }
        var panel by remember { mutableStateOf(first) }
        var shown by remember { mutableStateOf(first) }
        if (panel != null) shown = panel
        // Meldung mit „Zurück“: so lange liegt der Eintrag noch hier
        var snack by remember { mutableStateOf<Triple<String, List<String>, Long>?>(null) }
        LaunchedEffect(snack) { if (snack != null) { delay(Store.HOLD - 300); snack = null } }
        val say = { t: String, ids: List<String> -> snack = Triple(t, ids, System.nanoTime()) }
        val send = { op: JSONObject, t: String -> say(t, listOf(a.send(op))) }
        val scope = rememberCoroutineScope()
        var busy by remember { mutableStateOf(false) }

        if (set) { SettingsPage(m, a, now) { set = false }; return@Box }
        // gelesene Notizen liegen übereinander, „Zurück“ geht den Weg der Links wieder hinauf
        var read by rememberSaveable { mutableStateOf(listOfNotNull(reading)) }
        // am PC wieder abgeschaltet: die Seite gibt es dann nicht mehr
        if (tab == 4 && notes.isEmpty()) tab = 0
        BackHandler(tab != 0) { tab = 0 }
        Column(Modifier.fillMaxSize().statusBarsPadding()) {
            PullToRefreshBox(busy, { scope.launch { busy = true; a.refresh(); busy = false } }, Modifier.weight(1f)) {
                val open = { p: Panel -> panel = p }
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 12.dp, bottom = 96.dp)) {
                    when (tab) {
                        0 -> today(m, now, send, say, a, open, { tab = it }) { set = true }
                        1 -> item("aufgaben") { Tasks(m, now.toLocalDate(), send, say, a, open) }
                        2 -> item("log") { Logs(m, now.toLocalDate(), open) }
                        3 -> item("woche") { Week(m, now.toLocalDate(), open) }
                        else -> item("notizen") { NoteList(notes, now.toLocalDate()) { read = listOf(it.path) } }
                    }
                }
            }
            Bar(tab, m, now.toLocalDate(), notes.isNotEmpty()) { tab = it }
        }
        // ein Knopf für alles, was hineingeht
        Box(Modifier.align(Alignment.BottomEnd).navigationBarsPadding().padding(end = 16.dp, bottom = 80.dp).size(56.dp).clip(RoundedCornerShape(18.dp)).background(Glut).clickable(role = Role.Button) { panel = when (tab) { 1 -> Panel.Log(Kind.AUFGABE); 4 -> Panel.NewNote(); else -> Panel.Log() } }.semantics { contentDescription = when (tab) { 1 -> "Neue Aufgabe"; 4 -> "Neue Notiz"; else -> "Loggen" } }, Alignment.Center) { Sign(Ico.PLUS, Dunkel, 25.sp) }
        read.lastOrNull()?.let { p -> notes.find { it.path == p } }?.let { n -> Reader(n, notes, m.tasks, { t -> send(Ops.tick(t, true), "Erledigt: ${t.short}") }, { read = read + it.path }, { panel = Panel.NewNote(n) }) { read = read.dropLast(1) } }
        AnimatedVisibility(snack != null, Modifier.align(Alignment.BottomStart).navigationBarsPadding().padding(start = 16.dp, end = 88.dp, bottom = 80.dp), fadeIn(), fadeOut()) {
            val s = snack ?: return@AnimatedVisibility
            Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).clip(RoundedCornerShape(18.dp)).background(Feld).padding(start = 16.dp, end = 4.dp).semantics { liveRegion = LiveRegionMode.Polite }, verticalAlignment = Alignment.CenterVertically) {
                Text(s.first, Modifier.weight(1f).padding(vertical = 8.dp), fontSize = 15.sp, lineHeight = 20.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (s.second.isNotEmpty()) Soft("Zurück") { snack = if (s.second.map { a.undo(it) }.all { it }) null else Triple("Schon beim PC, ändere es dort oder im Log.", emptyList(), System.nanoTime()) }
            }
        }
        Box(Modifier.fillMaxSize().imePadding()) {
            Sheet(panel != null, { panel = null }) {
                Box(Modifier.navigationBarsPadding()) { shown?.let { PanelContent(it, m, now, a, send, { p -> panel = p }, { panel = null }) } }
            }
        }
    }
}

@Composable
private fun Bar(on: Int, m: Model, d: LocalDate, notes: Boolean, set: (Int) -> Unit) = Row(Modifier.fillMaxWidth().background(Raum).navigationBarsPadding().heightIn(min = 64.dp), Arrangement.SpaceEvenly, Alignment.CenterVertically) {
    val late = m.tasks.count { it.day != null && it.day < d }
    // vier Wörter müssen nebeneinander passen: in der Leiste wächst die Schrift nur bis zum 1,2-Fachen
    val scale = androidx.compose.ui.platform.LocalDensity.current.fontScale
    val fit = minOf(scale, 1.2f) / scale
    listOf(Ico.SUN to "Heute", Ico.LIST to "Aufgaben", Ico.BOOK to "Log", Ico.CHART to "Woche").let { if (notes) it + (Ico.NOTE to "Notizen") else it }.forEachIndexed { i, (s, t) ->
        Column(Modifier.weight(1f).heightIn(min = 60.dp).clip(RoundedCornerShape(16.dp)).selectable(i == on, role = Role.Tab) { set(i) }.semantics(true) { if (i == 1 && late > 0) contentDescription = "$late liegen geblieben" }, Arrangement.Center, Alignment.CenterHorizontally) {
            Box { Sign(s, if (i == on) Glut else Leise, 23.sp * fit); if (i == 1 && late > 0) Box(Modifier.align(Alignment.TopEnd).padding(start = 22.dp).size(7.dp).clip(CircleShape).background(Glut)) }
            Text(t, Modifier.padding(top = 4.dp), if (i == on) Glut else Leise, fontSize = 13.sp * fit, lineHeight = 16.sp * fit, maxLines = 1, softWrap = false, fontWeight = if (i == on) FontWeight.SemiBold else FontWeight.Normal)
        }
    }
}

/** Nur wenn etwas zu sagen ist; läuft alles, steht hier nichts */
fun trouble(m: Model, now: LocalDateTime): String? {
    val min = m.stand?.let { Duration.between(it, now.atZone(ZoneId.systemDefault()).toInstant()).toMinutes() }
    return when {
        m.error != null && (m.waiting > 0 || m.error != Sync.OFFLINE) -> m.error
        min == null -> "Der Plan kommt, sobald Basalt am PC abgleicht. Loggen geht schon jetzt."
        // der PC meldet sich spätestens alle 30 Minuten
        m.waiting > 0 && min >= 40 -> "${if (m.waiting == 1) "1 Eintrag wartet" else "${m.waiting} Einträge warten"}, bis der PC wieder an ist."
        min >= 36 * 60 -> "Stand von vor ${(min + 720) / 1440} Tagen. Der PC war seitdem nicht an."
        else -> null
    }
}

private fun LazyListScope.today(m: Model, now: LocalDateTime, send: (JSONObject, String) -> Unit, say: (String, List<String>) -> Unit, a: Actions, open: (Panel) -> Unit, tab: (Int) -> Unit, settings: () -> Unit) {
    val d = now.toLocalDate()
    val all = m.today(d)
    val next = if (m.clock == null) m.next(now) else null
    item("kopf") {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { Title(d.show("EEEE")); Small((listOf(d.show("d. MMMM")) + m.rhythm).joinToString(" · ")) }
            Round(Ico.GEAR, "Einstellungen", on = settings)
        }
    }
    trouble(m, now)?.let { t -> item("hinweis") { Small(t, Modifier.padding(start = 20.dp, end = 20.dp, top = 12.dp), Glut) } }
    if (m.update != null) item("neu") { Head("Neue Fassung ist da", "Installieren", a.update) }
    for (s in m.stuck) item("haengt ${s.id}") { Line("„${s.text}“ kam nicht an", sub = s.reason, tail = { Soft("Prüfen") { open(Panel.FixStuck(s, a.opOf(s.id))) } }) { open(Panel.FixStuck(s, a.opOf(s.id))) } }
    item("jetzt") { Now(m, next, now, all, send, a, open) }

    val rest = all.filter { it.open && it.day == d && it != next }
    items(rest, { it.key }) { Plan(it, m, now, send, open, Modifier.animateItem()) }
    val late = all.filter { m.late(it, d) }
    if (late.isNotEmpty()) {
        item("spaeter kopf") {
            val t = late.mapNotNull { i -> m.tasks.find { it.note == i.note && it.short == i.text && it.day == i.day } }
            Head("Liegen geblieben", if (t.isNotEmpty()) "Auf heute" else null) { say(if (t.size == 1) "Auf heute gelegt" else "${t.size} auf heute gelegt", t.map { a.send(Ops.move(it, d)) }) }
        }
        // neueste zuerst und höchstens drei: der Rest steht unter „Aufgaben“
        items(late.sortedByDescending { it.day }.take(3), { it.key }) { Plan(it, m, now, send, open, Modifier.animateItem()) }
        if (late.size > 3) item("spaeter mehr") { Box(Modifier.padding(start = 8.dp)) { Soft("${late.size - 3} weitere ansehen") { tab(1) } } }
    }
    val done = all.filter { !it.open }
    if (done.isNotEmpty()) item("erledigt") {
        var show by rememberSaveable { mutableStateOf(false) }
        Column {
            Row(Modifier.padding(top = 12.dp).fillMaxWidth().heightIn(min = 52.dp).clickable(onClickLabel = if (show) "Zuklappen" else "Aufklappen") { show = !show }.padding(horizontal = 20.dp), verticalAlignment = Alignment.CenterVertically) { Small("Erledigt · ${done.size}", Modifier.weight(1f)); Sign(if (show) Ico.UP else Ico.DOWN, Leise, 16.sp) }
            if (show) done.forEach { i -> Plan(i, m, now, send, open) }
        }
    }
    val free = m.tasks.count { it.day == null }
    if (all.none { it.open } && free > 0) item("ohne datum") { Box(Modifier.padding(start = 8.dp)) { Soft(if (free == 1) "1 Aufgabe ohne Datum" else "$free Aufgaben ohne Datum") { tab(1) } } }
    val limits = m.limits.filter { it.first >= d && it.first <= d.plusDays(60) }.take(3)
    if (limits.isNotEmpty()) {
        item("fristen") { Head("Fristen") }
        items(limits, { "frist ${it.first} ${it.second}" }) { Limit(it, d) }
    }
}

private fun <T> LazyListScope.items(l: List<T>, key: (T) -> String, f: @Composable androidx.compose.foundation.lazy.LazyItemScope.(T) -> Unit) = items(l.size, { key(l[it]) }, { "zeile" }) { f(l[it]) }

@Composable
fun Limit(l: Pair<LocalDate, String>, d: LocalDate) {
    val n = ChronoUnit.DAYS.between(d, l.first)
    Line(l.second, right = Words.inDays(n), rightColor = if (n <= 7) Glut else Leise)
}

/** Das Wichtigste groß: laufende Uhr, das Nächste oder die gute Nachricht */
@Composable
private fun Now(m: Model, next: Item?, now: LocalDateTime, all: List<Item>, send: (JSONObject, String) -> Unit, a: Actions, open: (Panel) -> Unit) = Column(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 24.dp, bottom = 16.dp)) {
    val k = m.clock
    val d = now.toLocalDate()
    if (k != null) {
        val min = Duration.between(k.since, now.atZone(ZoneId.systemDefault()).toInstant()).toMinutes().coerceAtLeast(0).toInt()
        Small("Läuft seit ${Words.span(min)}", color = Glut)
        Title(k.text.ifBlank { k.kind.label })
        Box(Modifier.padding(top = 14.dp)) { Chips { Big("Fertig und loggen") { a.stop() }; Big("Verwerfen", strong = false) { a.cancel() } } }
    } else if (next != null) {
        Small("Um ${next.time} · ${Words.until(next.time!!, now.toLocalTime().truncatedTo(ChronoUnit.MINUTES))}", color = Glut)
        Box(Modifier.clip(RoundedCornerShape(12.dp)).clickable(onClickLabel = "Mehr") { open(Panel.OfItem(next)) }) { Title(next.text) }
        Box(Modifier.padding(top = 14.dp)) { Chips {
            if (m.canTick(next, d)) Big("Erledigt") { send(Ops.tick(next, true), "Erledigt: ${next.text}") }
            if (next.kind in CLOCKS) Big("Uhr starten", strong = false) { a.clock(Clock(java.time.Instant.now(), next.kind, next.text)) }
        } }
    } else {
        val left = all.count { it.open && it.day == d }
        Title(if (m.stand == null) "Hallo" else if (left > 0) "Ohne Uhrzeit offen" else if (all.isEmpty()) "Heute ist frei" else "Alles erledigt")
        m.items.filter { it.day == d.plusDays(1) && it.open }.minByOrNull { it.time ?: java.time.LocalTime.MAX }?.let { if (left == 0) Small("Morgen zuerst: ${it.time?.let { t -> "$t " } ?: ""}${it.text}", Modifier.padding(top = 4.dp)) }
    }
}
val CLOCKS = listOf(Kind.TRAINING, Kind.KAJAK, Kind.LERNEN, Kind.CONTENT)

@Composable
private fun Plan(i: Item, m: Model, now: LocalDateTime, send: (JSONObject, String) -> Unit, open: (Panel) -> Unit, mod: Modifier = Modifier) {
    val d = now.toLocalDate()
    val can = m.canTick(i, d)
    val late = i.day < d
    val t = if (i.from == "aufgabe") m.tasks.find { it.note == i.note && it.short == i.text && it.day == i.day } else null
    Line(
        i.text, mod,
        sub = if (i.skip) "Ausgelassen" else i.note?.substringAfterLast('/')?.removeSuffix(".md")?.takeIf { it != i.text },
        right = if (late) i.day.show("d. MMM").removeSuffix(".") else i.time?.toString() ?: "",
        rightColor = if (late && i.from == "frist") Rot else Leise,
        checked = if (can) i.done else null, dot = if (can) null else i.kind.tint(), strike = i.done,
        // ein Termin, der vorbei ist, tritt zurück
        dim = !i.open || (!can && !late && i.time != null && i.time < now.toLocalTime().minusMinutes(30)),
        onCheck = { on -> send(Ops.tick(i, on || i.skip, false), if (on) "Erledigt: ${i.text}" else "Wieder offen: ${i.text}") },
        toRight = if (can && i.open) Swipe("Erledigt", Ico.CHECK) { send(Ops.tick(i, true), "Erledigt: ${i.text}") } else null,
        toLeft = if (!i.open) null else if (t != null) Swipe("Morgen", Ico.RIGHT) { send(Ops.move(t, d.plusDays(1)), "Auf morgen gelegt: ${i.text}") } else if (can) Swipe("Auslassen", Ico.SKIP) { send(Ops.tick(i, true, true), "Ausgelassen: ${i.text}") } else null,
    ) { open(if (t != null) Panel.OfTask(t) else Panel.OfItem(i)) }
}

// ---------------------------------------------------------------- Aufgaben

@Composable
private fun Tasks(m: Model, d: LocalDate, send: (JSONObject, String) -> Unit, say: (String, List<String>) -> Unit, a: Actions, open: (Panel) -> Unit) = Column {
    var q by rememberSaveable { mutableStateOf("") }
    var find by rememberSaveable { mutableStateOf(false) }
    var area by rememberSaveable { mutableStateOf("") }
    var pick by remember { mutableStateOf(setOf<String>()) }
    BackHandler(pick.isNotEmpty()) { pick = emptySet() }
    val line: @Composable (Task, Boolean) -> Unit = { t, dated ->
        val toggle = { pick = if (t.key in pick) pick - t.key else pick + t.key }
        androidx.compose.runtime.key(t.key) {
            Line(
                if (dated) t.short else t.text, sub = t.title.takeIf { it.isNotEmpty() && !it.startsWith("neu") }, right = if (dated && t.day != null) Words.day(t.day, d) else "", checked = false,
                onCheck = { send(Ops.tick(t, true), "Erledigt: ${t.short}") },
                toRight = Swipe("Erledigt", Ico.CHECK) { send(Ops.tick(t, true), "Erledigt: ${t.short}") },
                toLeft = Swipe("Morgen", Ico.RIGHT) { send(Ops.move(t, d.plusDays(1)), "Auf morgen gelegt: ${t.short}") },
                ground = if (t.key in pick) Feld else Raum, onLong = toggle,
            ) { if (pick.isEmpty()) open(Panel.OfTask(t)) else toggle() }
        }
    }
    val many = m.tasks.filter { it.key in pick }
    if (many.isNotEmpty()) Column(Modifier.padding(start = 20.dp, end = 8.dp)) {
        val n = if (many.size == 1) "1 Aufgabe" else "${many.size} Aufgaben"
        Row(verticalAlignment = Alignment.CenterVertically) { Title("${many.size} gewählt", Modifier.weight(1f)); Round(Ico.X, "Auswahl aufheben") { pick = emptySet() } }
        Chips {
            Chip("Erledigt", sign = Ico.CHECK) { say("$n erledigt", many.map { a.send(Ops.tick(it, true)) }); pick = emptySet() }
            for ((w, x) in listOf("Heute" to d, "Morgen" to d.plusDays(1), "Nächste Woche" to Words.monday(d).plusDays(7), "Ohne Datum" to null)) Chip(w, sign = if (x == null) Ico.X else Ico.RIGHT) { say("$n: $w", many.filter { it.day != x }.map { a.send(Ops.move(it, x)) }); pick = emptySet() }
            Chip("Anderer Tag", sign = Ico.DATE) { open(Panel.Dates(many)); pick = emptySet() }
        }
    } else Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Title("Aufgaben"); Small("${m.tasks.size} offen") }
        Round(if (find) Ico.X else Ico.FIND, if (find) "Suche schließen" else "Suchen") { find = !find; q = "" }
    }
    if (find) Input(q, { q = it }, "Aufgaben durchsuchen", Modifier.fillMaxWidth().padding(20.dp, 12.dp, 20.dp, 0.dp))
    val areas = m.tasks.groupingBy { it.area }.eachCount().entries.sortedByDescending { it.value }
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 12.dp), Arrangement.spacedBy(8.dp)) {
        Chip("Alle", area.isEmpty()) { area = "" }
        for ((n, c) in areas) Chip("$n  $c", area == n) { area = if (area == n) "" else n }
    }
    val list = m.tasks.filter { (area.isEmpty() || it.area == area) && q.trim().lowercase(DE).split(' ').all { w -> w in "${it.text} ${it.title}".lowercase(DE) } }
    val late = list.filter { it.day != null && it.day < d }.sortedBy { it.day }
    if (late.isNotEmpty()) {
        Head("Liegen geblieben", "Auf heute") { say(if (late.size == 1) "Auf heute gelegt" else "${late.size} auf heute gelegt", late.map { a.send(Ops.move(it, d)) }) }
        late.forEach { line(it, true) }
    }
    val soon = list.filter { it.day != null && it.day >= d }.sortedBy { it.day }
    if (soon.isNotEmpty()) { Head("Mit Datum"); soon.forEach { line(it, true) } }
    for ((n, l) in list.filter { it.day == null }.groupBy { it.area }.entries.sortedByDescending { it.value.size }) {
        var all by rememberSaveable(n) { mutableStateOf(false) }
        Head(n, if (l.size > 5 && q.isEmpty()) { if (all) "Weniger" else "Alle ${l.size}" } else null) { all = !all }
        (if (all || q.isNotEmpty()) l else l.take(5)).forEach { line(it, false) }
    }
    if (list.isEmpty()) Small(if (m.tasks.isEmpty()) "Keine offenen Aufgaben." else "Nichts gefunden.", Modifier.padding(20.dp))
}

// ---------------------------------------------------------------- Log

@Composable
private fun Logs(m: Model, d: LocalDate, open: (Panel) -> Unit) = Column {
    var q by rememberSaveable { mutableStateOf("") }
    var find by rememberSaveable { mutableStateOf(false) }
    var kind by rememberSaveable { mutableStateOf<Kind?>(null) }
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Title("Log", Modifier.weight(1f))
        Round(if (find) Ico.X else Ico.FIND, if (find) "Suche schließen" else "Suchen") { find = !find; q = "" }
    }
    if (find) Input(q, { q = it }, "Logs durchsuchen", Modifier.fillMaxWidth().padding(20.dp, 12.dp, 20.dp, 0.dp))
    val there = Kind.entries.filter { k -> m.log.any { it.kind == k } }
    if (there.size > 1) Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 12.dp), Arrangement.spacedBy(8.dp)) {
        Chip("Alles", kind == null) { kind = null }
        for (k in there) Chip(k.label, kind == k, k.icon, k.tint()) { kind = if (kind == k) null else k }
    }
    val list = m.log.filter { (kind == null || it.kind == kind) && q.trim().lowercase(DE) in it.text.lowercase(DE) }
    for ((day, l) in list.groupBy { it.day }.toSortedMap(reverseOrder())) {
        Head(Words.day(day, d))
        for (e in l) Line(e.text, right = e.time, dot = e.kind.tint(), tail = { if (e.op != null) Box(Modifier.semantics { contentDescription = "unterwegs zum PC" }) { Sign(Ico.CLOUD, Leise, 17.sp) } }) { open(Panel.OfEntry(e)) }
    }
    if (list.isEmpty()) Small(if (m.log.isEmpty()) "Noch nichts geloggt. Das Plus unten ist der schnellste Weg." else "Nichts gefunden.", Modifier.padding(20.dp))
}

// ---------------------------------------------------------------- Woche

@Composable
private fun Week(m: Model, d: LocalDate, open: (Panel) -> Unit) = Column {
    var day by rememberSaveable(d) { mutableStateOf(d.toString()) }
    val sel = LocalDate.parse(day)
    val mo = Words.monday(d)
    Title("Woche", Modifier.padding(horizontal = 20.dp))
    // heute und die nächsten sieben Tage
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 14.dp)) {
        for (x in (0L..6L).map { d.plusDays(it) }) {
            val on = x == sel
            val l = m.on(x)
            Column(Modifier.weight(1f).heightIn(min = 72.dp).clip(RoundedCornerShape(16.dp)).background(if (on) Feld else Color.Transparent).selectable(on, role = Role.Tab) { day = x.toString() }.semantics(true) { contentDescription = "${Words.day(x, d)}, ${l.size} Einträge" }.padding(vertical = 8.dp), Arrangement.spacedBy(3.dp), Alignment.CenterHorizontally) {
                Text(x.show("EE").removeSuffix("."), color = if (on) Glut else Leise, fontSize = 13.sp, lineHeight = 16.sp)
                Text("${x.dayOfMonth}", fontWeight = if (x == d) FontWeight.Bold else FontWeight.Normal)
                Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) { l.map { it.kind }.distinct().take(3).forEach { Box(Modifier.size(5.dp).clip(CircleShape).background(it.tint())) } }
            }
        }
    }
    val plan = m.on(sel)
    if (plan.isEmpty()) Small("${Words.day(sel, d)} steht nichts an.", Modifier.padding(20.dp, 8.dp))
    plan.forEach { i -> Line(i.text, right = i.time?.toString() ?: "", dot = i.kind.tint(), dim = !i.open, strike = i.done, sub = if (i.skip) "Ausgelassen" else null) { open(Panel.OfItem(i)) } }

    Head("Diese Woche")
    for (k in CLOCKS) {
        val (n, min) = Words.count(m.log, k, mo, d)
        // gleich lange Stücke vergleichen: letzte Woche nur bis zum selben Wochentag
        val (v, _) = Words.count(m.log, k, mo.minusDays(7), d.minusDays(7))
        if (n + v > 0) Line("${k.label}", sub = if (v > 0) "letzte Woche bis dahin $v ${if (v == 1) "Tag" else "Tage"}" else null, right = "$n ${if (n == 1) "Tag" else "Tage"}" + if (min > 0) " · ${Words.span(min)}" else "", rightColor = Weiss, dot = k.tint())
    }
    if (CLOCKS.all { Words.count(m.log, it, mo.minusDays(7), d).first == 0 }) Small("Was du loggst, zählt hier zusammen.", Modifier.padding(horizontal = 20.dp))

    val lifts = Words.lifts(m.log)
    if (lifts.isNotEmpty()) Head("Übungen")
    for ((n, l) in lifts.take(8)) {
        val best = l.maxBy { it.kg }
        Line(n, sub = if (l.size > 1 && best.kg > l.last().kg) "Bestwert ${Words.weight(best.kg)}, ${Words.day(best.day, d)}" else if (l.size > 1) "Bisher am meisten" else null, right = "${Words.weight(l.last().kg)} ${l.last().rest}".trim(), rightColor = Weiss, dot = Kind.TRAINING.tint()) { open(Panel.OfLift(n, l)) }
    }

    val hist = m.routines.map { it to Words.history(it, m.log, d) }.filter { it.second.isNotEmpty() }
    if (hist.isNotEmpty()) Head("Routinen, letzte vier Wochen")
    for ((r, h) in hist) {
        val done = h.count { it.second == true }
        Column(Modifier.fillMaxWidth().clickable(onClickLabel = "Nachtragen") { open(Panel.OfRoutine(r)) }.padding(horizontal = 20.dp, vertical = 8.dp).semantics(true) { contentDescription = "${r.text}: $done von ${h.size} geschafft, ${Words.week(r, m.log, d)}" }) {
            Row(verticalAlignment = Alignment.CenterVertically) { Text(r.text, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis); Small("$done von ${h.size}", Modifier.padding(start = 12.dp)) }
            Small(Words.week(r, m.log, d))
            Row(Modifier.padding(top = 7.dp), Arrangement.spacedBy(4.dp)) { h.takeLast(28).forEach { (_, ok) -> Box(Modifier.size(8.dp).clip(CircleShape).background(when (ok) { true -> r.kind.tint(); null -> Leise.copy(alpha = 0.5f); false -> Feld })) } }
        }
    }
    if (m.set.weight && m.weight.size > 1) Weight(m)

    val back = Words.review(m, mo.minusDays(7))
    if (back.isNotEmpty()) { Head("Rückblick auf letzte Woche"); back.forEach { Small(it, Modifier.padding(horizontal = 20.dp, vertical = 4.dp), Weiss) } }
    val l = m.limits.filter { it.first >= d }
    if (l.isNotEmpty()) { Head("Alle Fristen"); l.forEach { Limit(it, d) } }
}

@Composable
private fun Weight(m: Model) {
    var span by rememberSaveable { mutableIntStateOf(90) }
    val last = m.weight.last().first
    val w = m.weight.filter { ChronoUnit.DAYS.between(it.first, last) <= span }
    val t = Words.trend(m.weight).filter { ChronoUnit.DAYS.between(it.first, last) <= span }
    Head("Gewicht")
    Column(Modifier.padding(horizontal = 20.dp)) {
        Title(Words.kilo(t.last().second))
        val r = Words.rate(m.weight)
        Small("Trend" + (r?.let { String.format(DE, " · %+.2f kg pro Woche", it).replace("-", "−") } ?: "") + " · zuletzt ${Words.kilo(m.weight.last().second)}")
        Words.goal(m.weight, m.goal)?.let { Small(it, Modifier.padding(top = 2.dp)) }
        val goal = m.goal
        val all = w.map { it.second }
        val (lo, hi) = all.min() - 0.5 to all.max() + 0.5
        val days = maxOf(1, ChronoUnit.DAYS.between(w.first().first, last)).toFloat()
        val col = Kind.GEWICHT.tint()
        Canvas(Modifier.fillMaxWidth().height(120.dp).padding(vertical = 12.dp).semantics { contentDescription = "Gewicht von ${Words.kilo(t.first().second)} auf ${Words.kilo(t.last().second)} in ${days.toInt()} Tagen" }) {
            val p = 4.dp.toPx()
            val y = { k: Double -> p + ((size.height - 2 * p) * (1 - (k - lo) / (hi - lo))).toFloat() }
            val x = { q: LocalDate -> p + (size.width - 2 * p) * ChronoUnit.DAYS.between(w.first().first, q) / days }
            // das Ziel nur, wenn es in den Ausschnitt passt; sonst drückt es die Kurve platt
            if (goal != null && goal in lo..hi) drawLine(Leise, Offset(0f, y(goal)), Offset(size.width, y(goal)), 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 12f)))
            w.forEach { (q, k) -> drawCircle(col.copy(alpha = 0.35f), 2.5.dp.toPx(), Offset(x(q), y(k))) }
            val path = Path()
            t.forEachIndexed { i, (q, k) -> if (i == 0) path.moveTo(x(q), y(k)) else path.lineTo(x(q), y(k)) }
            drawPath(path, col, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
            drawCircle(col, p, Offset(x(t.last().first), y(t.last().second)))
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) { for ((n, v) in listOf("4 Wochen" to 28, "3 Monate" to 90, "Alles" to 10000)) Chip(n, span == v) { span = v } }
    }
}

// ---------------------------------------------------------------- Verbinden

@Composable
private fun Connect(a: Actions) = Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().imePadding().padding(28.dp), Arrangement.Center) {
    var link by rememberSaveable { mutableStateOf("") }
    var bad by remember { mutableStateOf(false) }
    Title("Mit dem PC verbinden")
    Spacer(Modifier.height(18.dp))
    listOf("Öffne am PC in Basalt die Einstellungen.", "Drück unter „Handy“ auf „Handy verbinden“.", "Sieh dir den Code mit der Kamera-App an und folge dem Link.").forEachIndexed { i, t ->
        Row(Modifier.padding(vertical = 7.dp)) { Text("${i + 1}", Modifier.padding(end = 16.dp), Glut, fontWeight = FontWeight.Bold); Text(t) }
    }
    Spacer(Modifier.height(26.dp))
    Input(link, { link = it; bad = false }, "Oder den Link hier einfügen", Modifier.fillMaxWidth())
    if (bad) Small("Das ist kein Link aus Basalt.", Modifier.padding(start = 6.dp, top = 8.dp), Rot)
    if (link.isNotBlank()) Big("Verbinden", Modifier.padding(top = 12.dp)) { bad = !a.connect(link) }
}

/** Ein Link von außen könnte von jedem kommen, also fragt die App immer nach. */
@Composable
fun Ask(host: String, again: Boolean, yes: () -> Unit, no: () -> Unit) = AlertDialog(no, { TextButton(yes) { Text("Verbinden", color = Glut) } }, dismissButton = { TextButton(no) { Text("Abbrechen", color = Leise) } }, title = { Text("Mit diesem PC verbinden?") }, text = {
    Text("Logs und Haken gehen verschlüsselt über $host." + if (again) " Das ersetzt die bisherige Verbindung." else "", fontSize = 15.sp)
})
