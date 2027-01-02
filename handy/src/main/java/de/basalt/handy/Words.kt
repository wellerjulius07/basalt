package de.basalt.handy

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.time.temporal.TemporalAdjusters
import java.util.Locale
import kotlin.math.abs
import kotlin.math.pow

/** Alles, was aus Text etwas errechnet. Ohne Android, damit es sich leicht prüfen lässt. */
object Words {
    private val DE = Locale.GERMAN
    private val DAYS = listOf("montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag", "sonntag")
    private val EN_DAYS = listOf("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")
    private val SHORT = listOf("Mo", "Di", "Mi", "Do", "Fr", "Sa", "So")

    fun short(d: LocalDate) = "${SHORT[d.dayOfWeek.value - 1]} ${d.format(DateTimeFormatter.ofPattern("dd.MM."))}"

    /** „Heute“, „Morgen“, „Mittwoch“ in der nächsten Woche, sonst Datum */
    fun day(d: LocalDate, now: LocalDate): String = when (val n = ChronoUnit.DAYS.between(now, d)) {
        0L -> "Heute"
        1L -> "Morgen"
        -1L -> "Gestern"
        else -> if (n in 2..6) d.format(DateTimeFormatter.ofPattern("EEEE", DE)) else d.format(DateTimeFormatter.ofPattern("EEE d. MMM", DE)).replace("..", ".")
    }

    /** „in 2 Stunden“, „jetzt“, „seit 20 Minuten“ */
    fun until(t: LocalTime, now: LocalTime): String {
        val m = ChronoUnit.MINUTES.between(now, t)
        val a = abs(m)
        val s = when { a < 60 -> if (a == 1L) "1 Minute" else "$a Minuten"; a < 90 -> "1 Stunde"; else -> "${(a + 30) / 60} Stunden" }
        return when { m == 0L -> "jetzt"; m > 0 -> "in $s"; else -> "seit $s" }
    }

    fun inDays(n: Long) = when (n) { 0L -> "heute"; 1L -> "morgen"; else -> if (n < 21) "in $n Tagen" else "in ${(n + 3) / 7} Wochen" }

    data class Found(val date: LocalDate?, val time: LocalTime?, val text: String)

    /**
     * Zeitangabe am Anfang oder Ende eines Textes: „morgen Reifen holen“, „Reifen holen am 6.1.“, „gestern um 18:00 Legday“.
     * In der Mitte zählt nichts, damit „Mathe für morgen gelernt“ bleibt, wie es ist.
     */
    fun find(text: String, now: LocalDateTime, past: Boolean): Found {
        var t = text.trim()
        var date: LocalDate? = null
        var time: LocalTime? = null
        val d = now.toLocalDate()
        val sign = if (past) -1L else 1L
        fun weekday(w: Int): LocalDate = DayOfWeek.of(w + 1).let { if (past) d.with(TemporalAdjusters.previous(it)) else d.with(TemporalAdjusters.next(it)) }
        val rules: List<Pair<String, (MatchResult) -> LocalDate?>> = listOf(
            "heute|today" to { d },
            (if (past) "gestern|yesterday" else "übermorgen") to { d.plusDays(if (past) -1 else 2) },
            (if (past) "vorgestern" else "morgen|tomorrow") to { d.plusDays(if (past) -2 else 1) },
            (if (past) "vor (\\d{1,2}) tagen|(\\d{1,2}) days? ago" else "in (\\d{1,2}) (?:tagen|days?)") to { m -> d.plusDays(sign * m.groupValues.drop(1).first { it.isNotEmpty() }.toLong()) },
            (if (past) "vor einer woche|last week" else "nächste woche|next week") to { if (past) d.minusWeeks(1) else d.with(TemporalAdjusters.next(DayOfWeek.MONDAY)) },
            "(?:am |letzten |nächsten |kommenden )?(${DAYS.joinToString("|")})" to { m -> weekday(DAYS.indexOf(m.groupValues[1].lowercase(DE))) },
            "(?:on |last |next )?(${EN_DAYS.joinToString("|")})" to { m -> weekday(EN_DAYS.indexOf(m.groupValues[1].lowercase(Locale.ROOT))) },
            "(?:(?:am|bis) )?(?:(?:${SHORT.joinToString("|")})\\.?,? )?(\\d{1,2})\\.(\\d{1,2})\\.(\\d{4})?" to { m ->
                val (a, b, y) = m.destructured
                runCatching {
                    if (y.isNotEmpty()) LocalDate.of(y.toInt(), b.toInt(), a.toInt())
                    // ohne Jahr: das nächstliegende in der passenden Richtung
                    else (-1..1).mapNotNull { runCatching { LocalDate.of(d.year + it, b.toInt(), a.toInt()) }.getOrNull() }.filter { if (past) it <= d else it >= d }.minByOrNull { abs(ChronoUnit.DAYS.between(d, it)) }
                }.getOrNull()
            },
        )
        val clock = "(?:(?:um|at) )?(\\d{1,2}):(\\d{2})(?: uhr)?|(?:um|at) (\\d{1,2})(?: uhr)?|(\\d{1,2}) uhr"
        fun <T> cut(rule: String, make: (MatchResult) -> T?): T? {
            for (r in listOf(Regex("^(?:$rule)(?=[\\s:,]|$)[:,]?\\s*", RegexOption.IGNORE_CASE), Regex("(?:^|(?<!\\bam)(?<!\\bfür)(?<!\\bvon)(?<!\\bfor)\\s+)(?:$rule)$", RegexOption.IGNORE_CASE))) {
                val m = r.find(t) ?: continue
                val v = make(m) ?: continue
                val rest = t.removeRange(m.range).trim()
                if (rest.isEmpty()) continue
                t = rest
                return v
            }
            return null
        }
        for (i in 0..1) {
            if (date == null) for ((r, f) in rules) { date = cut(r, f); if (date != null) break }
            if (past && time == null) time = cut(clock) { m -> runCatching { m.groupValues.drop(1).filter { it.isNotEmpty() }.let { LocalTime.of(it[0].toInt(), it.getOrElse(1) { "0" }.toInt()) } }.getOrNull() }
        }
        return Found(date, time, t)
    }

