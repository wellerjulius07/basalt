package de.basalt.handy

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.Locale

data class Note(val path: String, val area: String, val at: Long, val text: String) {
    val title get() = path.substringAfterLast('/').removeSuffix(".md")
}

/** Notizen aus den Bereichen, die am PC freigegeben sind. Liegen nur im privaten Speicher der App. */
object Notes {
    val all = MutableStateFlow<List<Note>>(emptyList())
    private fun file(c: Context) = File(c.filesDir, "notizen.json")

    fun load(c: Context) { all.value = runCatching { parse(file(c).readText()) }.getOrDefault(emptyList()) }

    /** Leere Liste heißt: am PC abgeschaltet, dann verschwindet auch hier alles */
    fun save(c: Context, json: String) {
        val l = parse(json)
        if (l.isEmpty()) file(c).delete() else {
            val tmp = File(c.filesDir, "notizen.neu")
            tmp.writeText(json)
            tmp.renameTo(file(c))
        }
        all.value = l
    }
    fun parse(t: String): List<Note> = JSONArray(t).objects().map { Note(it.getString("p"), it.getString("b"), it.getLong("m"), it.getString("t")) }

    /** Alle Wörter müssen vorkommen; Treffer im Titel zuerst */
    fun find(l: List<Note>, q: String): List<Pair<Note, String>> {
        val w = q.trim().lowercase(Locale.GERMAN).split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (w.isEmpty()) return emptyList()
        return l.mapNotNull { n ->
            val (t, b) = n.title.lowercase(Locale.GERMAN) to n.text.lowercase(Locale.GERMAN)
            if (!w.all { it in t || it in b }) return@mapNotNull null
            val at = w.map { b.indexOf(it) }.filter { it >= 0 }.minOrNull()
            val s = if (at == null) "" else {
                val start = (at - 40).coerceIn(0, n.text.length)
                val end = (at + 80).coerceIn(start, n.text.length)
                n.text.substring(start, end).replace(Regex("[#*>|\\[\\]\\n]+"), " ").trim()
            }
            Triple(n, s, w.count { it in t } * 1000 + w.sumOf { x -> b.split(x).size - 1 })
        }.sortedByDescending { it.third }.take(50).map { it.first to it.second }
    }

    private val INLINE_CODE = Regex("`[^`\\n]*`")
    private val WIKI = Regex("\\[\\[([^\\]|#\\n]+)(?:#[^\\]|\\n]*)?(?:\\|[^\\]\\n]*)?]]")
    private val TAG = Regex("(?:^|[\\s(])#([\\p{L}\\p{N}_/-]+)")

    private fun stripCode(text: String): String {
        val out = StringBuilder()
        var fence: String? = null
        for (raw in text.lines()) {
            val tr = raw.trimStart()
            if (fence != null) {
                if (tr.startsWith(fence)) fence = null
                continue
            }
            if (tr.startsWith("```")) { fence = "```"; continue }
            if (tr.startsWith("~~~")) { fence = "~~~"; continue }
            out.append(INLINE_CODE.replace(raw, " ")).append('\n')
        }
        return out.toString()
    }

    /** Löst ein [[Wikilink]]-Ziel pfadgenau oder über den Titel auf */
    fun resolve(all: List<Note>, target: String): Note? {
        val raw = target.substringBefore('#').substringBefore('|').trim().replace('\\', '/').trimStart('/')
        if (raw.isEmpty()) return null
        val withMd = if (raw.endsWith(".md", true)) raw else "$raw.md"
        val low = withMd.lowercase(Locale.GERMAN)
        all.find { it.path.lowercase(Locale.GERMAN) == low }?.let { return it }
        if ('/' in low) return all.find { it.path.lowercase(Locale.GERMAN).endsWith("/$low") }
        val title = raw.removeSuffix(".md").removeSuffix(".MD")
        return all.find { it.title.equals(title, true) }
    }

    /** Alle [[Wikilinks]] einer Notiz ohne Codeblöcke */
    fun wikilinks(text: String): List<String> = WIKI.findAll(stripCode(text)).map { it.groupValues[1].trim() }.filter { it.isNotEmpty() }.distinct().toList()

