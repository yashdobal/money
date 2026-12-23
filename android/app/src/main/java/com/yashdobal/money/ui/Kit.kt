package com.yashdobal.money.ui

import android.view.HapticFeedbackConstants
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/* ---------------- icons: the website's drawings (IconPaths.kt) ---------------- */

private val parsed = HashMap<String, List<Pair<androidx.compose.ui.graphics.Path, Boolean>>>()
internal fun pathsOf(name: String) = parsed.getOrPut(name) {
    (ICON_PATHS[name] ?: ICON_PATHS["info"].orEmpty()).map { (d, fill) -> PathParser().parsePathString(d).toPath() to fill }
}

@Composable
fun Icon(name: String, modifier: Modifier = Modifier, size: Dp = 22.dp, color: Color = P.ink, stroke: Float = 1.75f) {
    val paths = remember(name) { pathsOf(name) }
    Canvas(modifier.size(size)) {
        val k = this.size.minDimension / 24f
        scale(k, k, pivot = androidx.compose.ui.geometry.Offset.Zero) {
            for ((p, fill) in paths) drawPath(p, color, style = if (fill) Fill else Stroke(width = stroke, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}

/* ---------------- touch: sink to 98 % on press, spring back, a tick of haptics ---------------- */

fun Modifier.pressable(enabled: Boolean = true, haptic: Int = HapticFeedbackConstants.CLOCK_TICK, role: Role = Role.Button, onClick: () -> Unit): Modifier = composed {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val k by animateFloatAsState(if (pressed) 0.98f else 1f, Springs.press(), label = "press")
    val view = LocalView.current
    this
        .graphicsLayer { scaleX = k; scaleY = k }
        .clickable(source, indication = null, enabled = enabled, role = role) { view.performHapticFeedback(haptic); onClick() }
}

/* ---------------- entrance: each section rises in once, staggered, the first time a page opens ---------------- */

@Composable
fun Rise(i: Int, key: String, content: @Composable () -> Unit) {
    var seen by rememberSaveable(key) { androidx.compose.runtime.mutableStateOf(false) }
    val a = remember { Animatable(if (seen) 1f else 0f) }
    LaunchedEffect(Unit) {
        if (!seen) { kotlinx.coroutines.delay(40L * i); a.animateTo(1f, Springs.move()); seen = true }
    }
    Box(Modifier.graphicsLayer { alpha = a.value.coerceIn(0f, 1f); translationY = (1f - a.value) * 28.dp.toPx() }) { content() }
}

/* ---------------- amounts ---------------- */

/** An amount in the serif ("₹12,120"): the ₹ and sign small in the sans (the serif has no ₹), the digits big. */
@Composable
fun SerifAmount(text: String, style: TextStyle, color: Color = P.ink, modifier: Modifier = Modifier) {
    val head = text.takeWhile { !it.isDigit() }
    val digits = text.drop(head.length)
    val small: TextUnit = (style.fontSize.value * 0.46f).sp
    Text(buildAnnotatedString {
        withStyle(SpanStyle(fontFamily = Sans, fontWeight = FontWeight(600), fontSize = small, baselineShift = androidx.compose.ui.text.style.BaselineShift(0.62f))) { append(head) }
        if (head.isNotEmpty()) withStyle(SpanStyle(fontSize = small * 0.3f)) { append(" ") }
        append(digits)
    }, style = style, color = color, modifier = modifier, maxLines = 1)
}

/** A whole-rupee amount that rolls to its new value (Indian grouping, as the engine writes it). */
@Composable
fun RollingAmount(value: Double, style: TextStyle, color: Color = P.ink, modifier: Modifier = Modifier) {
    val a = remember { Animatable(0f) }
    LaunchedEffect(value) { a.animateTo(value.toFloat(), Springs.roll()) }
    SerifAmount(rupees(a.value.toDouble()), style, color, modifier)
}

/** ₹1,23,456 (the engine's own format, for figures that animate on the phone). */
fun rupees(v: Double): String {
    val n = Math.round(kotlin.math.abs(v))
    val s = n.toString()
    val grouped = if (s.length <= 3) s else {
        val head = s.dropLast(3); val tail = s.takeLast(3)
        head.reversed().chunked(2).joinToString(",").reversed() + "," + tail
    }
    return (if (v < -0.5) "−₹" else "₹") + grouped
}

/* ---------------- panels and rows ---------------- */

val Round = RoundedCornerShape(18.dp)

/** A titled section: the title on the page, the rows inside a 1px outline (no shadow). */
@Composable
fun Panel(title: String?, modifier: Modifier = Modifier, trailing: (@Composable () -> Unit)? = null, content: @Composable () -> Unit) {
    Column(modifier.fillMaxWidth()) {
        if (title != null) {
            Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, bottom = S.s), verticalAlignment = Alignment.CenterVertically) {
                Text(title, style = Type.heading, color = P.ink, modifier = Modifier.weight(1f))
                trailing?.invoke()
            }
        }
        Column(Modifier.fillMaxWidth().clip(Round).background(P.sheet).border(1.dp, P.line, Round)) { content() }
    }
}

/** The sections of Plan and Rewards you've opened, kept while the app is open. */
object Folds { val open = androidx.compose.runtime.mutableStateMapOf<String, Boolean>() }

/**
 * A section folded to its title and one line (the engine's: `folds` → id → line, tone); tapping it opens it. `loose`
 * keeps what's inside outside the outline, for sections made of cards of their own.
 */
@Composable
fun Fold(id: String, title: String, folds: org.json.JSONObject?, loose: Boolean = false, content: @Composable () -> Unit) {
    val p = P
    val on = Folds.open[id] == true
    val f = folds?.optJSONObject(id)
    val turn by animateFloatAsState(if (on) 180f else 0f, Springs.move(), label = "fold")
    val box = Modifier.clip(Round).background(p.sheet).border(1.dp, p.line, Round)
    Column(Modifier.fillMaxWidth().then(if (loose) Modifier else box)) {
        Row(Modifier.fillMaxWidth().then(if (loose) box else Modifier).pressable { Folds.open[id] = !on }
            .semantics(mergeDescendants = true) { stateDescription = if (on) "Open" else "Folded" }.padding(horizontal = S.l, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(title, style = Type.heading, color = p.ink)
                val line = f?.optString("line").orEmpty()
                if (line.isNotEmpty()) Text(line, style = Type.small, color = if (f?.optString("tone") == "warn") p.warn else p.ink3)
            }
            Spacer(Modifier.width(S.m))
            Icon("down", size = 18.dp, color = p.ink3, modifier = Modifier.graphicsLayer { rotationZ = turn })
        }
        AnimatedVisibility(on, enter = expandVertically(Springs.move()) + fadeIn(), exit = shrinkVertically(Springs.move()) + fadeOut()) {
            Column(Modifier.fillMaxWidth().then(if (loose) Modifier.padding(top = S.m) else Modifier)) {
                if (!loose) HorizontalDivider(thickness = 1.dp, color = p.line)
                content()
            }
        }
    }
}

@Composable
fun Divider() = HorizontalDivider(thickness = 1.dp, color = P.line, modifier = Modifier.padding(start = S.l))

fun toneColor(p: Palette, tone: String?): Color = when (tone) {
    "alert" -> p.alert; "warn" -> p.warn; "pos" -> p.accent; "info" -> p.info; "soft" -> p.ink3; else -> p.ink
}
fun toneSoft(p: Palette, tone: String?): Color = when (tone) {
    "alert" -> p.alertSoft; "warn" -> p.warnSoft; "pos" -> p.accentSoft; else -> p.fill
}

/** A row: a leading mark, a title and detail, an amount, and a chevron when it goes somewhere. */
@Composable
fun ListRow(title: String, detail: String = "", value: String? = null, tone: String = "", soft: Boolean = false,
            lead: (@Composable () -> Unit)? = null, chevron: Boolean = false, onClick: (() -> Unit)? = null) {
    val p = P
    Row(
        (if (onClick != null) Modifier.pressable(onClick = onClick) else Modifier).fillMaxWidth().padding(horizontal = S.l, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (lead != null) { lead(); Spacer(Modifier.width(S.m)) }
        Column(Modifier.weight(1f)) {
            Text(title, style = Type.body, color = if (soft) p.ink2 else p.ink, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (detail.isNotEmpty()) Text(detail, style = Type.small, color = p.ink3, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (value != null) {
            Spacer(Modifier.width(S.m))
            Text(value, style = if (soft) Type.amount.copy(fontWeight = FontWeight(500)) else Type.amount, color = if (soft) p.ink3 else toneColor(p, tone))
        }
        if (chevron) { Spacer(Modifier.width(S.s)); Icon("chev", size = 16.dp, color = p.ink3) }
    }
}

/** A round icon on a soft tint of its tone. */
@Composable
fun ToneIcon(name: String, tone: String) {
    val p = P
    Box(Modifier.size(36.dp).clip(CircleShape).background(toneSoft(p, tone)), contentAlignment = Alignment.Center) {
        Icon(name, size = 19.dp, color = toneColor(p, tone).let { if (tone.isEmpty()) p.ink2 else it })
    }
}

/** A small dot for a kind of day item: a bill, money in, a statement, money out. */
@Composable
fun Dot(kind: String) {
    val p = P
    val c = when (kind) { "bill" -> p.warn; "in" -> p.accent; "stmt" -> p.line2; else -> p.ink3 }
    Box(Modifier.size(36.dp), contentAlignment = Alignment.Center) {
        Box(Modifier.size(10.dp).clip(CircleShape).background(c))
    }
}

/** A tile: a label, a figure and a line under it. */
@Composable
fun StatTile(label: String, value: String, sub: String, tone: String = "", modifier: Modifier = Modifier, onClick: (() -> Unit)? = null) {
    val p = P
    Column(
        modifier.clip(Round).background(p.sheet).border(1.dp, p.line, Round)
            .then(if (onClick != null) Modifier.pressable(onClick = onClick) else Modifier).padding(S.l),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(label, style = Type.small, color = p.ink2)
        SerifAmount(value, Type.figure, color = toneColor(p, tone))
        Text(sub, style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
