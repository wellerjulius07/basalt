package de.basalt.handy

import android.Manifest
import android.content.Intent
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.SystemClock
import android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS
import android.provider.Settings.EXTRA_APP_PACKAGE
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.LocalDateTime

class MainActivity : ComponentActivity() {
    private var ask by mutableStateOf<Link?>(null)
    private var locked by mutableStateOf(false)
    private var left = 0L
    private var then: Settings? = null
    private val permission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) then?.let(::apply) else {
            say("Erlaube Basalt Benachrichtigungen, dann kann es erinnern.")
            startActivity(Intent(ACTION_APP_NOTIFICATION_SETTINGS).putExtra(EXTRA_APP_PACKAGE, packageName))
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        Store.refresh(this)
        Notes.load(this)
        Draft.from(this)
        locked = Store.model.value.set.lock
        if (savedInstanceState == null) incoming(intent)
        val a = Actions(
            send = { Store.add(this, it).also { soon() } },
            undo = { Store.undo(this, it).also { Sync.changed(this) } },
            drop = { id -> lifecycleScope.launch(Dispatchers.IO) { Sync.drop(applicationContext, id) } },
            retry = { id, op -> lifecycleScope.launch(Dispatchers.IO) { Sync.retry(applicationContext, id, op) } },
            opOf = { id -> Store.opOf(this, id) },
            connect = { t -> Link.parse(t)?.also { ask = it } != null },
            disconnect = { lifecycleScope.launch(Dispatchers.IO) { Sync.disconnect(applicationContext, wipeRelay = true) } },
            set = ::change,
            clock = { Store.clock(this, it); clockChanged() },
            stop = { Store.stop(this).let { id -> clockChanged(); if (id == null) say("Unter einer Minute, nicht geloggt.") else { say("Geloggt"); soon() }; id != null } },
            cancel = { Store.clock(this, null); clockChanged() },
            refresh = { withContext(Dispatchers.IO) { Sync.run(applicationContext); Update.look(applicationContext, true) } },
            pin = { if (!DayWidget.pin(this)) say("Halte den Startbildschirm gedrückt und wähle dort „Widgets“.") },
            update = { say("Lädt die neue Fassung …"); lifecycleScope.launch(Dispatchers.IO) { Update.install(applicationContext)?.let { t -> withContext(Dispatchers.Main) { say(t) } } } },
            health = { Remind.health(this) },
            test = { if (Remind.allowed(this)) { Remind.test(this); say("In einer Minute sollte sich Basalt melden.") } else say("Erst Benachrichtigungen erlauben.") },
        )
        setContent {
            val m by Store.model.collectAsState()
            val notes by Notes.all.collectAsState()
            Look(m.set.theme) {
                var now by remember { mutableStateOf(LocalDateTime.now()) }
                // Uhr für „in 20 Minuten“ und den Tageswechsel
                LaunchedEffect(m.clock) { while (true) { now = LocalDateTime.now(); delay(20_000) } }
                if (locked) Box(Modifier.fillMaxSize().background(Raum), Alignment.Center) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(20.dp)) { Title("Basalt ist gesperrt"); Big("Entsperren", on = ::unlock) }
                } else Screen(m, a, now, notes = notes)
                ask?.let { l -> Ask(l.base.removePrefix("https://"), m.linked, yes = { ask = null; Store.connect(this, l); Sync.regularly(this); Sync.soon(this, true); DayWidget.preview(this) }, no = { ask = null }) }
            }
        }
        // solange die App offen ist, schaut sie regelmäßig nach; wartet etwas auf den PC, öfter, ohne Netz seltener
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.RESUMED) {
                if (Store.model.value.linked) Sync.regularly(this@MainActivity)
                var fails = 0
                while (true) {
                    val ok = withContext(Dispatchers.IO) { Sync.run(applicationContext, false).also { if (it) Update.look(applicationContext) } }
                    fails = if (ok) 0 else (fails + 1).coerceAtMost(4)
                    delay(if (!ok) (8_000L shl fails) + (0..3000).random() else if (Store.model.value.waiting > 0) 3_000 else 15_000)
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        val s = Store.settings(this)
        // kurz weg zählt nicht
        if (s.lock && left > 0 && SystemClock.elapsedRealtime() - left > 2 * 60_000) locked = true
        if (Build.VERSION.SDK_INT >= 33) setRecentsScreenshotEnabled(!s.hide)
        if (locked) unlock()
    }

    override fun onStop() {
        super.onStop()
        left = SystemClock.elapsedRealtime()
        // was sich noch zurücknehmen ließe, geht jetzt hinaus
        if (Store.unsent(this).isNotEmpty()) Sync.soon(this, true)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        incoming(intent)
    }

    private fun incoming(i: Intent) {
        if (i.action != Intent.ACTION_VIEW) return
        ask = Link.parse(i.dataString ?: return)
        if (ask == null) say("Das ist kein gültiger Link aus Basalt.")
    }

    private val proof = BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL
    private fun unlock(done: () -> Unit = { locked = false }) {
        // ohne Sperre am Gerät gibt es nichts zu prüfen, dann soll die App nicht zu bleiben
        if (getSystemService(BiometricManager::class.java).canAuthenticate(proof) != BiometricManager.BIOMETRIC_SUCCESS) { locked = false; return say("Richte erst eine Bildschirmsperre ein.") }
        BiometricPrompt.Builder(this).setTitle("Basalt").setAllowedAuthenticators(proof).build().authenticate(CancellationSignal(), mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = done()
        })
    }

    private fun change(s: Settings) {
        val old = Store.model.value.set
        val rings = { x: Settings -> x.remind || x.morning || x.evening }
        when {
            s.lock != old.lock -> unlock { locked = false; apply(s) }
            rings(s) && !rings(old) && !Remind.allowed(this) && Build.VERSION.SDK_INT >= 33 -> { then = s; permission.launch(Manifest.permission.POST_NOTIFICATIONS) }
            else -> apply(s)
        }
    }
    private fun apply(s: Settings) {
        Store.set(this, s)
        if (Build.VERSION.SDK_INT >= 33) setRecentsScreenshotEnabled(!s.hide)
        Sync.changed(this)
    }

    private fun clockChanged() { Remind.clock(this); Sync.changed(this); Tiles.refresh(this) }
    /** Erst nach der Zeit zum Zurücknehmen senden */
    private fun soon() {
        Sync.soon(this)
        lifecycleScope.launch(Dispatchers.IO) { delay(Store.HOLD + 200); Sync.run(applicationContext, false) }
    }
    private fun say(t: String) = Toast.makeText(this, t, Toast.LENGTH_LONG).show()
}