    private val DATED = Regex("^(\\W*)(?:Mo|Di|Mi|Do|Fr|Sa|So)\\.?,?\\s+\\d{1,2}\\.\\d{1,2}\\.(?:\\d{4})?(\\s*[:·–-]?\\s*)(.+)$", RegexOption.IGNORE_CASE)
    private val UNTIL = Regex("^bis\\s+\\d{1,2}\\.\\d{1,2}\\.(?:\\d{4})?(\\s*:?\\s*.+)$", RegexOption.IGNORE_CASE)
    /** So heißt die Aufgabe, nachdem der PC sie verschoben hat; dieselbe Regel steht in logs.rs */
    fun moved(text: String, to: LocalDate?): String {
        DATED.find(text)?.let { m -> val (a, b, c) = m.destructured; return if (to == null) a + c else "$a${short(to)}$b$c" }
        if (to == null) return text
        UNTIL.find(text)?.let { return "Bis ${to.dayOfMonth}.${to.monthValue}.${it.groupValues[1]}" }
        return "${short(to)} $text"
    }

    private val TIMED = Regex("\\s*\\(\\d{2}:\\d{2}\\)$")
    fun bare(t: String) = t.replace(TIMED, "")

    /** Was du um diese Zeit oft loggst, höchstens fünf */
    fun usual(log: List<Entry>, now: LocalDateTime): List<Pair<Kind, String>> = log
        .filter { it.kind != null && it.kind != Kind.GEWICHT && it.kind != Kind.IDEE && !it.text.startsWith("Erledigt:") && !it.text.startsWith("Ausgelassen:") && it.text.length <= 40 && !TIMED.containsMatchIn(it.text) }
        .groupBy { it.kind!! to it.text }
        .filter { it.value.size >= 2 }
        .mapValues { (_, e) ->
            e.sumOf {
                val age = ChronoUnit.DAYS.between(it.day, now.toLocalDate()).coerceAtLeast(0)
                val h = runCatching { LocalTime.parse(it.time).hour }.getOrDefault(12)
                val off = abs(h - now.hour).let { o -> minOf(o, 24 - o) }
                0.96.pow(age.toDouble()) * (if (off <= 2) 2.0 else 1.0)
            }
        }
        .entries.sortedByDescending { it.value }.take(5).map { it.key }
        // ist noch wenig oft geloggt, füllen die letzten Einträge auf
        .let { often -> (often + log.asReversed().filter { it.kind in listOf(Kind.TRAINING, Kind.KAJAK, Kind.LERNEN, Kind.CONTENT) && it.text.length <= 40 && !TIMED.containsMatchIn(it.text) && !it.text.startsWith("Erledigt:") }.map { it.kind!! to it.text }).distinct().take(maxOf(3, often.size)) }

    /** Letzter Log, der mit demselben Wort beginnt: „Bankdrücken 80 kg 3x5“ */
    fun lastTime(log: List<Entry>, text: String): Entry? {
        val w = text.trim().split(Regex("[\\s:]+")).firstOrNull()?.lowercase(DE)?.takeIf { it.length >= 4 } ?: return null
        return log.lastOrNull { e -> e.op == null && !TIMED.containsMatchIn(e.text) && e.text.length > w.length + 1 && e.text.lowercase(DE).split(Regex("[\\s:]+")).first() == w }
    }

