package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/*
 * The bottom bar: a floating pill of five, after the bar in Yash's recording (SAHI). A soft blob sits behind the page
 * you're on and slides to the next one with a stretch (its front edge leads, its back edge catches up); the icon there
 * turns solid with a small pop and its name goes bold. Scroll down and the bar folds: names fade, it narrows and sits
 * lower; scroll up and it opens again. The other pages (Rewards, Trips, Settings) are the "More" menu at the top right.
 */

/** The bar's height open and folded, and its gap above the phone's own buttons. */
internal val BAR_OPEN = 64.dp
internal val BAR_FOLDED = 52.dp
internal val BAR_GAP = 10.dp

private fun lerpDp(a: Dp, b: Dp, t: Float): Dp = a + (b - a) * t

@Composable
internal fun FloatingBar(tabs: List<Place>, place: Place, folded: Boolean, modifier: Modifier = Modifier, pick: (Place) -> Unit) {
    val p = P
    val fold by animateFloatAsState(if (folded) 1f else 0f, spring(dampingRatio = 0.8f, stiffness = 380f), label = "fold")
    val sel = tabs.indexOf(place)   // -1: a page from the More menu (no blob)
    // the blob's two edges, in tabs (0 = the first tab's left edge): each springs on its own, so it stretches as it moves
    val left = remember { Animatable(sel.coerceAtLeast(0).toFloat()) }
    val right = remember { Animatable(sel.coerceAtLeast(0) + 1f) }
    val shown = remember { Animatable(if (sel >= 0) 1f else 0f) }
    LaunchedEffect(sel) {
        if (sel < 0) { shown.animateTo(0f, spring(dampingRatio = 1f, stiffness = 700f)); return@LaunchedEffect }
        if (shown.value < 0.05f) {
            // back from a More page: the blob grows in place rather than sliding from where it was
            left.snapTo(sel.toFloat()); right.snapTo(sel + 1f)
            shown.animateTo(1f, spring(dampingRatio = 0.6f, stiffness = 500f))
            return@LaunchedEffect
        }
        val toRight = sel >= left.value
        val lead = spring<Float>(dampingRatio = 0.74f, stiffness = 700f)
        val trail = spring<Float>(dampingRatio = 0.82f, stiffness = 240f)
        launch { left.animateTo(sel.toFloat(), if (toRight) trail else lead) }
        launch { right.animateTo(sel + 1f, if (toRight) lead else trail) }
        launch { shown.animateTo(1f) }
    }
    val blob = p.ink.copy(alpha = if (p.dark) 0.12f else 0.07f).compositeOver(p.sheet)
    BoxWithConstraints(modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.navigationBars).padding(bottom = BAR_GAP),
        contentAlignment = Alignment.BottomCenter) {
        val full = maxWidth - 24.dp
        val width = lerpDp(full, full * 0.8f, fold)
        val height = lerpDp(BAR_OPEN, BAR_FOLDED, fold)
        val shape = RoundedCornerShape(50)
        val inset = with(LocalDensity.current) { 5.dp.toPx() }
        Box(Modifier.width(width).height(height)
            .shadow(16.dp, shape, ambientColor = p.ink.copy(alpha = 0.10f), spotColor = p.ink.copy(alpha = 0.16f))
            .clip(shape).background(p.sheet).border(1.dp, p.line, shape)
            .drawBehind {
                if (shown.value <= 0.01f) return@drawBehind
                val tw = size.width / tabs.size
                val l = left.value * tw + inset; val r = right.value * tw - inset
                val h = size.height - inset * 2
                // grows from its middle when it appears
                val k = 0.55f + 0.45f * shown.value
                val w = (r - l) * k; val hh = h * k
                val cx = (l + r) / 2f; val cy = size.height / 2f
                drawRoundRect(blob, topLeft = Offset(cx - w / 2f, cy - hh / 2f), size = Size(w, hh), cornerRadius = CornerRadius(hh / 2f), alpha = shown.value.coerceIn(0f, 1f))
            }) {
            Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                tabs.forEachIndexed { i, pl -> BarTab(pl, on = i == sel, fold = fold, cut = blob, modifier = Modifier.weight(1f)) { pick(pl) } }
            }
        }
    }
}

