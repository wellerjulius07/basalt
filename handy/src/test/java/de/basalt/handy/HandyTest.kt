package de.basalt.handy

import android.content.Context
import android.graphics.Bitmap
import android.view.View
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import com.google.zxing.BinaryBitmap
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeNotNull
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.ConscryptMode
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.temporal.ChronoUnit

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], qualifiers = "w411dp-h891dp-420dpi", application = android.app.Application::class)
@ConscryptMode(ConscryptMode.Mode.OFF) // verträgt sich nicht mit Oracles JDK
class HandyTest {
    @get:Rule val ui = createComposeRule()
    private val c: Context = ApplicationProvider.getApplicationContext()
    private val seven = Link("https://basalt-sync.beispiel-name.workers.dev", ByteArray(32) { 7 })
    private val d = LocalDate.now()

    @Before fun clean() {
        c.getSharedPreferences("basalt", 0).edit().clear().commit()
        Store.refresh(c)
    }

    private fun picture(name: String) {
        val b = ui.onRoot().captureToImage().asAndroidBitmap()
        File("build/bilder").mkdirs()
        File("build/bilder/$name.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun item(k: Long, time: String?, text: String, art: String, done: Boolean = false, von: String = "routine", note: String? = null) =
        JSONObject().put("tag", d.plusDays(k).toString()).put("zeit", time ?: JSONObject.NULL).put("text", text).put("art", art).put("fertig", done).put("von", von).put("notiz", note ?: JSONObject.NULL).put("haken", von != "frist" && !(von == "kalender" && art == "notiz")).put("aus", false)

    private fun stand(vararg erledigt: String) = JSONObject().put("v", 1).put("heute", d.toString()).put("stand", Instant.now().toString()).put("rhythmus", org.json.JSONArray(listOf("Uni", "Ruhetag")))
        .put("posten", org.json.JSONArray(listOf(
            item(-2, null, "Clip A schneiden", "content", von = "aufgabe", note = "03 Bereiche/Projekte 2027.md"), item(0, null, "Neujahr", "notiz", von = "kalender"), item(0, "10:30", "Zahnarzt", "notiz", von = "kalender"),
            item(0, "15:00", "Clip posten", "content", done = true), item(0, "17:00", "Gym: Oberkörper", "training"), item(0, "20:00", "Clip posten", "content"),
            item(1, "09:00", "Paddeltraining Fluss", "kajak", von = "kalender"), item(1, "15:00", "Clip posten", "content"), item(2, null, "Projekt B (Nr. 8)", "content", von = "aufgabe", note = "Projekte 2027.md"), item(4, null, "Steuer", "aufgabe", von = "frist"))))
        .put("aufgaben", org.json.JSONArray(listOf(Triple("Studio", "03 Bereiche/Projekte 2027.md", Words.short(d.minusDays(2)) + " Clip A schneiden"), Triple("Studio", "Projekte 2027.md", Words.short(d.plusDays(2)) + " Projekt B (Nr. 8)"), Triple("Boot & Verein", "Verein.md", "Helmliste für die Jugend fertig machen und an alle Trainer schicken"), Triple("Boot & Verein", "Verein.md", "Trockenanzug flicken"), Triple("Studium", "Mathe.md", "Übungsblatt 7"), Triple("Alltag", "Auto.md", "Reifen bestellen")).map { (b, n, t) -> JSONObject().put("bereich", b).put("notiz", n).put("text", t).put("tag", if (t.contains("Clip A")) d.minusDays(2).toString() else if (t.contains("Projekt B")) d.plusDays(2).toString() else JSONObject.NULL).put("kurz", if (t.contains("Clip A")) "Clip A schneiden" else if (t.contains("Projekt B")) "Projekt B (Nr. 8)" else JSONObject.NULL) }))
        .put("routinen", org.json.JSONArray(listOf(JSONObject().put("text", "Clip posten").put("zeit", "15:00").put("art", "content").put("tage", org.json.JSONArray(List(7) { true })), JSONObject().put("text", "Gym: Oberkörper").put("zeit", "17:00").put("art", "training").put("tage", org.json.JSONArray(List(7) { it % 2 == 0 })))))
        .put("fristen", org.json.JSONArray(listOf(4L to "Steuer", 20L to "Mathe: Abschlussklausur", 57L to "Java-Projektarbeit, Abgabe").map { JSONObject().put("tag", d.plusDays(it.first).toString()).put("text", it.second) }))
        .put("log", org.json.JSONArray((listOf(Triple(-1L, "gewicht", "72,8 kg"), Triple(-1L, "kajak", "2 h auf dem Fluss gepaddelt, mittlerer Pegel, Rolle links klappt endlich"), Triple(0L, "gewicht", "72,4 kg"), Triple(0L, "content", "Clip posten (15:00)")) + (2L..20L).filter { it % 3 != 0L }.map { Triple(-it, "content", "Clip posten (15:00)") } + listOf(2L, 4L, 9L, 11L).flatMap { listOf(Triple(-it, "training", "Gym: Oberkörper (17:00)"), Triple(-it, "training", "Oberkörper 75 min")) }).map { JSONObject().put("tag", d.plusDays(it.first).toString()).put("zeit", "06:01").put("art", it.second).put("text", it.third) }))
        .put("gewicht", org.json.JSONArray((0..9).map { org.json.JSONArray(listOf(d.minusDays(27L - 3 * it).toString(), 74.2 - 0.2 * it + 0.3 * (it % 3))) })).put("ziel", 78.0)
        .put("erledigt", org.json.JSONArray(erledigt.toList())).put("haengt", org.json.JSONArray())

    @Test fun crypto_matches_the_pc() {
        // dieselben Werte stehen in sync.rs
        assertEquals("Größe", seven.open("op:1", "CQkJCQkJCQkJCQkJYIDygfJWzNthcnDH5db9t4vc2fxqy9A"))
        val s = seven.seal("op:1", "Grüße 🛶")
        assertEquals("Grüße 🛶", seven.open("op:1", s))
        for ((about, blob) in listOf("op:2" to s, "op:1" to s.drop(1), "op:1" to "", "op:1" to "ä")) assertTrue(runCatching { seven.open(about, blob) }.isFailure)
        assertTrue(runCatching { Link(seven.base, ByteArray(32)).open("op:1", s) }.isFailure)
    }

    @Test fun links_are_checked() {
        assertEquals(seven.code, Link.parse(" ${seven.code}\n")!!.code)
        val k = seven.code.substringAfter("#")
        assertEquals(seven.code, Link.parse("basalt://verbinden?s=https%3A%2F%2Fbasalt-sync.beispiel-name.workers.dev&k=$k")!!.code)
        for (t in listOf("", "hallo", "http://a.de/#$k", "https://a.de/#$k=x", "https://a.de/#kurz", "https://a.de/pfad#$k", "https://u@a.de/#$k", "basalt://verbinden", "basalt://verbinden?s=http://a.de&k=$k")) assertNull(t, Link.parse(t))
    }

    /** Der Code stammt aus Basalts eigenem Zeichner (Test qr_picture) */
    @Test fun camera_reads_the_code() {
        val t = javaClass.getResource("/qr.pbm")!!.readText().split(Regex("\\s+")).filter { it.isNotEmpty() }
        val (w, h) = t[1].toInt() to t[2].toInt()
        val px = IntArray(w * h) { if (t[3 + it] == "1") 0xFF000000.toInt() else -1 }
        assertEquals(seven.code, QRCodeReader().decode(BinaryBitmap(HybridBinarizer(RGBLuminanceSource(w, h, px)))).text)
    }

    private fun send(o: JSONObject) = Store.add(c, o)
    private val now: LocalDateTime get() = d.atTime(16, 5)

    @Test fun waiting_entries_show_until_the_pc_has_them() {
        Store.connect(c, seven)
        Store.stand(c, 3, stand())
        val gym = Store.model.value.items.first { it.text.startsWith("Gym") }
        val ids = listOf(send(Ops.tick(gym, true)), send(Ops.log(" Lauf 8 km ", null)))
        assertNotNull(Store.lacks("Gewicht", null)); assertNotNull(Store.lacks("viel", Kind.GEWICHT)); assertNotNull(Store.lacks(" ", null)); assertNull(Store.lacks("72,8", Kind.GEWICHT))
        var m = Store.model.value
        assertTrue(m.items.first { it.key == gym.key }.done && m.waiting == 2 && m.log.last { it.op != null }.text == "Lauf 8 km")
        // Zeitpunkt immer mit Sekunden, sonst liest ihn der PC nicht
        assertTrue(Store.unsent(c).all { Regex("\\d{4}-\\d\\d-\\d\\dT\\d\\d:\\d\\d:\\d\\dZ").matches(it.getJSONObject("op").getString("erstellt")) })
        Store.stand(c, 4, stand(ids[0]).put("haengt", org.json.JSONArray(listOf(JSONObject().put("id", ids[1]).put("grund", "Zahl fehlt.")))))
        m = Store.model.value
        assertEquals(listOf(Stuck(ids[1], "Lauf 8 km", "Zahl fehlt.")), m.stuck)
        assertTrue(!m.items.first { it.key == gym.key }.done && m.waiting == 1)
        // Mitternacht ohne PC: Liegengebliebenes bleibt, verpasste Routinen nicht
        assertEquals(listOf("Clip A schneiden", "Clip posten", "Paddeltraining Fluss"), m.today(d.plusDays(1)).map { it.text }.sorted())
        // neuer Schlüssel: wartende Einträge gehen noch einmal hinaus
        Store.update(c) { it.put("sent", true); true }
        Store.connect(c, Link(seven.base, ByteArray(32)))
        assertTrue(Store.unsent(c).size == 1 && Store.model.value.stand == null && Store.nr(c) == 0L)
    }

    @Test fun disconnect_wipes_relay_and_clears_local_state() {
        androidx.work.testing.WorkManagerTestInitHelper.initializeTestWorkManager(c)
        var gotMethod = ""
        var gotPath = ""
        var gotAuth = ""
        val server = com.sun.net.httpserver.HttpServer.create(java.net.InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/v1/all") { ex ->
            gotMethod = ex.requestMethod
            gotPath = ex.requestURI.path
            gotAuth = ex.requestHeaders.getFirst("Authorization") ?: ""
            val body = """{"ok":true}""".toByteArray()
            ex.sendResponseHeaders(200, body.size.toLong())
            ex.responseBody.use { it.write(body) }
        }
        server.start()
        try {
            val local = Link("http://127.0.0.1:${server.address.port}", ByteArray(32) { 7 })
            Store.connect(c, local)
            Store.stand(c, 5, stand())
            send(Ops.log("Offener Eintrag", null))
            Store.prefs(c).edit().putInt("neu", 99).commit()
            Store.refresh(c)
            assertTrue(Store.model.value.linked && Store.model.value.waiting == 1 && Store.model.value.update == 99)

            assertTrue(Sync.disconnect(c, wipeRelay = true))
            assertEquals("DELETE", gotMethod)
            assertEquals("/v1/all", gotPath)
            assertEquals("Bearer ${local.token}", gotAuth)
            val m = Store.model.value
            assertTrue(!m.linked && m.waiting == 0 && m.stand == null && m.update == null && Store.nr(c) == 0L && Notes.all.value.isEmpty())
        } finally {
            server.stop(0)
        }
        // Offline: Trennen räumt lokal trotzdem sauber auf
        val offline = Link("http://127.0.0.1:${server.address.port}", ByteArray(32) { 7 })
        Store.connect(c, offline)
        send(Ops.log("Offline Eintrag", null))
        assertTrue(!Sync.disconnect(c, wipeRelay = true))
        assertTrue(!Store.model.value.linked && Store.model.value.waiting == 0)
    }

    @Test fun everything_can_be_taken_back_for_a_moment() {
        Store.connect(c, seven)
        Store.stand(c, 1, stand())
        val before = Store.model.value
        val t = before.tasks.first { it.short == "Clip A schneiden" }
        val reifen = before.tasks.first { it.text == "Reifen bestellen" }
        val e = before.log.last { it.text == "72,4 kg" }
        val ops = listOf(
            Ops.move(t, d.plusDays(1)), Ops.move(reifen, d), Ops.tick(reifen, true), Ops.delete(e), Ops.edit(e, "72,5 kg", Kind.GEWICHT, "06:10"),
            Ops.tick(before.items.first { it.text.startsWith("Gym") }, true, true), Ops.task("Mail an Uni", d.plusDays(2)), Ops.log("x", Kind.IDEE),
        )
        for (o in ops) {
            val id = send(o)
            assertTrue("$o", Store.model.value.copy(waiting = 0) != before.copy(waiting = 0))
            assertTrue(Store.undo(c, id))
            assertEquals("$o", before, Store.model.value)
        }
        // kurz gehalten, damit „Zurück“ geht; nach dem Senden nicht mehr
        val id = send(ops[0])
        assertTrue(Store.unsent(c, false).isEmpty() && Store.unsent(c).size == 1)
        Store.update(c) { it.put("sent", true); true }
        assertTrue(!Store.undo(c, id))
        val m = Store.model.value
        assertEquals(Words.short(d.plusDays(1)) + " Clip A schneiden", m.tasks.first { it.short == t.short }.text)
        assertTrue(m.items.any { it.text == t.short && it.day == d.plusDays(1) } && m.items.none { it.text == t.short && it.day < d })
        // gleich weiter verschieben klappt, obwohl der PC es noch nicht weiß
        send(Ops.move(m.tasks.first { it.short == t.short }, null))
        assertEquals("Clip A schneiden", Store.model.value.tasks.first { it.short == t.short }.text)
    }

    @Test fun understands_german_times() {
        val n = LocalDate.of(2027, 1, 6).atTime(18, 0) // Mittwoch
        fun f(t: String, past: Boolean = false) = Words.find(t, n, past).let { "${it.date?.let { x -> x.toString().drop(5) } ?: "-"} ${it.time ?: "-"} ${it.text}" }
        for ((t, want) in listOf(
            "morgen Reifen holen" to "01-07 - Reifen holen", "Reifen holen übermorgen" to "01-08 - Reifen holen", "Freitag Mail an Uni" to "01-08 - Mail an Uni", "Mail am Montag" to "01-11 - Mail", "Mittwoch: Gym" to "01-13 - Gym",
            "Steuer bis 31.7." to "07-31 - Steuer", "Di 12.01. Zahnarzt" to "01-12 - Zahnarzt", "3.1. Köln" to "01-03 - Köln", "in 3 Tagen anrufen" to "01-09 - anrufen", "nächste Woche Öl" to "01-11 - Öl",
            "Mathe für morgen lernen" to "- - Mathe für morgen lernen", "Brot für morgen" to "- - Brot für morgen", "Laufen am Morgen" to "- - Laufen am Morgen", "morgen" to "- - morgen", "Wagen 3.5 holen" to "- - Wagen 3.5 holen", "32.13. x" to "- - 32.13. x",
        )) assertEquals(want, f(t))
        for ((t, want) in listOf(
            "gestern um 18:00 Legday" to "01-05 18:00 Legday", "Legday 60 min gestern" to "01-05 - Legday 60 min", "vorgestern gepaddelt" to "01-04 - gepaddelt", "Montag Lauf 8 km" to "01-04 - Lauf 8 km", "14:30 Kaffee mit Alex" to "- 14:30 Kaffee mit Alex",
            "Vorlesung um 9 Uhr" to "- 09:00 Vorlesung", "Bankdrücken 80 kg 3x5" to "- - Bankdrücken 80 kg 3x5", "72,8 kg morgens" to "- - 72,8 kg morgens", "Lauf am 31.12." to "12-31 - Lauf",
        )) assertEquals(want, f(t, true))
        // dieselben Fälle wie in logs.rs
        val to = LocalDate.of(2027, 1, 6)
        assertEquals("Mi 06.01. Skyline (Nr. 8)", Words.moved("So 03.01. Skyline (Nr. 8)", to))
        assertEquals("Bis 6.1.: Köln schneiden", Words.moved("Bis 3.1.: Köln schneiden", to))
        assertEquals("Mi 06.01. Reifen holen", Words.moved("Reifen holen", to))
        assertEquals("Skyline (Nr. 8)", Words.moved("So 03.01. Skyline (Nr. 8)", null))
        // Schaltjahr ohne Jahreszahl: 29.2. darf nicht an den Nachbarjahren scheitern
        assertEquals(LocalDate.of(2028, 2, 29), Words.find("29.2. Schaltjahr", LocalDate.of(2027, 11, 1).atTime(10, 0), false).date)
        assertEquals(LocalDate.of(2028, 2, 29), Words.find("29.2. Rückblick", LocalDate.of(2028, 4, 1).atTime(10, 0), true).date)
        assertNull(Words.find("29.2. unmöglich", LocalDate.of(2026, 6, 1).atTime(10, 0), false).date)
        // Abstände zu Uhrzeiten
        val base = java.time.LocalTime.of(12, 0)
        assertEquals("jetzt", Words.until(base, base))
        assertEquals("in 1 Minute", Words.until(base.plusMinutes(1), base))
        assertEquals("in 15 Minuten", Words.until(base.plusMinutes(15), base))
        assertEquals("in 1 Stunde", Words.until(base.plusMinutes(70), base))
        assertEquals("in 2 Stunden", Words.until(base.plusMinutes(120), base))
        assertEquals("seit 20 Minuten", Words.until(base.minusMinutes(20), base))
        assertEquals("seit 2 Stunden", Words.until(base.minusMinutes(120), base))
        // Englische relative Zeitangaben (Zukunft & Vergangenheit)
        for ((t, want) in listOf(
            "today call Alex" to "01-06 - call Alex",
            "tomorrow buy tires" to "01-07 - buy tires",
            "buy tires tomorrow" to "01-07 - buy tires",
            "in 3 days dentist" to "01-09 - dentist",
            "in 1 day check mail" to "01-07 - check mail",
            "next week oil change" to "01-11 - oil change",
            "next friday send report" to "01-08 - send report",
            "on monday gym" to "01-11 - gym",
            "bread for tomorrow" to "- - bread for tomorrow",
            "tomorrow" to "- - tomorrow",
        )) assertEquals(want, f(t))
        for ((t, want) in listOf(
            "yesterday at 18:00 legday" to "01-05 18:00 legday",
            "legday 60 min yesterday" to "01-05 - legday 60 min",
            "3 days ago 5k run" to "01-03 - 5k run",
            "1 day ago swim" to "01-05 - swim",
            "last week climbed" to "12-30 - climbed",
            "last monday swim" to "01-04 - swim",
            "lecture at 9" to "- 09:00 lecture",
        )) assertEquals(want, f(t, true))
    }

    @Test fun counts_honestly() {
        fun e(k: Long, t: String, kind: Kind, h: String = "17:00") = Entry(d.minusDays(k), h, kind, t)
        assertEquals(95, Words.minutes("Legday 1,5 h und 5 min")); assertEquals(0, Words.minutes("Lauf 8 km")); assertEquals("1 h 35 min", Words.span(95))
        assertEquals(2 to 120, Words.count(listOf(e(0, "a 60 min", Kind.TRAINING), e(0, "b 30 min", Kind.TRAINING), e(1, "c 30 min", Kind.TRAINING), e(1, "d 1 h", Kind.KAJAK)), Kind.TRAINING, d.minusDays(3), d))
        // oft zu dieser Zeit gewinnt, Einmaliges und Haken zählen nicht
        val log = listOf(e(1, "Legday 60 min", Kind.TRAINING), e(8, "Legday 60 min", Kind.TRAINING), e(1, "Dehnen", Kind.TRAINING, "07:00"), e(2, "Dehnen", Kind.TRAINING, "07:00"), e(1, "Gym (17:00)", Kind.TRAINING), e(2, "Gym (17:00)", Kind.TRAINING), e(1, "einmal", Kind.NOTIZ), e(3, "Bankdrücken 80 kg 3x5", Kind.TRAINING))
        assertEquals(listOf("Legday 60 min", "Dehnen", "Bankdrücken 80 kg 3x5"), Words.usual(log, now).map { it.second })
        assertEquals("Bankdrücken 80 kg 3x5", Words.lastTime(log, "bankdrücken 82")?.text); assertNull(Words.lastTime(log, "xy"))
        // Gewicht: ein Ausreißer bewegt den Trend kaum, das Ziel kommt nur als Spanne
        val w = (0..28).map { d.minusDays(28L - it) to 72.0 + it * 0.05 }
        assertTrue(kotlin.math.abs(Words.trend(w + (d.plusDays(1) to 76.0)).last().second - Words.trend(w).last().second) < 0.5)
        assertTrue(Words.rate(w)!! in 0.2..0.36 && Words.rate(w.take(5)) == null)
        assertTrue(Words.goal(w, 78.0)!!.contains(" bis ") && Words.goal(w, 73.2)!!.startsWith("Ziel erreicht") && Words.goal(w, 60.0) == "Noch 12,9 kg bis zum Ziel" || Words.goal(w, 60.0)!!.startsWith("Noch "))
        val r = Routine("Gym", java.time.LocalTime.of(17, 0), Kind.TRAINING, List(7) { true })
        val h = Words.history(r, listOf(e(3, "Gym (17:00)", Kind.TRAINING), e(1, "Ausgelassen: Gym (17:00)", Kind.NOTIZ)), d)
        assertEquals(listOf(true, false, null), h.map { it.second })
        assertTrue(Words.history(r, emptyList(), d).isEmpty())
        // nachtragen: nur geplante, offene Tage der letzten Woche
        val l = listOf(e(1, "Gym (17:00)", Kind.TRAINING), e(2, "Ausgelassen: Gym (17:00)", Kind.NOTIZ))
        assertEquals(listOf(3L, 4L, 5L, 6L, 7L).map { d.minusDays(it) }, Words.missed(r, l, d))
        assertTrue(Words.missed(r.copy(days = List(7) { false }), l, d).isEmpty())
        val so = LocalDate.of(2027, 1, 10)
        fun done(n: Int) = (0 until n).map { Entry(so.minusDays(it.toLong()), "17:00", Kind.TRAINING, "Gym (17:00)") }
        assertEquals(listOf("diese Woche 5 von 7", "Woche geschafft"), listOf(5, 6).map { Words.week(r, done(it), so) })
        val lifts = listOf(e(9, "Bankdrücken 80 kg 3x5", Kind.TRAINING), e(2, "Bankdrücken 82,5 kg 3x5", Kind.TRAINING), e(2, "Legday 60 min", Kind.TRAINING))
        assertEquals(listOf("Bankdrücken 82,5 kg 3x5", "Bankdrücken 80 kg 3x5"), Words.same(lifts, e(0, "Bankdrücken 85 kg 3x4", Kind.TRAINING)).map { it.text })
    }

    /** WCAG: Text mindestens 4,5 zu 1, in beiden Farbwelten */
    @Test fun contrast_is_enough() {
        for (mode in 0..1) {
            val seen = mutableListOf<Triple<String, androidx.compose.ui.graphics.Color, androidx.compose.ui.graphics.Color>>()
            if (mode == 0) ui.setContent { Look(theme.value) { seen.clear(); seen += listOf(Triple("Text", Weiss, Raum), Triple("leise", Leise, Raum), Triple("leise im Blatt", Leise, Hoch), Triple("leise im Feld", Leise, Feld), Triple("Akzent", Glut, Raum), Triple("auf Akzent", Dunkel, Glut), Triple("Rot", Rot, Raum), Triple("Rot im Blatt", Rot, Hoch), Triple("Feld", Weiss, Feld)); all = seen.toList() } }
            theme.value = mode
            ui.waitForIdle()
            for ((n, a, b) in all) { val (x, y) = listOf(a, b).map { it.luminance() + 0.05f }.sortedDescending(); assertTrue("$mode $n ${x / y}", x / y >= 4.5f) }
        }
    }
    private val theme = androidx.compose.runtime.mutableStateOf(0)
    private var all = listOf<Triple<String, androidx.compose.ui.graphics.Color, androidx.compose.ui.graphics.Color>>()

    @Test fun late_ticks_count_at_once() {
        Store.connect(c, seven); Store.stand(c, 1, stand())
        val r = Store.model.value.routines.first { it.text == "Clip posten" }
        val x = Words.missed(r, Store.model.value.log, d).first()
        send(Ops.late(r, x))
        assertTrue(x !in Words.missed(r, Store.model.value.log, d))
        show("nachtragen", tab = 3, panel = Panel.OfRoutine(r))
    }

    @Test fun reminders_follow_the_plan() {
        Store.connect(c, seven)
        Store.stand(c, 1, stand())
        val am = shadowOf(c.getSystemService(android.app.AlarmManager::class.java))
        val p = c.getSharedPreferences("wecker", 0)
        val keys = { Remind.plan(c); p.getStringSet("keys", emptySet())!!.filter { !it.startsWith("n|") }.toSet() }
        assertEquals(emptySet<String>(), keys())
        Store.set(c, Settings(remind = true))
        val one = keys()
        assertTrue("$one", one.any { it.startsWith("r|${d.plusDays(1)}T15:00") })
        assertEquals(one.size + 1, am.scheduledAlarms.size)
        send(Ops.tick(Store.model.value.items.first { it.day == d.plusDays(1) && it.from == "routine" }, true))
        assertEquals(one.size - 1, keys().size)
        Store.set(c, Settings(remind = true, morning = true, evening = true))
        assertTrue(keys().any { it.startsWith("m|") } && keys().any { it.startsWith("a|") })
        // Pause: nichts bis einschließlich übermorgen
        Store.set(c, Settings(remind = true, morning = true, evening = true, pause = d.plusDays(8)))
        assertEquals(emptySet<String>(), keys())
        Store.set(c, Settings(remind = true))
        shadowOf(c as android.app.Application).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val gym = Store.model.value.items.first { it.text.startsWith("Gym") }
        val nm = shadowOf(c.getSystemService(android.app.NotificationManager::class.java))
        Remind.show(c, "r|${d}T17:00")
        val n = nm.allNotifications.single()
        assertEquals("Gym: Oberkörper", n.extras.getString("android.title"))
        // auf dem Sperrbildschirm steht nichts Privates
        assertEquals("Basalt", n.publicVersion.extras.getString("android.title"))
        androidx.work.testing.WorkManagerTestInitHelper.initializeTestWorkManager(c)
        Remind.done(c, "r|${d}T17:00", false)
        assertTrue(Store.model.value.items.first { it.key == gym.key }.done && nm.allNotifications.isEmpty())
        Remind.show(c, "m|$d"); assertTrue(nm.allNotifications.single().extras.getString("android.title")!!.startsWith("Heute stehen"))
    }

    @Test fun the_clock_ends_in_a_log() {
        Store.connect(c, seven)
        Store.clock(c, Clock(Instant.now().minusSeconds(62 * 60), Kind.LERNEN, "Mathe"))
        assertNotNull(Store.stop(c))
        assertEquals("Mathe 1 h 2 min", Store.model.value.log.last().text)
        assertNull(Store.model.value.clock); assertNull(Store.stop(c))
        Store.clock(c, Clock(Instant.now(), Kind.TRAINING, "")); assertNull(Store.stop(c))
    }

    private fun show(name: String, m: Model = Store.model.value, tab: Int = 0, panel: Panel? = null, settings: Boolean = false, a: Actions = Actions(), theme: Int = 0, font: Float = 1f) {
        ui.setContent {
            val den = androidx.compose.ui.platform.LocalDensity.current
            androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalDensity provides androidx.compose.ui.unit.Density(den.density, font)) { Look(theme) { Screen(m, a, now, tab, panel, settings) } }
        }
        ui.waitForIdle()
        picture(name)
    }
    private fun full(): Model { Store.connect(c, seven); Store.stand(c, 1, stand()); return Store.model.value }

    private val notes = listOf(
        Note("03 Bereiche/Boot & Verein.md", "Boot & Verein", 1_798_000_000, "# Boot & Verein\n> [!info] Alles rund ums Boot\n\nTraining ist **mittwochs**, Ansprechpartner steht in [[Verein|der Vereinsnotiz]]. Mehr unter [Pegel](https://example.org/pegel) und [[Unbekannt]].\n\n## Offen\n- [ ] Trockenanzug flicken\n- [x] Helm kaufen\n  - `Größe M`\n\n| Fluss | Stufe |\n|---|---|\n| Fluss | II |\n\n---\n1. Erst *einpaddeln*\n2. Dann Rolle"),
        Note("Verein.md", "Boot & Verein", 1_798_700_000, "Helmliste und Termine\n- [ ] Trockenanzug flicken"), Note("04 Wissen/Blende.md", "Studio", 1_798_600_000, "Offene Blende macht den Hintergrund weich."))

    @Test fun notes_read_well() {
        assertEquals("hqphoxltt-ll", blocks(notes[0].text).joinToString("") { "${it.kind}" })
        assertEquals("Training ist mittwochs, in der Vereinsnotiz, Pegel, x y", plain("Training ist **mittwochs**, in [[Verein|der Vereinsnotiz]], [Pegel](https://a.de), `x` *y*"))
        assertEquals("a*b*c 3 * 4 snake_case", plain("a*b*c 3 * 4 snake_case"))
        assertEquals("Wichtiger Hinweis", plain("==Wichtiger Hinweis=="))
        assertEquals("cc", blocks("~~~kt\n# kein Titel\n```nested\n~~~").joinToString("") { "${it.kind}" })
        // Unicode-Kleinschreibung (İ -> i + Combining Dot) darf bei der Fundstelle nicht abstürzen
        val unicodeNote = Note("Unicode.md", "Studio", 1_798_600_000, "\u0130".repeat(80) + " Treffer")
        assertEquals(listOf("Unicode"), Notes.find(listOf(unicodeNote), "treffer").map { it.first.title })
        assertEquals(listOf("Verein", "Boot & Verein"), Notes.find(notes, "verein").map { it.first.title }.sorted().reversed())
        assertEquals(listOf("Blende"), Notes.find(notes, "hintergrund WEICH").map { it.first.title })
        assertTrue(Notes.find(notes, "gibtsnicht").isEmpty() && Notes.find(notes, " ").isEmpty())
        Notes.save(c, org.json.JSONArray(notes.map { JSONObject().put("p", it.path).put("b", it.area).put("m", it.at).put("t", it.text) }).toString())
        Notes.all.value = emptyList(); Notes.load(c)
        assertEquals(notes, Notes.all.value)
        // am PC abgeschaltet: auch hier weg
        Notes.save(c, "[]"); Notes.load(c)
        assertTrue(Notes.all.value.isEmpty() && !File(c.filesDir, "notizen.json").exists())
    }
    @Test fun page_notes() { full(); ui.setContent { Look { Screen(Store.model.value, Actions(), now, 4, notes = notes) } }; ui.waitForIdle(); picture("notizen") }
    @Test fun page_reader() {
        full(); var sent: JSONObject? = null
        ui.setContent { Look { Screen(Store.model.value.copy(tasks = listOf(Task("Boot", "03 Bereiche/Boot & Verein.md", "Trockenanzug flicken", null, "Trockenanzug flicken"))), Actions(send = { sent = it; "x" }), now, 4, notes = notes, reading = notes[0].path) } }
        ui.waitForIdle(); picture("lesen")
        ui.onNodeWithContentDescription("Trockenanzug flicken").performClick()
        ui.runOnIdle { assertEquals("Trockenanzug flicken", sent!!.getString("aufgabe")) }
    }
    @Test fun notes_wikilinks_backlinks_and_tag_filtering() {
        val sample = listOf(
            Note("a/Kajakguide.md", "Boot", 1_798_000_000, "Siehe [[b/Plan]] und [[Verein|Club]] #sport/kajak #outdoor\n```\n[[Ignored]] #ignored\n```"),
            Note("a/Plan.md", "Boot", 1_798_050_000, "Anderer Plan"),
            Note("b/Plan.md", "Studio", 1_798_100_000, "Verweist auf [[a/Kajakguide#Intro]] #foto"),
            Note("Verein.md", "Boot", 1_798_200_000, "Termine #sport/verein #123 `code #nope [[nope]]`"),
        )
        assertEquals("b/Plan.md", Notes.resolve(sample, "b/Plan")?.path)
        assertNull(Notes.resolve(sample, "c/Plan"))
        assertEquals("Verein.md", Notes.resolve(sample, "Verein|Club")?.path)
        assertEquals(listOf("b/Plan", "Verein"), Notes.wikilinks(sample[0].text))
        assertEquals(listOf("a/Kajakguide.md"), Notes.backlinks(sample, sample[3]).map { it.path })
        assertEquals(listOf("a/Kajakguide.md"), Notes.backlinks(sample, sample[2]).map { it.path })
        assertEquals(listOf("sport/kajak", "outdoor"), Notes.tags(sample[0].text))
        assertEquals(listOf("sport/verein"), Notes.tags(sample[3].text))
        assertEquals(listOf("sport" to 2, "foto" to 1, "outdoor" to 1, "sport/kajak" to 1, "sport/verein" to 1), Notes.allTags(sample))
        assertEquals(listOf("a/Kajakguide.md", "Verein.md"), Notes.filterByTag(sample, "#sport").map { it.path })
        assertEquals(listOf("a/Kajakguide.md"), Notes.filterByTag(sample, "sport/kajak").map { it.path })

        // UI: Backlinks erscheinen am Ende der Notiz und navigieren beim Tippen
        full()
        ui.setContent { Look { Screen(Store.model.value, Actions(), now, 4, notes = sample, reading = "Verein.md") } }
        ui.waitForIdle()
        ui.onNodeWithText("Erwähnt in · 1").assertExists()
        val guideNodes = ui.onAllNodesWithText("Kajakguide")
        guideNodes[guideNodes.fetchSemanticsNodes().lastIndex].performClick()
        ui.waitForIdle()
        ui.onNodeWithText("#outdoor").assertExists()

        // UI: Tag-Chip im Reader springt zurück in die gefilterte Notizliste
        ui.onNodeWithText("#outdoor").performClick()
        ui.waitForIdle()
        ui.onNodeWithText("#outdoor  ×").assertExists()
        ui.onNodeWithText("Kajakguide").assertExists()
        assertTrue(ui.onAllNodesWithText("Verein").fetchSemanticsNodes().isEmpty())
    }
    @Test fun lifts_from_text() {
        fun e(k: Long, t: String) = Entry(d.minusDays(k), "18:00", Kind.TRAINING, t)
        val log = listOf(e(9, "Bankdrücken 80 kg 3x5"), e(5, "Kreuzheben: 120kg 5x3"), e(2, "bankdrücken 82,5 kg 3x5"), e(1, "Legday 60 min"), e(1, "72 kg"), Entry(d, "1", Kind.NOTIZ, "Koffer 20 kg"))
        val l = Words.lifts(log)
        assertEquals(listOf("Bankdrücken", "Kreuzheben"), l.map { it.first })
        assertEquals(listOf(80.0 to "3x5", 82.5 to "3x5"), l[0].second.map { it.kg to it.rest })
        assertEquals(listOf("80 kg", "82,5 kg", "81,25 kg"), listOf(80.0, 82.5, 81.25).map(Words::weight))
        show("uebung", full().copy(log = log), 3, Panel.OfLift(l[0].first, l[0].second))
    }
    @Test fun new_tasks_find_their_note() {
        Store.connect(c, seven); Store.stand(c, 1, stand())
        send(Ops.taskIn("Verein.md", "Paddel leihen", d.plusDays(1)))
        val t = Store.model.value.tasks.first { it.short == "Paddel leihen" }
        assertEquals(listOf("Boot & Verein", d.plusDays(1)), listOf(t.area, t.day))
        send(Ops.rename(Store.model.value.tasks.first { it.text == "Reifen bestellen" }, "Winterreifen bestellen"))
        assertTrue(Store.model.value.tasks.any { it.text == "Winterreifen bestellen" } && Store.model.value.tasks.none { it.text == "Reifen bestellen" })
        send(Ops.note("Idee Rampe", "")); send(Ops.append("Verein.md", "Text"))
        assertEquals(4, Store.model.value.waiting)
    }
    @Test fun sheet_new_note() { show("neue-notiz", full(), 0, Panel.NewNote()) }
    @Test fun sheet_item() { show("eintrag", full(), 0, Panel.OfItem(Store.model.value.items.first { it.text.startsWith("Gym") })) }

    @Test fun page_today() {
        full(); send(Ops.log("Mathe gelernt, 45 min Integrale", null))
        var sent: JSONObject? = null
        show("heute", a = Actions(send = { sent = it; "x" }))
        ui.onNodeWithText("Erledigt").performClick()
        ui.runOnIdle { assertEquals("Gym: Oberkörper", sent!!.getString("text")) }
        ui.onNodeWithText("Zurück").assertExists()
        picture("zurueck")
        ui.onNodeWithContentDescription("Loggen").performClick(); ui.waitForIdle()
        ui.onNodeWithContentDescription("Was hast du gemacht?").performTextInput("gestern um 18:00 Legday 60 min"); ui.waitForIdle()
        picture("loggen")
        ui.onAllNodesWithText("Loggen")[0].performClick()
        ui.runOnIdle { assertTrue(sent.toString(), sent!!.getString("text") == "Legday 60 min" && Instant.parse(sent!!.getString("erstellt")) < Instant.now()) }
    }
    @Test fun page_tasks() { full(); show("aufgaben", tab = 1) }
    @Test fun page_log() { full(); show("log", tab = 2) }
    @Test fun page_week() { full(); show("woche", tab = 3) }
    @Test fun page_week_end() {
        full(); ui.setContent { Look { Screen(Store.model.value, Actions(), now, 3) } }
        ui.onNodeWithText("Alle Fristen").performScrollTo(); ui.waitForIdle(); picture("woche2")
    }
    @Test fun page_light() { full(); show("hell", theme = 1) }
    @Test fun page_light_week() { full(); show("hell-woche", tab = 3, theme = 1) }
    @Test fun page_huge_font() { full(); show("schrift200", font = 2f) }
    @Test fun page_huge_font_tasks() { full(); show("schrift200-aufgaben", tab = 1, font = 2f) }
    @Test fun sheet_task() { show("aufgabe", full(), 1, Panel.OfTask(Store.model.value.tasks[0])) }
    @Test fun sheet_new_task() { show("neue-aufgabe", full(), 1, Panel.Log(Kind.AUFGABE)) }
    @Test fun sheet_weight() { show("gewicht", full(), 0, Panel.Log(Kind.GEWICHT)) }
    @Test fun sheet_edit() { show("aendern", full(), 2, Panel.Edit(Store.model.value.log[0])) }
    @Test fun sheet_font() { show("loggen200", full(), 0, Panel.Log(), font = 2f) }
    @Test fun page_clock() { show("uhr", full().copy(clock = Clock(now.atZone(java.time.ZoneId.systemDefault()).toInstant().minusSeconds(47 * 60), Kind.LERNEN, "Mathe"))) }
    @Test fun page_settings() {
        val s = Settings(remind = true, morning = true)
        show("einstellungen", full().copy(set = s, update = 9), settings = true, a = Actions(health = { listOf(Check("Benachrichtigungen", true, "Ohne Erlaubnis bleibt alles still"), Check("Akku", false, "Die App darf nicht auf „Eingeschränkt“ stehen") {}) }))
    }
    @Test fun page_settings_end() {
        full(); ui.setContent { Look { Screen(Store.model.value, Actions(), now, 0, null, true) } }
        ui.onNodeWithText("Vom PC trennen").performScrollTo(); ui.waitForIdle(); picture("einstellungen2")
    }
    @Test fun page_empty() { show("leer", Model(linked = true, stand = Instant.now())) }
    @Test fun page_first_start() { show("erster-start", Model(linked = true)) }
    @Test fun page_trouble() { show("probleme", Model(linked = true, error = Sync.OFFLINE, waiting = 2, stand = Instant.now().minus(5, ChronoUnit.HOURS), stuck = listOf(Stuck("x", "Gewicht", "Zum Gewicht fehlt die Zahl, zum Beispiel „72,8 kg“.")))) }

    @Test fun connect_page() {
        var got = ""
        ui.setContent { Look { Screen(Model(), Actions(connect = { got = it; false })) } }
        picture("verbinden")
        ui.onNodeWithContentDescription("Oder den Link hier einfügen").performTextInput("quatsch")
        ui.onNodeWithText("Verbinden").performClick()
        ui.onNodeWithText("Das ist kein Link aus Basalt.").assertExists()
        assertEquals("quatsch", got)
    }

    @Test fun widget() {
        val m = full()
        fun draw(name: String, v: View, w: Int, h: Int) {
            v.measure(View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.EXACTLY))
            v.layout(0, 0, w, h)
            val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            v.draw(android.graphics.Canvas(b))
            File("build/bilder").mkdirs()
            File("build/bilder/$name.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
        val box = android.appwidget.AppWidgetHostView(c)
        val big = DayWidget.large(c, m, now).apply(c, box)
        box.addView(big)
        draw("widget", big, 900, 700)
        // die Liste ist wirklich gefüllt: sonst stünde dort fälschlich „Alles erledigt“
        val list = big.findViewById<android.widget.ListView>(R.id.liste)
        assertEquals(m.today(d).count { it.open }, list.adapter.count)
        assertTrue(list.childCount >= 4 && list.visibility == View.VISIBLE)
        draw("widget-schnell", QuickWidget.views(c).apply(c, android.widget.FrameLayout(c)), 900, 180)
        draw("widget-klein", DayWidget.small(c, m, now).apply(c, box), 700, 190)
        draw("widget-zeile", DayWidget.row(c, m, m.today(d)[0], d).apply(c, box), 800, 110)
        draw("widget-leer", DayWidget.large(c, Model(linked = true), now).apply(c, box), 900, 500)
        // alle Größen auf einmal muss Android auch annehmen
        assertNotNull(DayWidget.views(c, m, now))
    }

    /** Mit laufender Zwischenstation (Zugang aus Schlüssel [7; 32]): HANDY_RELAY=http://127.0.0.1:8799 */
    @Test fun relay() {
        val base = System.getenv("HANDY_RELAY")
        assumeNotNull(base)
        val l = Link(base!!, ByteArray(32) { 7 })
        l.call("POST", "/v1/ops", JSONObject("""{"items":[{"id":"kt-1","blob":"${l.seal("op:kt-1", "{}")}"}]}"""))
        assertTrue(l.call("GET", "/v1/ops")!!.getJSONArray("items").objects().any { it.getString("id") == "kt-1" && l.open("op:kt-1", it.getString("blob")) == "{}" })
        l.call("POST", "/v1/ops/done", JSONObject("""{"ids":["kt-1"]}"""))
        val nr = l.call("PUT", "/v1/state", JSONObject().put("blob", l.seal("stand", stand().toString())))!!.getLong("nr")
        assertNull(l.call("GET", "/v1/state?nr=$nr"))
        assertEquals(1, JSONObject(l.open("stand", l.call("GET", "/v1/state?nr=0")!!.getString("blob"))).getInt("v"))
        assertTrue(runCatching { Link(base, ByteArray(32)).call("GET", "/v1/ops") }.exceptionOrNull()!!.message!!.contains("gilt nicht mehr"))
    }

    /** Ganze Strecke mit echtem Helfer am PC: HANDY_LINK enthält den Link aus Basalt, die Notizen dort haben eine Routine „Gym: Legday“ um 23:59 */
    @Test fun whole_way() {
        val t = System.getenv("HANDY_LINK")
        assumeNotNull(t)
        fun until(what: String, ok: (Model) -> Boolean) {
            for (i in 0..50) { assertTrue(Store.model.value.error, Sync.run(c)); if (ok(Store.model.value)) return; Thread.sleep(1000) }
            throw AssertionError("$what: ${Store.model.value}")
        }
        androidx.work.testing.WorkManagerTestInitHelper.initializeTestWorkManager(c)
        Store.connect(c, Link.parse(t!!)!!)
        until("erster Stand") { m -> m.items.any { it.text == "Gym: Legday" && it.day == d && !it.done } }
        send(Ops.log("72,8 kg", null))
        send(Ops.log("2h gepaddelt", Kind.IDEE))
        send(Ops.tick(Store.model.value.today(d).first { it.text == "Gym: Legday" }, true))
        send(Ops.task("Reifen holen", d.plusDays(3)))
        send(Ops.move(Store.model.value.tasks.first { it.text == "Helm flicken" }, d))
        assertEquals(5, Store.model.value.waiting)
        until("eingetragen") { it.waiting == 0 }
        val m = Store.model.value
        assertTrue(m.toString(), m.today(d).first { it.text == "Gym: Legday" }.done && m.weight.last().second == 72.8 && m.log.any { it.kind == Kind.IDEE && it.text == "2h gepaddelt" })
        assertEquals(setOf(d.plusDays(3) to "Reifen holen", d to "Helm flicken"), m.tasks.map { it.day to it.short }.toSet())
        // am Handy vorausgesagt wie am PC geschrieben: danach geht es ohne Umweg weiter
        send(Ops.move(m.tasks.first { it.short == "Helm flicken" }, null)); send(Ops.tick(m.tasks.first { it.short == "Reifen holen" }, true))
        send(Ops.edit(m.log.first { it.text == "72,8 kg" }, "73,0 kg", Kind.GEWICHT, "06:10")); send(Ops.delete(m.log.first { it.kind == Kind.IDEE }))
        until("korrigiert") { it.waiting == 0 }
        val n = Store.model.value
        // freigegebene Notizen kommen an, das Vertrauliche nicht; Ergänztes kommt als neue Fassung zurück
        assertEquals(listOf("Boot", "Boote"), Notes.all.value.map { it.title }.sorted())
        send(Ops.append("Boot.md", "Ergänzt am Handy")); send(Ops.taskIn("Boot.md", "Spritzdecke nähen", d)); send(Ops.note("Vom Handy", "Hallo"))
        until("ergänzt") { it.waiting == 0 && Notes.all.value.any { x -> "Ergänzt am Handy" in x.text && "- [ ] " in x.text } }
        assertTrue(Store.model.value.tasks.any { it.short == "Spritzdecke nähen" && it.day == d && it.note == "Boot.md" })
        assertTrue(n.toString(), n.tasks.map { it.text } == listOf("Helm flicken") && n.weight.last().second == 73.0 && n.log.none { it.kind == Kind.IDEE })
    }
}
