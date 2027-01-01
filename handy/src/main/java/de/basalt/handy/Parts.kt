package de.basalt.handy

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.clickable
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt

// Vier Textgrößen (28, 17, 15, 13), ein Akzent, Rot nur für wirklich verpasste Fristen
class Tone(val dark: Boolean, val ground: Long, val sheet: Long, val field: Long, val text: Long, val soft: Long, val ember: Long, val on: Long, val red: Long)
private val Nacht = Tone(true, 0xFF05060B, 0xFF12151F, 0xFF1C2130, 0xFFE9ECF5, 0xFF949BB1, 0xFFFFB46B, 0xFF1A0F04, 0xFFF08A7B)
private val Tag = Tone(false, 0xFFF7F8FB, 0xFFFFFFFF, 0xFFE7EAF1, 0xFF171B26, 0xFF596074, 0xFF9A4F06, 0xFFFFFFFF, 0xFFB3382A)
private var tone by mutableStateOf(Nacht)
val Raum get() = Color(tone.ground)
val Hoch get() = Color(tone.sheet)
val Feld get() = Color(tone.field)
val Weiss get() = Color(tone.text)
val Leise get() = Color(tone.soft)
val Glut get() = Color(tone.ember)
val Dunkel get() = Color(tone.on)
val Rot get() = Color(tone.red)
/** Farbe einer Art; auf hellem Grund dunkler, damit man sie sieht */
fun Kind?.tint(): Color = if (this == null) Leise else Color(color).let { if (tone.dark) it else lerp(it, Color.Black, 0.45f) }
private val Zeichen = FontFamily(Font(R.font.phosphor))

object Ico {
    const val SUN = "\uE472"; const val LIST = "\uEADC"; const val BOOK = "\uE34E"; const val CHART = "\uE150"; const val GEAR = "\uE272"; const val TIMER = "\uE492"
    const val STOP = "\uE46C"; const val TRASH = "\uE4A6"; const val PENCIL = "\uE3B4"; const val RIGHT = "\uE06C"; const val DOWN = "\uE136"; const val UP = "\uE13C"; const val NEXT = "\uE13A"
    const val FIND = "\uE30C"; const val DATE = "\uE10A"; const val MINUS = "\uE32A"; const val PLUS = "\uE3D4"; const val AGAIN = "\uE3F6"; const val CHECK = "\uE182"; const val X = "\uE4F6"
    const val SKIP = "\uE5A6"; const val BACK = "\uE058"; const val SEND = "\uE396"; const val CLOUD = "\uE1AE"; const val NOTE = "\uE23A"
}

/** mode: 0 dunkel, 1 hell, 2 wie das Handy */
@Composable
fun Look(mode: Int = 0, content: @Composable () -> Unit) {
    val dark = mode == 0 || (mode == 2 && isSystemInDarkTheme())
    tone = if (dark) Nacht else Tag
    val scheme = (if (dark) darkColorScheme() else lightColorScheme()).copy(primary = Glut, onPrimary = Dunkel, secondaryContainer = Feld, background = Raum, surface = Raum, surfaceContainerHigh = Hoch, surfaceContainerHighest = Feld, surfaceContainer = Hoch, onSurface = Weiss, onSurfaceVariant = Leise, outline = Feld, outlineVariant = Feld)
    MaterialTheme(scheme) { CompositionLocalProvider(LocalTextStyle provides TextStyle(Weiss, 17.sp, letterSpacing = 0.sp, lineHeight = 23.sp), content = content) }
}

@Composable
fun Sign(s: String, color: Color = Leise, size: TextUnit = 20.sp, m: Modifier = Modifier) = Text(s, m.clearAndSetSemantics { }, color, fontSize = size, fontFamily = Zeichen, lineHeight = size)

@Composable
fun Small(t: String, m: Modifier = Modifier, color: Color = Leise) = Text(t, m, color, fontSize = 15.sp, lineHeight = 20.sp)

@Composable
fun Title(t: String, m: Modifier = Modifier) = Text(t, m.semantics { heading() }, Weiss, fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold)

/** Überschrift eines Abschnitts, auf Wunsch mit einem Knopf rechts */
@Composable
fun Head(t: String, act: String? = null, on: () -> Unit = {}) = Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 20.dp).heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
    Text(t, Modifier.weight(1f).semantics { heading() }, Leise, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
    if (act != null) Soft(act, on)
}