@Composable
private fun BarTab(pl: Place, on: Boolean, fold: Float, cut: Color, modifier: Modifier, pick: () -> Unit) {
    val p = P
    val t by animateFloatAsState(if (on) 1f else 0f, spring(dampingRatio = 0.9f, stiffness = 420f), label = "tab")
    // a small pop when it becomes the page
    val pop = remember { Animatable(1f) }
    LaunchedEffect(on) { if (on) { pop.snapTo(0.8f); pop.animateTo(1f, spring(dampingRatio = 0.42f, stiffness = 520f)) } }
    Column(modifier.fillMaxHeight().pressable(onClick = pick).semantics { contentDescription = pl.label; selected = on },
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp * (1f - fold), Alignment.CenterVertically)) {
        BarIcon(pl.icon, t, color = lerp(p.ink2, p.ink, t), cut = cut, modifier = Modifier.graphicsLayer { scaleX = pop.value; scaleY = pop.value })
        if (fold < 0.98f) {
            Text(pl.label, maxLines = 1, color = lerp(p.ink3, p.ink, t),
                style = Type.small.copy(fontSize = 11.sp, lineHeight = 14.sp, fontWeight = if (on) FontWeight(700) else FontWeight(500)),
                modifier = Modifier.height(14.dp * (1f - fold)).clipToBounds().graphicsLayer { alpha = 1f - fold })
        }
    }
}

/* ---------------- the five icons, outline and solid ---------------- */

/** Solid versions of the bar's icons (24 × 24): 'f' filled, 's' a stroke, 'S' a thick stroke, 'c' cut out of the fill. */
private val SOLID: Map<String, List<Pair<String, Char>>> = mapOf(
    "today" to listOf("M12 3.5v2M12 18.5v2M4.6 6.6 6 8M18 16l1.4 1.4M3.5 12h2M18.5 12h2M4.6 17.4 6 16M18 8l1.4-1.4" to 's',
        "M7.4 12a4.6 4.6 0 1 0 9.2 0a4.6 4.6 0 1 0 -9.2 0Z" to 'f'),
    "activity" to listOf("M9 6h11M9 12h11M9 18h11" to 's',
        "M2.9 6a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0Z" to 'f', "M2.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0Z" to 'f',
        "M2.9 18a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0Z" to 'f'),
    "spend" to listOf("M5 19.4V12.6M10 19.4V5.6M15 19.4v-7.8M20 19.4v-3.8" to 'S'),
    "cards" to listOf("M5.5 5.5h13.0a2.5 2.5 0 0 1 2.5 2.5v8.0a2.5 2.5 0 0 1 -2.5 2.5h-13.0a2.5 2.5 0 0 1 -2.5 -2.5v-8.0a2.5 2.5 0 0 1 2.5 -2.5Z" to 'f',
        "M3 10h18M7 15h4" to 'c'),
    "plan" to listOf("M4 7h16M4 17h16" to 's',
        "M12.2 7a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0Z" to 'f', "M6.2 17a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0Z" to 'f'),
)
private val solidParsed = HashMap<String, List<Pair<androidx.compose.ui.graphics.Path, Char>>>()
private fun solidOf(name: String) = SOLID[name]?.let { list -> solidParsed.getOrPut(name) { list.map { (d, m) -> PathParser().parsePathString(d).toPath() to m } } }

/** A bar icon between its outline (t = 0) and solid (t = 1) forms. `cut` is the colour behind it, for the card's stripe. */
@Composable
private fun BarIcon(name: String, t: Float, color: Color, cut: Color, modifier: Modifier = Modifier) {
    val outline = remember(name) { pathsOf(name) }
    val solid = remember(name) { solidOf(name) }
    Canvas(modifier.size(24.dp)) {
        val k = size.minDimension / 24f
        val round = { w: Float -> Stroke(width = w, cap = StrokeCap.Round, join = StrokeJoin.Round) }
        scale(k, k, pivot = Offset.Zero) {
            val a = if (solid == null) 1f else (1f - t)
            if (a > 0f) for ((path, fill) in outline) drawPath(path, color, alpha = a, style = if (fill) Fill else round(1.75f + 0.4f * t))
            if (solid != null && t > 0f) for ((path, m) in solid) when (m) {
                'f' -> drawPath(path, color, alpha = t, style = Fill)
                's' -> drawPath(path, color, alpha = t, style = round(2.1f))
                'S' -> drawPath(path, color, alpha = t, style = round(3.2f))
                'c' -> drawPath(path, cut, alpha = t, style = round(2.0f))
            }
        }
    }
}

/* ---------------- reload: check your emails now ---------------- */