/** Kleines Feld über allem: Kachel, Widget, Kurzbefehl, Teilen, markierter Text. Zeigt bei gesperrter App nichts Altes. */
class LogActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        Store.refresh(this)
        if (!Store.model.value.linked) {
            startActivity(Intent(this, MainActivity::class.java))
            return finish()
        }
        Draft.from(this)
        val given = when (intent.action) {
            Intent.ACTION_SEND -> listOfNotNull(intent.getStringExtra(Intent.EXTRA_SUBJECT), intent.getStringExtra(Intent.EXTRA_TEXT)).distinct().joinToString(" ")
            Intent.ACTION_PROCESS_TEXT -> intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString() ?: ""
            else -> ""
        }.take(2000)
        val kind = when (val w = intent.action) { "gewicht" -> Kind.GEWICHT; "aufgabe" -> Kind.AUFGABE; else -> Kind.entries.find { "art-${it.id}" == w } }
        val ok = { t: String -> Sync.soon(this, true); Toast.makeText(this, t, Toast.LENGTH_SHORT).show(); finish() }
        setContent {
            val m by Store.model.collectAsState()
            Look(m.set.theme) {
                val shown = if (m.set.lock) m.copy(log = emptyList(), weight = emptyList()) else m
                Box(Modifier.fillMaxSize().imePadding()) {
                    Sheet(true, ::finish) {
                        Box(Modifier.navigationBarsPadding()) {
                            if (intent.action == "uhr") PanelContent(Panel.Start(), shown, LocalDateTime.now(), Actions(clock = { Store.clock(this@LogActivity, it); Remind.clock(this@LogActivity); Tiles.refresh(this@LogActivity); Sync.changed(this@LogActivity) }), { _, _ -> }, {}, { Toast.makeText(this@LogActivity, "Die Uhr läuft", Toast.LENGTH_SHORT).show(); finish() })
                            else Column { LogForm(shown, LocalDateTime.now(), kind, given, null, m.set.lock) { ops, t -> ops.forEach { Store.add(this@LogActivity, it) }; ok(t) } }
                        }
                    }
                }
            }
        }
    }
}