    private val LOAD = Regex("(\\d{1,3}(?:[.,]\\d{1,2})?)\\s*kg\\b", RegexOption.IGNORE_CASE)
    /** Dieselbe Übung in früheren Logs, neueste zuerst; nur wenn Gewichte dabeistehen */
    fun same(log: List<Entry>, e: Entry): List<Entry> {
        val w = e.text.trim().split(Regex("[\\s:]+")).first().lowercase(DE)
        if (w.length < 4 || e.kind != Kind.TRAINING || !LOAD.containsMatchIn(e.text)) return emptyList()
        return log.filter { it !== e && it.kind == Kind.TRAINING && LOAD.containsMatchIn(it.text) && it.text.trim().split(Regex("[\\s:]+")).first().lowercase(DE) == w && (it.day < e.day || (it.day == e.day && it.time <= e.time)) }.asReversed().take(5)
    }

    data class Lift(val day: LocalDate, val name: String, val kg: Double, val rest: String)
    private val LIFT = Regex("^([\\p{L}][\\p{L} .()/-]{2,40}?)[:\\s]+(\\d{1,3}(?:[.,]\\d{1,2})?)\\s*kg\\b\\s*(.*)$", RegexOption.IGNORE_CASE)
    /** „Bankdrücken 82,5 kg 3x5“: Übung, Gewicht, Rest. Was nicht passt, bleibt ein normaler Log. */
    fun lift(e: Entry): Lift? = if (e.kind != Kind.TRAINING) null else LIFT.find(e.text.trim())?.let { m -> Lift(e.day, m.groupValues[1].trim(), m.groupValues[2].replace(',', '.').toDouble(), m.groupValues[3].trim()) }
    /** Übungen mit allen Werten, zuletzt gemachte zuerst */
    fun lifts(log: List<Entry>): List<Pair<String, List<Lift>>> = log.mapNotNull(::lift).groupBy { it.name.lowercase(DE) }.values.map { l -> l.last().name.replaceFirstChar(Char::uppercase) to l.sortedBy { it.day } }.sortedByDescending { it.second.last().day }
    fun weight(x: Double): String = (if (x % 1.0 == 0.0) "%.0f" else if (x * 10 % 1.0 == 0.0) "%.1f" else "%.2f").let { String.format(DE, it, x) } + " kg"

    private val SPAN = Regex("(\\d+(?:[.,]\\d+)?)\\s*(h|std|stunden?|min|minuten)\\b", RegexOption.IGNORE_CASE)
    fun minutes(t: String): Int = SPAN.findAll(t).sumOf { m -> val n = m.groupValues[1].replace(',', '.').toDouble(); if (m.groupValues[2].lowercase(DE).startsWith("min")) n else n * 60 }.toInt()
    fun span(min: Int) = if (min < 60) "$min min" else "${min / 60} h" + if (min % 60 > 0) " ${min % 60} min" else ""

    fun kilo(x: Double): String = String.format(DE, "%.1f kg", x)

    /** Geglättetes Gewicht: einzelne Ausschläge durch Wasser und Essen zählen kaum */
    fun trend(w: List<Pair<LocalDate, Double>>): List<Pair<LocalDate, Double>> {
        val days = w.groupBy { it.first }.toSortedMap().map { (d, v) -> d to v.map { it.second }.average() }
        var last: Pair<LocalDate, Double>? = null
        return days.map { (d, v) ->
            val p = last
            val x = if (p == null) v else { val a = 1 - 0.9.pow(ChronoUnit.DAYS.between(p.first, d).toDouble()); p.second + a * (v - p.second) }
            (d to x).also { last = it }
        }
    }

    /** Änderung je Woche über die letzten vier Wochen; null, solange zu wenig Werte da sind */
    fun rate(w: List<Pair<LocalDate, Double>>): Double? {
        val t = trend(w)
        val end = t.lastOrNull() ?: return null
        val part = t.filter { ChronoUnit.DAYS.between(it.first, end.first) <= 28 }
        val days = ChronoUnit.DAYS.between(part.first().first, end.first)
        return if (part.size < 6 || days < 14) null else (end.second - part.first().second) / days * 7
    }