@Composable
fun Soft(t: String, on: () -> Unit) = Box(Modifier.heightIn(min = 48.dp).clip(CircleShape).clickable(role = Role.Button, onClick = on).padding(horizontal = 12.dp), Alignment.Center) { Text(t, color = Glut, fontSize = 15.sp, fontWeight = FontWeight.Medium) }

@Composable
fun Big(t: String, m: Modifier = Modifier, strong: Boolean = true, on: () -> Unit) = Box(m.heightIn(min = 48.dp).clip(CircleShape).background(if (strong) Glut else Feld).clickable(role = Role.Button, onClick = on).padding(horizontal = 22.dp, vertical = 10.dp), Alignment.Center) { Text(t, color = if (strong) Dunkel else Weiss, fontSize = 17.sp, fontWeight = FontWeight.SemiBold) }

@Composable
fun Round(sign: String, name: String, m: Modifier = Modifier, color: Color = Leise, ground: Color = Color.Transparent, on: () -> Unit) = Box(m.size(48.dp).clip(CircleShape).background(ground).clickable(role = Role.Button, onClick = on).semantics { contentDescription = name }, Alignment.Center) { Sign(sign, color, 22.sp) }

@Composable
fun Chip(t: String, on: Boolean = false, sign: String? = null, tone: Color = Leise, act: () -> Unit) = Row(Modifier.heightIn(min = 48.dp).clip(CircleShape).background(if (on) Glut else Feld).selectable(on, role = Role.RadioButton, onClick = act).padding(horizontal = 14.dp, vertical = 8.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
    if (sign != null) Sign(sign, if (on) Dunkel else tone, 17.sp)
    Text(t, color = if (on) Dunkel else Weiss, fontSize = 15.sp, lineHeight = 20.sp)
}

@Composable
fun Chips(content: @Composable () -> Unit) = FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }

/** Dieselben Knöpfe in einer Zeile zum Wischen: spart Höhe, wenn die Tastatur offen ist */
@Composable
fun Strip(content: @Composable () -> Unit) = Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) { content() }

/** Was ein Wisch nach rechts oder links tut; dasselbe steht für TalkBack als Aktion bereit */
class Swipe(val name: String, val sign: String, val act: () -> Unit)