    /** Alle anderen Notizen, die auf [note] verweisen */
    fun backlinks(all: List<Note>, note: Note): List<Note> = all
        .filter { it.path != note.path && wikilinks(it.text).any { t -> resolve(all, t)?.path == note.path } }
        .sortedBy { it.title.lowercase(Locale.GERMAN) }

    /** Alle #Schlagwörter einer Notiz (ohne reine Zahlen und ohne Codeblöcke) */
    fun tags(text: String): List<String> = TAG.findAll(stripCode(text))
        .map { it.groupValues[1].trimEnd('/').lowercase(Locale.GERMAN) }
        .filter { it.isNotEmpty() && it.any { c -> !c.isDigit() } }
        .distinct()
        .toList()

    /** Alle #Schlagwörter über alle Notizen samt übergeordneter Präfixe */
    fun allTags(all: List<Note>): List<Pair<String, Int>> {
        val counts = mutableMapOf<String, Int>()
        for (n in all) {
            val seen = mutableSetOf<String>()
            for (t in tags(n.text)) {
                var i = t.indexOf('/')
                while (i > 0) {
                    seen += t.substring(0, i)
                    i = t.indexOf('/', i + 1)
                }
                seen += t
            }
            for (t in seen) counts[t] = (counts[t] ?: 0) + 1
        }
        return counts.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key }).map { it.key to it.value }
    }

    /** Filtert Notizen nach exaktem #Schlagwort oder Unter-Schlagwort (#a/b) */
    fun filterByTag(all: List<Note>, tag: String): List<Note> {
        val want = tag.trim().removePrefix("#").lowercase(Locale.GERMAN)
        if (want.isEmpty()) return all
        return all.filter { n -> tags(n.text).any { it == want || it.startsWith("$want/") } }
    }
}

/** Ein Stück einer Notiz, so weit zerlegt, wie man es am Handy zum Lesen braucht */
data class Block(val kind: Char, val level: Int, val text: String, val sign: String = "•")
// h Überschrift, p Absatz, l Liste, o offen, x erledigt, q Zitat, c Code, t Tabellenzeile, - Trennlinie

fun blocks(t: String): List<Block> {
    val out = mutableListOf<Block>()
    var fence: String? = null
    for (raw in t.lines()) {
        val trimmed = raw.trimStart()
        if (fence != null) {
            if (trimmed.startsWith(fence)) fence = null else out += Block('c', 0, raw)
            continue
        }
        if (trimmed.startsWith("```")) { fence = "```"; continue }
        if (trimmed.startsWith("~~~")) { fence = "~~~"; continue }
        val quote = raw.trimStart().startsWith(">")
        val l = if (quote) raw.trimStart().trimStart('>', ' ') else raw
        val s = l.trim()
        val deep = l.takeWhile { it == ' ' || it == '\t' }.sumOf { if (it == '\t') 4L else 1L }.toInt() / 2
        val list = Regex("^([-*+]|\\d+[.)]) (.*)$").find(s)
        when {
            s.isEmpty() -> {}
            s.matches(Regex("(-{3,}|\\*{3,})")) -> out += Block('-', 0, "")
            s.matches(Regex("#{1,6} .*")) -> out += Block('h', s.takeWhile { it == '#' }.length, s.trimStart('#').trim())
            s.startsWith("|") -> if (!s.matches(Regex("[|\\s:-]+"))) out += Block('t', 0, s.trim('|').split("|").joinToString("  ·  ") { it.trim() })
            list != null -> {
                val (sign, b) = list.destructured
                val box = Regex("^\\[(.)] (.*)$").find(b)
                out += if (box == null) Block('l', deep, b, sign.takeIf { it[0].isDigit() } ?: "•") else Block(if (box.groupValues[1] == " ") 'o' else 'x', deep, box.groupValues[2])
            }
            quote -> out += Block('q', 0, s.replace(Regex("^\\[!\\w+][+-]?\\s*"), ""))
            // aufeinanderfolgende Zeilen sind ein Absatz
            else -> out += Block('p', 0, s)
        }
    }
    return out
}