    /** Ein Satz zum Ziel, ohne Druck und nur bei genug Werten */
    fun goal(w: List<Pair<LocalDate, Double>>, goal: Double?): String? {
        val now = trend(w).lastOrNull() ?: return null
        if (goal == null) return null
        val left = goal - now.second
        if (abs(left) < 0.5) return "Ziel erreicht. Jetzt geht es ums Halten."
        val r = rate(w)
        if (r == null || r * left <= 0 || abs(r) < 0.05) return "Noch ${kilo(abs(left))} bis zum Ziel"
        val weeks = left / r
        if (weeks > 78) return "Noch ${kilo(abs(left))} bis zum Ziel"
        val f = DateTimeFormatter.ofPattern("MMMM", DE)
        val (a, b) = listOf(weeks * 0.8, weeks * 1.3).map { now.first.plusDays((it * 7).toLong()) }
        return "Noch ${kilo(abs(left))}. In diesem Tempo " + if (a.month == b.month && a.year == b.year) "etwa im ${a.format(f)}" else "etwa ${a.format(f)} bis ${b.format(f)}"
    }

    /** Tage mit mindestens einem Log dieser Art und die Minuten dazu */
    fun count(log: List<Entry>, k: Kind, from: LocalDate, to: LocalDate): Pair<Int, Int> = log.filter { it.kind == k && it.day in from..to }.let { e -> e.map { it.day }.distinct().size to e.sumOf { minutes(it.text) } }

    fun monday(d: LocalDate): LocalDate = d.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))

    /** Geplante Tage der letzten vier Wochen: geschafft, ausgelassen, offen. Erst ab dem ersten Haken, vorher gab es die Routine hier nicht. */
    fun history(r: Routine, log: List<Entry>, d: LocalDate): List<Pair<LocalDate, Boolean?>> {
        val key = r.text + (r.time?.let { " ($it)" } ?: "")
        val done = log.filter { it.kind == r.kind && it.text == key }.map { it.day }.toSet()
        val skip = log.filter { it.text == "Ausgelassen: $key" }.map { it.day }.toSet()
        val first = (done + skip).minOrNull() ?: return emptyList()
        return (27 downTo 0).map { d.minusDays(it.toLong()) }.filter { it >= first && r.days[it.dayOfWeek.value - 1] && (it < d || it in done || it in skip) }.map { it to if (it in done) true else if (it in skip) null else false }
    }

    /** Vergessene Haken der letzten sieben Tage, neueste zuerst */
    fun missed(r: Routine, log: List<Entry>, d: LocalDate): List<LocalDate> {
        val key = r.text + (r.time?.let { " ($it)" } ?: "")
        val there = log.filter { it.text == key || it.text == "Ausgelassen: $key" }.map { it.day }.toSet()
        return (1L..7L).map { d.minusDays(it) }.filter { r.days[it.dayOfWeek.value - 1] && it !in there }
    }

    /** Stand dieser Woche. Ein Tag darf fehlen, sobald mindestens drei geplant sind: Reserven helfen beim Dranbleiben. */
    fun week(r: Routine, log: List<Entry>, d: LocalDate): String {
        val key = r.text + (r.time?.let { " ($it)" } ?: "")
        val plan = r.days.count { it }
        val done = log.filter { it.text == key && it.kind == r.kind && it.day in monday(d)..d }.map { it.day }.distinct().size
        val need = if (plan >= 3) plan - 1 else plan
        return if (done >= need) "Woche geschafft" else "diese Woche $done von $plan"
    }

    /** Wochenrückblick, höchstens sechs Zeilen, nur was wirklich da ist */
    fun review(m: Model, monday: LocalDate): List<String> {
        val end = monday.plusDays(6)
        val out = mutableListOf<String>()
        for (k in listOf(Kind.TRAINING, Kind.KAJAK, Kind.CONTENT, Kind.LERNEN)) {
            val (n, min) = count(m.log, k, monday, end)
            if (n > 0) out += "${k.label}: $n ${if (n == 1) "Tag" else "Tage"}" + if (min > 0) ", ${span(min)}" else ""
        }
        val t = trend(m.weight)
        val a = t.lastOrNull { it.first < monday }
        val b = t.lastOrNull { it.first <= end }
        if (a != null && b != null && b.first >= monday) out += "Gewicht: ${kilo(b.second)} im Trend (${String.format(DE, "%+.1f", b.second - a.second).replace("-", "−")})"
        val done = m.log.count { it.day in monday..end && it.text.startsWith("Erledigt:") }
        if (done > 0) out += if (done == 1) "1 Aufgabe erledigt" else "$done Aufgaben erledigt"
        m.log.lastOrNull { it.kind == Kind.IDEE && it.day in monday..end }?.let { out += "Idee: ${it.text.take(80)}" }
        // endet mit dem, was ansteht
        if (out.isNotEmpty()) m.limits.firstOrNull { it.first > end && it.first <= end.plusDays(14) }?.let { out += "Steht an: ${it.second}, ${short(it.first)}" }
        return out
    }
}