/** The round button beside More: asks for an email check, and turns until it's done (finishing its turn, not stopping dead). */
@Composable
internal fun ReloadButton(busy: Boolean, press: () -> Unit) {
    val p = P
    val turn = remember { Animatable(0f) }
    LaunchedEffect(busy) {
        if (busy) while (true) { turn.animateTo(turn.value + 360f, tween(1000, easing = LinearEasing)); turn.snapTo(turn.value % 360f) }
        else if (turn.value > 0f) { turn.animateTo(360f, spring(dampingRatio = 0.8f, stiffness = 200f)); turn.snapTo(0f) }
    }
    Box(Modifier.size(40.dp).pressable(enabled = !busy, onClick = press)
        .semantics { contentDescription = if (busy) "Checking your emails" else "Check emails now" }
        .clip(CircleShape).background(p.sheet).border(1.dp, p.line, CircleShape), contentAlignment = Alignment.Center) {
        Icon("refresh", size = 18.dp, color = if (busy) p.accent else p.ink, modifier = Modifier.graphicsLayer { rotationZ = turn.value })
    }
}

/* ---------------- More: the other pages, a menu at the top right ---------------- */

/** A pill at the top right ("More", or the page you're on from it); it drops down the other pages. */
@Composable
internal fun TopMenu(place: Place, items: List<Place>, pick: (Place) -> Unit) {
    val p = P
    var open by remember { mutableStateOf(false) }
    val inMenu = place in items
    val dark = inMenu || open
    val turn by animateFloatAsState(if (open) 180f else 0f, Springs.move(), label = "chev")
    val state = remember { MutableTransitionState(false) }
    state.targetState = open
    val pill = RoundedCornerShape(50)
    Box {
        Row(Modifier.height(40.dp).pressable { open = !open }.semantics { contentDescription = "More pages" }
            .clip(pill).background(if (dark) p.ink else p.sheet).border(1.dp, if (dark) p.ink else p.line, pill)
            .padding(start = 12.dp, end = 10.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            val c = if (dark) p.page else p.ink
            Icon(if (inMenu) place.icon else "grid", size = 17.dp, color = c)
            Text(if (inMenu) place.label else "More", style = Type.small.copy(fontWeight = FontWeight(650)), color = c)
            Icon("down", size = 16.dp, color = c, stroke = 2f, modifier = Modifier.graphicsLayer { rotationZ = turn })
        }
        if (state.currentState || state.targetState) {
            val drop = with(LocalDensity.current) { 48.dp.roundToPx() }
            Popup(alignment = Alignment.TopEnd, offset = IntOffset(0, drop), onDismissRequest = { open = false }, properties = PopupProperties(focusable = true)) {
                AnimatedVisibility(state,
                    enter = scaleIn(spring(dampingRatio = 0.7f, stiffness = 520f), initialScale = 0.55f, transformOrigin = TransformOrigin(1f, 0f)) + fadeIn(tween(120)),
                    exit = scaleOut(spring(dampingRatio = 1f, stiffness = 900f), targetScale = 0.8f, transformOrigin = TransformOrigin(1f, 0f)) + fadeOut(tween(110))) {
                    val card = RoundedCornerShape(22.dp)
                    Column(Modifier.width(224.dp).padding(4.dp)
                        .shadow(20.dp, card, ambientColor = p.ink.copy(alpha = 0.12f), spotColor = p.ink.copy(alpha = 0.18f))
                        .clip(card).background(p.sheet).border(1.dp, p.line, card).padding(6.dp)) {
                        items.forEachIndexed { i, pl -> MenuRow(i, pl, pl == place) { open = false; pick(pl) } }
                    }
                }
            }
        }
    }
}

@Composable
private fun MenuRow(i: Int, pl: Place, on: Boolean, pick: () -> Unit) {
    val p = P
    // the rows come in one after another
    val a = remember { Animatable(0f) }
    LaunchedEffect(Unit) { delay(35L * i); a.animateTo(1f, spring(dampingRatio = 0.78f, stiffness = 420f)) }
    Row(Modifier.fillMaxWidth().graphicsLayer { alpha = a.value; translationY = (1f - a.value) * 14.dp.toPx() }
        .clip(RoundedCornerShape(16.dp)).background(if (on) p.fill else Color.Transparent)
        .pressable(onClick = pick).semantics { contentDescription = pl.label; selected = on }
        .padding(horizontal = 8.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(38.dp).clip(RoundedCornerShape(12.dp)).background(if (on) p.ink else p.fill), contentAlignment = Alignment.Center) {
            Icon(pl.icon, size = 20.dp, color = if (on) p.page else p.ink)
        }
        Spacer(Modifier.width(12.dp))
        Text(pl.label, style = Type.body.copy(fontWeight = if (on) FontWeight(700) else FontWeight(550)), color = p.ink, modifier = Modifier.weight(1f))
        if (on) Box(Modifier.padding(end = 6.dp).size(7.dp).clip(CircleShape).background(p.accent))
    }
}