private val MARK = Regex("\\[\\[([^\\]|#]*)(?:#[^\\]|]*)?(?:\\|([^\\]]*))?]]|\\[([^\\]]+)]\\((https?://[^)\\s]+)\\)|\\*\\*(.+?)\\*\\*|`([^`]+)`|(?<![\\w*])\\*([^*\\s][^*]*)\\*(?!\\w)|~~(.+?)~~|==(.+?)==")
/** Wie md::plain am PC: Text ohne Auszeichnung */
fun plain(t: String): String = MARK.replace(t) { m -> m.groupValues.let { g -> g[2].ifEmpty { g[1] }.ifEmpty { g[3] }.ifEmpty { g[5] }.ifEmpty { g[6] }.ifEmpty { g[7] }.ifEmpty { g[8] }.ifEmpty { g[9] } } }.trim()

@Composable
private fun styled(t: String, has: (String) -> Boolean, open: (String) -> Unit): AnnotatedString = buildAnnotatedString {
    var at = 0
    val ember = TextLinkStyles(SpanStyle(color = Glut))
    for (m in MARK.findAll(t)) {
        append(t.substring(at, m.range.first))
        at = m.range.last + 1
        val g = m.groupValues
        when {
            g[1].isNotEmpty() -> { val name = g[2].ifEmpty { g[1] }; if (has(g[1])) withLink(LinkAnnotation.Clickable(g[1], ember) { open(g[1]) }) { append(name) } else append(name) }
            g[3].isNotEmpty() -> withLink(LinkAnnotation.Url(g[4], ember)) { append(g[3]) }
            g[5].isNotEmpty() -> withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(plain(g[5])) }
            g[6].isNotEmpty() -> withStyle(SpanStyle(fontFamily = FontFamily.Monospace, background = Feld)) { append(g[6]) }
            g[7].isNotEmpty() -> withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(g[7]) }
            g[8].isNotEmpty() -> withStyle(SpanStyle(textDecoration = TextDecoration.LineThrough)) { append(g[8]) }
            g[9].isNotEmpty() -> withStyle(SpanStyle(background = Glut.copy(alpha = 0.25f))) { append(plain(g[9])) }
        }
    }
    append(t.substring(at))
}

@Composable
fun NoteList(notes: List<Note>, d: LocalDate, tag: String = "", setTag: ((String) -> Unit)? = null, open: (Note) -> Unit) = Column {
    var q by rememberSaveable { mutableStateOf("") }
    var area by rememberSaveable { mutableStateOf("") }
    var localTag by rememberSaveable { mutableStateOf(tag) }
    val activeTag = if (setTag == null) localTag else tag
    val pickTag: (String) -> Unit = setTag ?: { localTag = it }
    Column(Modifier.padding(horizontal = 20.dp)) {
        Title("Notizen")
        Input(q, { q = it }, "Notizen durchsuchen", Modifier.fillMaxWidth().padding(top = 12.dp))
    }
    val day = { n: Note -> Words.day(Instant.ofEpochSecond(n.at).atZone(ZoneId.systemDefault()).toLocalDate(), d) }
    val scoped = remember(notes, activeTag) { Notes.filterByTag(notes, activeTag) }
    if (q.isNotBlank()) {
        val hits = remember(scoped, q) { Notes.find(scoped, q) }
        Head(if (hits.isEmpty()) "Nichts gefunden" else if (hits.size == 1) "1 Treffer" else "${hits.size} Treffer")
        for ((n, s) in hits) Line(n.title, sub = s) { open(n) }
        return@Column
    }
    val areas = notes.groupBy { it.area }.entries.sortedByDescending { it.value.size }
    if (areas.size > 1) Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 12.dp), Arrangement.spacedBy(8.dp)) {
        Chip("Zuletzt", area.isEmpty()) { area = "" }
        for ((n, l) in areas) Chip("$n  ${l.size}", area == n) { area = if (area == n) "" else n }
    }
    val tags = remember(notes) { Notes.allTags(notes) }
    if (tags.isNotEmpty() || activeTag.isNotEmpty()) Row(Modifier.horizontalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 10.dp), Arrangement.spacedBy(8.dp)) {
        if (activeTag.isNotEmpty()) Chip("#$activeTag  ×", true) { pickTag("") }
        for ((t, c) in tags.filter { it.first != activeTag }.take(12)) Chip("#$t  $c", false) { pickTag(t) }
    }
    val list = if (area.isEmpty()) scoped.sortedByDescending { it.at }.take(25) else scoped.filter { it.area == area }.sortedBy { it.title.lowercase(Locale.GERMAN) }
    for (n in list) Line(n.title, sub = if (area.isEmpty()) n.area else null, right = day(n)) { open(n) }
}