/** Eine Zeile: Haken, Text, darunter Leises, rechts die Zeit. Mehr Gestaltung brauchen Listen nicht. */
@Composable
fun Line(text: String, m: Modifier = Modifier, sub: String? = null, right: String = "", rightColor: Color = Leise, checked: Boolean? = null, dim: Boolean = false, strike: Boolean = false, dot: Color? = null, onCheck: (Boolean) -> Unit = {}, toRight: Swipe? = null, toLeft: Swipe? = null, tail: @Composable () -> Unit = {}, ground: Color = Raum, onLong: (() -> Unit)? = null, onClick: (() -> Unit)? = null) {
    val tap = LocalHapticFeedback.current
    val x = remember { Animatable(0f) }
    var far by remember { mutableFloatStateOf(0f) }
    val scope = rememberCoroutineScope()
    val (r, l) = rememberUpdatedState(toRight).value to rememberUpdatedState(toLeft).value
    val drag = rememberDraggableState { d ->
        far = (far + d).coerceIn(if (l != null) -420f else 0f, if (r != null) 420f else 0f)
        scope.launch { x.snapTo(far) }
    }
    Box(m.fillMaxWidth()) {
        if (x.value != 0f) Row(Modifier.matchParentSize().padding(horizontal = 24.dp), if (x.value > 0) Arrangement.Start else Arrangement.End, Alignment.CenterVertically) {
            (if (x.value > 0) r else l)?.let { Sign(it.sign, if (abs(x.value) > 200) Glut else Leise); Small(it.name, Modifier.padding(start = 8.dp), if (abs(x.value) > 200) Glut else Leise) }
        }
        Row(
            Modifier.offset { IntOffset(x.value.roundToInt(), 0) }.background(ground).fillMaxWidth().heightIn(min = 56.dp)
                .draggable(drag, Orientation.Horizontal, enabled = r != null || l != null, onDragStopped = {
                    val done = if (far > 200) r else if (far < -200) l else null
                    far = 0f
                    if (done != null) tap.performHapticFeedback(HapticFeedbackType.Confirm)
                    x.animateTo(0f)
                    done?.act?.invoke()
                })
                .then(if (onClick != null) Modifier.combinedClickable(onClickLabel = "Mehr", onLongClickLabel = if (onLong != null) "Auswählen" else null, onLongClick = onLong, onClick = onClick) else Modifier)
                .semantics(mergeDescendants = checked == null) { customActions = listOfNotNull(toRight, toLeft).map { s -> CustomAccessibilityAction(s.name) { s.act(); true } } }
                .padding(start = if (checked != null) 8.dp else 20.dp, end = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (checked != null) Tick(checked, text, onCheck) else if (dot != null) Box(Modifier.padding(end = 14.dp).size(8.dp).clip(CircleShape).background(dot))
            Column(Modifier.weight(1f).padding(vertical = 8.dp, horizontal = if (checked != null) 4.dp else 0.dp)) {
                Text(text, color = if (dim) Leise else Weiss, textDecoration = if (strike) TextDecoration.LineThrough else null)
                if (!sub.isNullOrEmpty()) Small(sub)
            }
            tail()
            if (right.isNotEmpty()) Small(right, Modifier.padding(start = 12.dp), rightColor)
        }
    }
}

/** Runder Haken mit großer Tippfläche */
@Composable
fun Tick(on: Boolean, name: String, set: (Boolean) -> Unit) {
    val tap = LocalHapticFeedback.current
    Box(Modifier.size(48.dp).clip(CircleShape).toggleable(on, role = Role.Checkbox) { tap.performHapticFeedback(if (it) HapticFeedbackType.ToggleOn else HapticFeedbackType.ToggleOff); set(it) }.semantics { contentDescription = name; stateDescription = if (on) "erledigt" else "offen" }, Alignment.Center) {
        Box(Modifier.size(23.dp).clip(CircleShape).background(if (on) Leise else Color.Transparent).border(1.8.dp, Leise, CircleShape), Alignment.Center) { if (on) Sign(Ico.CHECK, Raum, 14.sp) }
    }
}

/** Textfeld ohne Rahmen auf ruhigem Grund */
@Composable
fun Input(text: String, set: (String) -> Unit, hint: String, m: Modifier = Modifier, lines: Int = 1, number: Boolean = false, go: () -> Unit = {}) {
    @Suppress("DEPRECATION") // ponytail: die neue zustandsbasierte Fassung bringt hier nichts
    BasicTextField(text, set, m.semantics { contentDescription = hint }, textStyle = TextStyle(Weiss, 17.sp, lineHeight = 23.sp), cursorBrush = SolidColor(Glut), singleLine = lines == 1, maxLines = lines,
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, keyboardType = if (number) KeyboardType.Decimal else KeyboardType.Text, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { go() })) { inner ->
        Box(Modifier.heightIn(min = 52.dp).clip(RoundedCornerShape(16.dp)).background(Feld).padding(horizontal = 16.dp, vertical = 14.dp), Alignment.CenterStart) {
            if (text.isEmpty()) Text(hint, Modifier.clearAndSetSemantics { }, Leise)
            inner()
        }
    }
}

/** Blatt von unten. Liegt im selben Fenster, damit es sofort da ist. */
@Composable
fun BoxScope.Sheet(open: Boolean, close: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    BackHandler(open, close)
    AnimatedVisibility(open, enter = fadeIn(), exit = fadeOut()) { Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.55f)).clickable(null, null, onClickLabel = "Schließen", onClick = close)) }
    AnimatedVisibility(open, Modifier.align(Alignment.BottomCenter), slideInVertically { it / 3 } + fadeIn(), slideOutVertically { it / 3 } + fadeOut()) {
        Column(Modifier.widthIn(max = 640.dp).fillMaxWidth().clip(RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)).background(Hoch).clickable(null, null) {}.verticalScroll(rememberScrollState()).padding(20.dp), content = content)
    }
}

/** Zeile in einem Blatt */
@Composable
fun Choice(sign: String, t: String, color: Color = Weiss, on: () -> Unit) = Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).clip(RoundedCornerShape(14.dp)).clickable(role = Role.Button, onClick = on).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
    Sign(sign, if (color == Weiss) Leise else color, 21.sp)
    Text(t, Modifier.padding(start = 16.dp), color)
}