@Composable
fun Reader(n: Note, all: List<Note>, tasks: List<Task>, tick: (Task) -> Unit, go: (Note) -> Unit, add: () -> Unit, back: () -> Unit, onTag: ((String) -> Unit)? = null) {
    BackHandler(onBack = back)
    val find = { t: String -> Notes.resolve(all, t) }
    val list = remember(n.text) { blocks(n.text).let { b -> if (b.firstOrNull()?.let { it.kind == 'h' && plain(it.text) == n.title } == true) b.drop(1) else b } }
    val noteTags = remember(n.text) { Notes.tags(n.text) }
    val backlinks = remember(all, n.path) { Notes.backlinks(all, n) }
    Column(Modifier.fillMaxSize().background(Raum).statusBarsPadding()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) { Round(Ico.BACK, "Zurück", color = Weiss, on = back); Box(Modifier.weight(1f)); Soft("Ergänzen", add) }
        SelectionContainer {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp, 0.dp, 20.dp, 64.dp)) {
                item {
                    Column(Modifier.padding(bottom = 12.dp)) {
                        Title(n.title)
                        Small(n.area)
                        if (noteTags.isNotEmpty() && onTag != null) Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 10.dp), Arrangement.spacedBy(8.dp)) {
                            for (t in noteTags) Chip("#$t") { onTag(t) }
                        }
                    }
                }
                itemsIndexed(list, contentType = { _, b -> b.kind }) { _, b ->
                    val t = styled(b.text, { find(it) != null }) { find(it)?.let(go) }
                    when (b.kind) {
                        'h' -> Text(t, Modifier.padding(top = 18.dp, bottom = 4.dp).semantics { heading() }, fontSize = if (b.level < 3) 20.sp else 17.sp, lineHeight = 26.sp, fontWeight = FontWeight.Bold)
                        'l' -> Row(Modifier.padding(start = (12 * b.level).dp, top = 4.dp, bottom = 4.dp)) { Text(b.sign, Modifier.width(if (b.sign == "•") 18.dp else 28.dp), Leise); Text(t) }
                        'o', 'x' -> {
                            val open = tasks.find { it.note == n.path && it.text == plain(b.text) }
                            val done = b.kind == 'x' || open == null
                            Row(Modifier.offset(x = (12 * b.level - 12).dp), verticalAlignment = Alignment.CenterVertically) { Tick(done, plain(b.text)) { if (open != null) tick(open) }; Text(t, Modifier.padding(start = 4.dp), if (done) Leise else Weiss, textDecoration = if (done) TextDecoration.LineThrough else null) }
                        }
                        'q' -> Small2(t, Modifier.padding(start = 14.dp, top = 4.dp, bottom = 4.dp))
                        'c' -> Text(b.text, Modifier.fillMaxWidth().background(Hoch).padding(horizontal = 10.dp, vertical = 2.dp), fontFamily = FontFamily.Monospace, fontSize = 13.sp, lineHeight = 18.sp)
                        't' -> Text(t, Modifier.padding(vertical = 5.dp), fontSize = 15.sp, lineHeight = 20.sp)
                        '-' -> Box(Modifier.padding(vertical = 12.dp).fillMaxWidth().height(1.dp).background(Feld))
                        else -> Text(t, Modifier.padding(vertical = 5.dp))
                    }
                }
                if (backlinks.isNotEmpty()) item("backlinks") {
                    Column(Modifier.padding(top = 24.dp)) {
                        Box(Modifier.padding(bottom = 12.dp).fillMaxWidth().height(1.dp).background(Feld))
                        Small("Erwähnt in · ${backlinks.size}", Modifier.padding(bottom = 6.dp))
                        for (b in backlinks) Choice(Ico.NOTE, b.title) { go(b) }
                    }
                }
            }
        }
    }
}
@Composable
private fun Small2(t: AnnotatedString, m: Modifier) = Text(t, m, Leise, fontSize = 15.sp, lineHeight = 21.sp)
