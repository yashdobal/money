package com.yashdobal.money.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import android.view.HapticFeedbackConstants
import androidx.compose.animation.core.spring
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.platform.LocalView
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlin.math.abs
import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.animateTo
import androidx.compose.foundation.gestures.FlingBehavior
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlin.math.sin
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- what Cards shows (rust/mobile/src/cards.rs cards()) ---------------- */

data class Face(val key: String, val name: String, val label: String, val owed: String, val badge: String, val tone: String,
                val nums: String, val net: String, val colors: List<Color>, val ink: Color,
                val stmtDay: String = "", val dueDay: String = "", val limit: String = "", val short: String = "")
data class Unmatched(val id: String, val title: String, val detail: String, val text: String, val choices: List<Opt>)
data class Named(val key: String, val name: String, val when_: String)
data class CardSummary(val head: String, val allPaid: Boolean, val value: Double, val text: String, val late: Boolean, val line: String,
                       val since: String, val limitValue: String, val limitTone: String, val limitSub: String, val limitAdd: String?)
data class Best(val key: String, val name: String, val detail: String, val rest: List<Opt>)
data class CardsView(val unmatched: List<Unmatched>, val due: List<Named>, val idle: List<Named>, val summary: CardSummary, val best: Best?, val cards: List<Face>)

private fun JSONObject.s(k: String) = if (isNull(k) || !has(k)) "" else optString(k)
private fun <T> JSONArray?.map(f: (JSONObject) -> T): List<T> = if (this == null) emptyList() else (0 until length()).map { f(getJSONObject(it)) }
private fun hex(s: String): Color = runCatching { Color(android.graphics.Color.parseColor(s)) }.getOrDefault(Color(0xFF25262A))

fun parseFace(o: JSONObject): Face {
    val cs = o.optJSONArray("colors")
    return Face(o.s("key"), o.s("name"), o.s("label"), o.s("owed"), o.s("badge"), o.s("tone"), o.s("nums"), o.s("net"),
        if (cs == null) listOf(Color(0xFF45474D), Color(0xFF25262A), Color(0xFF0F1012)) else (0 until cs.length()).map { hex(cs.getString(it)) },
        hex(o.s("ink").ifEmpty { "#F5F5F3" }), o.s("stmtDay"), o.s("dueDay"), o.s("limit"), o.s("short"))
}

fun parseCards(o: JSONObject): CardsView {
    val sm = o.getJSONObject("summary")
    val lim = sm.getJSONObject("limit")
    return CardsView(
        unmatched = o.optJSONArray("unmatched").map { u -> Unmatched(u.s("id"), u.s("title"), u.s("detail"), u.s("text"), u.optJSONArray("choices").map { Opt(it.s("key"), it.s("label")) }) },
        due = o.optJSONArray("due").map { Named(it.s("key"), it.s("name"), it.s("when")) },
        idle = o.optJSONArray("idle").map { Named(it.s("key"), it.s("name"), it.s("when")) },
        summary = CardSummary(sm.s("head"), sm.optBoolean("allPaid"), sm.optDouble("value", 0.0), sm.s("text"), sm.optBoolean("late"), sm.s("line"),
            sm.s("since"), lim.s("value"), lim.s("tone"), lim.s("sub"), lim.s("add").ifEmpty { null }),
        best = o.optJSONObject("best")?.let { b -> Best(b.s("key"), b.s("name"), b.s("detail"), b.optJSONArray("rest").map { Opt(it.s("key"), it.s("label")) }) },
        cards = o.optJSONArray("cards").map(::parseFace),
    )
}

/* ---------------- the screen ---------------- */

/**
 * Cards & bills: card payments that need their card, bills to pay now, cards not used lately, what's to pay across
 * the cards, the best card to use today, and every card in a pocket you swipe up and down through
 * (tap one for everything about it).
 * `open` opens a sheet ("card:miles", "pay:miles", "limit:miles"); `act` makes a change through the engine.
 */
@Composable
fun CardsScreen(v: CardsView, open: (String) -> Unit, addCard: () -> Unit, act: (String, JSONObject) -> Unit) {
    val p = P
    var waved by rememberSaveable { mutableStateOf(setOf<String>()) }
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl), verticalArrangement = Arrangement.spacedBy(S.xl)) {
        if (v.unmatched.isNotEmpty()) Rise(0, "cards-unmatched") { UnmatchedPanel(v.unmatched, act) }
        Rise(1, "cards-summary") { Summary(v.summary, open) }
        if (v.due.isNotEmpty() && "due" !in waved) Rise(2, "cards-due") {
            AlertBox(if (v.due.size == 1) "1 bill to pay now" else "${v.due.size} bills to pay now", "alert", { waved = waved + "due" }) {
                v.due.forEach { d -> AlertLine(d.name, d.when_, "Paid already?", { open("card:${d.key}") }) { open("pay:${d.key}") } }
            }
        }
        if (v.idle.isNotEmpty() && "idle" !in waved) Rise(3, "cards-idle") {
            AlertBox(if (v.idle.size == 1) "1 card not used lately" else "${v.idle.size} cards not used lately", "warn", { waved = waved + "idle" }) {
                v.idle.forEach { d -> AlertLine(d.name, d.when_, null, { open("card:${d.key}") }, null) }
            }
        }
        if (v.best != null) Rise(4, "cards-best") { BestToday(v.best, open) }
        Rise(5, "cards-wallet") {
            Column {
                Text("Your cards", style = Type.heading, color = p.ink, modifier = Modifier.padding(start = 4.dp, bottom = S.s))
                if (v.cards.isEmpty()) Text("No cards yet.", style = Type.body, color = p.ink2, modifier = Modifier.padding(4.dp))
                else Pocket(v.cards) { open("card:$it") }
                Spacer(Modifier.height(S.m))
                Row(Modifier.fillMaxWidth().clip(Round).border(1.dp, p.line2, Round).pressable(onClick = addCard).padding(S.l),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
                    Icon("plus", size = 18.dp, color = p.ink2, stroke = 2.2f)
                    Spacer(Modifier.width(S.s))
                    Text("Add a card", style = Type.bodyStrong, color = p.ink2)
                }
            }
        }
    }
}

/** What's to pay across the cards, on the page itself: the figure, the next bill, and two small figures under it. */
@Composable
private fun Summary(s: CardSummary, open: (String) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        Text(s.head.uppercase(), style = Type.eyebrow, color = p.ink3, modifier = Modifier.padding(start = 2.dp))
        if (s.allPaid) Text("All paid ✓", style = Type.display.copy(fontSize = 48.sp, lineHeight = 56.sp), color = p.accent)
        else RollingAmount(s.value, Type.display.copy(fontSize = 56.sp, lineHeight = 62.sp), color = if (s.late) p.alert else p.ink)
        Text(s.line, style = Type.body, color = if (s.late) p.alert else p.ink2)
        Spacer(Modifier.height(S.l))
        Row(horizontalArrangement = Arrangement.spacedBy(S.s)) {
            StatTile("Spent since statements", s.since, "on the next bills", modifier = Modifier.weight(1f))
            StatTile("Limit used", s.limitValue, s.limitSub, tone = s.limitTone, modifier = Modifier.weight(1f),
                onClick = s.limitAdd?.let { k -> { open("limit:$k") } })
        }
    }
}

/** A tinted box of alerts you can wave away for now. */
@Composable
private fun AlertBox(title: String, tone: String, wave: () -> Unit, content: @Composable () -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth().clip(Round).background(toneSoft(p, tone)).padding(vertical = S.s)) {
        Row(Modifier.fillMaxWidth().padding(start = S.l, end = S.xs), verticalAlignment = Alignment.CenterVertically) {
            Icon("alert", size = 18.dp, color = toneColor(p, tone))
            Spacer(Modifier.width(S.s))
            Text(title, style = Type.bodyStrong, color = p.ink, modifier = Modifier.weight(1f))
            Box(Modifier.size(44.dp).pressable(onClick = wave).semantics { contentDescription = "Hide for now" }, contentAlignment = Alignment.Center) {
                Icon("close", size = 14.dp, color = p.ink2, stroke = 2.2f)
            }
        }
        content()
    }
}

@Composable
private fun AlertLine(name: String, whenText: String, button: String?, onOpen: () -> Unit, onButton: (() -> Unit)?) {
    val p = P
    Row(Modifier.fillMaxWidth().pressable(onClick = onOpen).padding(horizontal = S.l, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(name, style = Type.body, color = p.ink, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(whenText, style = Type.small, color = p.ink2)
        if (button != null && onButton != null) {
            Spacer(Modifier.width(S.s))
            Chip(button, false, small = true, onClick = onButton)
        }
    }
}

/** Card payments that left a bank with no email saying which card: pick one. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun UnmatchedPanel(list: List<Unmatched>, act: (String, JSONObject) -> Unit) {
    val p = P
    Panel(if (list.size == 1) "A card payment needs its card" else "${list.size} card payments need their card") {
        Text("These left your bank like a card bill, but no confirmation email said which card. Pick one.", style = Type.small, color = p.ink2,
            modifier = Modifier.padding(start = S.l, end = S.l, top = S.l))
        list.forEachIndexed { i, u ->
            if (i > 0) Divider()
            ListRow(u.title, u.detail, u.text, lead = { CatIcon("Card payment") })
            FlowRow(Modifier.padding(start = S.l, end = S.l, bottom = S.l), horizontalArrangement = Arrangement.spacedBy(S.s), verticalArrangement = Arrangement.spacedBy(S.s)) {
                u.choices.forEach { c -> Chip(c.label, false, small = true) { act("assign", JSONObject().put("tx", u.id).put("card", c.key)) } }
                Chip("Not a card payment", false, small = true) { act("assign", JSONObject().put("tx", u.id).put("card", "none")) }
            }
        }
    }
}

/** Which card to use today: the one whose bill you'd pay latest. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BestToday(b: Best, open: (String) -> Unit) {
    val p = P
    Panel("Best card to use today") {
        Row(Modifier.fillMaxWidth().pressable { open("card:${b.key}") }.padding(S.l), verticalAlignment = Alignment.CenterVertically) {
            ToneIcon("card", "pos")
            Spacer(Modifier.width(S.m))
            Column(Modifier.weight(1f)) {
                Text(b.name, style = Type.bodyStrong, color = p.ink)
                Text(b.detail, style = Type.small, color = p.ink2)
            }
        }
        if (b.rest.isNotEmpty()) FlowRow(Modifier.padding(start = S.l, end = S.l, bottom = S.l), horizontalArrangement = Arrangement.spacedBy(S.s), verticalArrangement = Arrangement.spacedBy(S.s)) {
            b.rest.forEach { o -> Chip(o.label, false, small = true) { open("card:${o.key}") } }
        }
    }
}

private val PEEK = 48.dp      // how much of a card shows behind another: its name and where its bill stands
private val GAP = 14.dp       // between the card in front and the ones still in the pocket
private val LIP = 46.dp       // the pocket's front
private val STEP = 170.dp     // how far a finger moves for one card
private const val PEEKS = 4   // cards that show their names besides the one in front

/**
 * Where the pocket has been swiped to: 0 is the first card in front, 1 the second, and in between a card is on its way.
 * It scrolls like any list, so at the first and the last card the swipe carries on to the page.
 */
private class PocketState(first: Int, private val last: Int, private val step: Float) {
    var pos by mutableFloatStateOf(first.coerceIn(0, last).toFloat()); private set
    val front by derivedStateOf { pos.roundToInt() }
    val scroll = ScrollableState { d -> val was = pos; pos = (was - d / step).coerceIn(0f, last.toFloat()); (was - pos) * step }
    /** Letting go: a flick goes on to the next card that way, otherwise the nearest card settles in front. */
    val fling = object : FlingBehavior {
        override suspend fun ScrollScope.performFling(initialVelocity: Float): Float {
            if ((initialVelocity < 0 && pos >= last) || (initialVelocity > 0 && pos <= 0f)) return initialVelocity      // the page's turn
            val to = when { abs(initialVelocity) < step * 1.5f -> pos.roundToInt().toFloat(); initialVelocity < 0 -> ceil(pos); else -> floor(pos) }
            settle(to, -initialVelocity / step)
            return 0f
        }
    }
    private suspend fun ScrollScope.settle(to: Float, speed: Float) {
        // (its little overshoot stops at the ends, so it never nudges the page)
        AnimationState(pos, speed).animateTo(to, spring(0.82f, 260f)) { scrollBy((pos - value.coerceIn(0f, last.toFloat())) * step) }
        scrollBy((pos - to) * step)
    }
    /** Brings a card to the front; a finger on the pocket stops it. */
    suspend fun show(i: Int) = scroll.scroll { settle(i.coerceIn(0, last).toFloat(), 0f) }
}

/**
 * Your cards in a pocket, one behind another, each showing its name. Swiping up lifts the next one out: it tilts, catches
 * the light and slides over the one in front, which leans back. Swiping down drops it in again. Tapping any card, even
 * one still in the pocket, brings it to the front, lifts it out and opens it.
 */
@Composable
private fun Pocket(cards: List<Face>, open: (String) -> Unit) {
    val p = P
    val n = cards.size
    val dens = LocalDensity.current
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    var kept by rememberSaveable { mutableIntStateOf(0) }
    val s = remember(n, dens) { PocketState(kept, n - 1, with(dens) { STEP.toPx() }) }
    LaunchedEffect(s) { snapshotFlow { s.front }.drop(1).collect { kept = it; view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK) } }
    val pop = remember { Animatable(0f) }
    val deal = remember { Animatable(0f) }      // they come up out of the pocket as the page opens
    LaunchedEffect(Unit) { deal.animateTo(1f, spring(0.78f, 180f)) }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val cardH = maxWidth / 1.586f
        val lip = if (n > 1) LIP else 0.dp
        Box(Modifier.fillMaxWidth().height(cardH + PEEK * minOf(PEEKS, n - 1) + GAP + lip).scrollable(s.scroll, Orientation.Vertical, enabled = n > 1, flingBehavior = s.fling)) {
            // what's down in the pocket is out of sight (and can't be tapped) below its front
            Box(Modifier.fillMaxSize().graphicsLayer { shape = InPocket(24.dp.toPx(), lip.toPx() / 2); clip = true }) {
                cards.forEachIndexed { i, f ->
                    CardFace(f.copy(name = f.short.ifEmpty { f.name }), Modifier
                        .graphicsLayer {
                            val at = s.pos
                            val d = i - at                       // 0 is in front, 1 is next in the pocket, −1 is just behind
                            val behind = minOf(at, maxOf(PEEKS / 2f, PEEKS - (n - 1 - at)))      // names showing behind the front card
                            val rise = if (d > 0f && d < 1f) sin(PI * d).toFloat() else 0f       // on its way out
                            val up = if (i == s.front) pop.value else 0f
                            val y: Float; val k: Float
                            if (d <= 0f) {
                                y = PEEK.toPx() * (behind + d).coerceAtLeast(0f)
                                k = 1f - 0.06f * minOf(-d, 1f) - 0.035f * (-d - 1f).coerceIn(0f, 2f)
                                rotationX = 7f * minOf(-d, 1f)
                            } else if (d < 1f) {
                                y = behind * PEEK.toPx() + d * (cardH + GAP).toPx() - 12.dp.toPx() * rise
                                k = 1f - 0.04f * d + 0.05f * rise
                                rotationX = -16f * rise; rotationZ = (if (i % 2 == 1) 1f else -1f) * 2.4f * rise
                            } else {
                                y = behind * PEEK.toPx() + (cardH + GAP + PEEK * (d - 1f)).toPx()
                                k = 0.96f
                            }
                            transformOrigin = TransformOrigin(0.5f, 0f)
                            translationY = y - 30.dp.toPx() * up + (1f - deal.value) * (180 + 60 * i).dp.toPx()
                            if (up != 0f) { rotationX = 9f * up; rotationZ = -2f * up }
                            scaleX = k + 0.05f * up; scaleY = scaleX
                            cameraDistance = 12f * density
                            shape = RoundedCornerShape(20.dp)
                            shadowElevation = (4f + 12f * maxOf(rise, 1f - abs(d)).coerceIn(0f, 1f) + 12f * up).dp.toPx()
                        }
                        .drawWithContent {
                            drawContent()
                            val d = i - s.pos
                            val dim = if (d <= 0f) 0.36f * minOf(-d, 1f) else 0.1f * minOf(d, 1f) + 0.05f * (d - 1f).coerceIn(0f, 3f)
                            if (dim > 0f) drawRoundRect(Color.Black.copy(alpha = dim), cornerRadius = CornerRadius(20.dp.toPx()))
                            // the light runs across it as it moves
                            if (abs(d) > 0.02f && abs(d) < 1f) {
                                val x = size.width * (0.5f + 1.1f * d)
                                drawRect(Brush.linearGradient(listOf(Color.Transparent, Color.White.copy(alpha = 0.2f), Color.Transparent),
                                    start = Offset(x - size.width * 0.16f, 0f), end = Offset(x + size.width * 0.16f, size.height * 0.12f)))
                            }
                        }) {
                        scope.launch {
                            if (s.pos != i.toFloat()) s.show(i)
                            // it lifts out of the pocket, and lands in its own page (FlipCard)
                            val lift = launch { pop.animateTo(1f, spring(0.55f, 700f)) }
                            delay(130)
                            open(f.key)
                            delay(450); lift.cancel(); pop.animateTo(0f, Springs.move())
                        }
                    }
                }
            }
            if (n > 1) Lip(s.front, n, Modifier.align(Alignment.BottomCenter)) { scope.launch { s.show(it) } }
        }
    }
}

/** The part of the pocket you can see into: everything above its front, with room at the sides for a tilting card. */
private class InPocket(private val room: Float, private val under: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) =
        Outline.Rectangle(Rect(-room, -room, size.width + room, size.height - under))
}

/** The pocket's stitched front: which card is out, and arrows for when you'd rather not swipe. */
@Composable
private fun Lip(front: Int, n: Int, modifier: Modifier, show: (Int) -> Unit) {
    val p = P
    val shape = RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp, bottomStart = 22.dp, bottomEnd = 22.dp)
    Row(modifier.fillMaxWidth().height(LIP).shadow(6.dp, shape).background(p.fill, shape).border(1.dp, p.line2, shape)
        .drawBehind {
            val o = 4.dp.toPx()
            drawRoundRect(p.line2, Offset(o, o), Size(size.width - 2 * o, size.height - 2 * o), CornerRadius(12.dp.toPx()),
                Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx()))))
        }, verticalAlignment = Alignment.CenterVertically) {
        LipArrow("Card before", front > 0, 180f) { show(front - 1) }
        Text("${front + 1} of $n", style = Type.small.copy(fontWeight = Type.bodyStrong.fontWeight, fontFeatureSettings = "tnum"), color = p.ink2,
            textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
        LipArrow("Next card", front < n - 1, 0f) { show(front + 1) }
    }
}

@Composable
private fun LipArrow(desc: String, on: Boolean, turn: Float, onClick: () -> Unit) {
    Box(Modifier.size(width = 56.dp, height = 46.dp).pressable(enabled = on, onClick = onClick).semantics { contentDescription = desc }, contentAlignment = Alignment.Center) {
        Icon("down", size = 18.dp, color = if (on) P.ink else P.line2, stroke = 2f, modifier = Modifier.graphicsLayer { rotationZ = turn })
    }
}

/**
 * The card itself, 1.586:1, in its bank's colour: across the top edge (all you see of it in the wallet) its name and
 * where its bill stands; then a chip; at the foot what's on it, its last digits and the network.
 */
@Composable
fun CardFace(f: Face, modifier: Modifier = Modifier, onClick: (() -> Unit)? = null) {
    val shape = RoundedCornerShape(20.dp)
    Box(
        modifier.fillMaxWidth().aspectRatio(1.586f).clip(shape)
            .background(Brush.linearGradient(f.colors, start = Offset(0f, 0f), end = Offset(Float.POSITIVE_INFINITY, Float.POSITIVE_INFINITY)))
            .then(if (onClick != null) Modifier.pressable(onClick = onClick) else Modifier)
            .semantics { contentDescription = "${f.name}, ${f.badge}, ${f.owed} on the card" },
    ) {
        // a soft sheen from the top left
        Canvas(Modifier.fillMaxSize()) {
            drawCircle(Brush.radialGradient(listOf(Color.White.copy(alpha = 0.16f), Color.Transparent), center = Offset(size.width * 0.15f, 0f), radius = size.width * 0.9f),
                radius = size.width * 0.9f, center = Offset(size.width * 0.15f, 0f))
        }
        Column(Modifier.fillMaxSize().padding(horizontal = 20.dp, vertical = 18.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(f.name, style = Type.bodyStrong.copy(fontSize = 17.sp), color = f.ink, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                FacePill(f.badge, f.tone, f.ink)
            }
            Spacer(Modifier.height(18.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(width = 40.dp, height = 30.dp).clip(RoundedCornerShape(6.dp))
                    .background(Brush.linearGradient(listOf(Color(0xFFE9D08A), Color(0xFFB8913F), Color(0xFFE2C474)))))
                Spacer(Modifier.width(S.m))
                Icon("nfc", size = 22.dp, color = f.ink.copy(alpha = 0.7f), stroke = 1.8f)
            }
            Spacer(Modifier.weight(1f))
            Row(verticalAlignment = Alignment.Bottom) {
                Column(Modifier.weight(1f)) {
                    Text(f.label, style = Type.small, color = f.ink.copy(alpha = 0.72f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    SerifAmount(f.owed, Type.figure.copy(fontSize = 30.sp, lineHeight = 34.sp), color = f.ink)
                }
                Column(horizontalAlignment = Alignment.End) {
                    if (f.nums.isNotEmpty()) Text("•••• ${f.nums}", style = Type.small.copy(fontFeatureSettings = "tnum"), color = f.ink.copy(alpha = 0.85f))
                    if (f.net.isNotEmpty()) Text(f.net, style = Type.eyebrow.copy(fontWeight = FontWeight(800)), color = f.ink)
                }
            }
        }
    }
}

/** Where the bill stands, in a pill on the card: a coloured dot and the words. */
@Composable
private fun FacePill(text: String, tone: String, ink: Color) {
    val dot = when (tone) { "alert" -> Color(0xFFFF9C82); "warn" -> Color(0xFFF2C46B); "pos" -> Color(0xFF9EE0B6); else -> ink.copy(alpha = 0.7f) }
    Row(Modifier.clip(RoundedCornerShape(50)).background(Color.Black.copy(alpha = 0.22f)).padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(7.dp).clip(CircleShape).background(dot))
        Spacer(Modifier.width(6.dp))
        Text(text, style = Type.small.copy(fontWeight = FontWeight(650), fontSize = 12.sp), color = ink)
    }
}

/** The back of the card: a magnetic stripe, then its details. */
@Composable
fun CardBack(f: Face, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(20.dp)
    Column(modifier.fillMaxWidth().aspectRatio(1.586f).clip(shape)
        .background(Brush.linearGradient(f.colors, start = Offset(Float.POSITIVE_INFINITY, 0f), end = Offset(0f, Float.POSITIVE_INFINITY)))) {
        Spacer(Modifier.height(20.dp))
        Box(Modifier.fillMaxWidth().height(36.dp).background(Color(0xFF111111)))
        Column(Modifier.padding(horizontal = 20.dp, vertical = 14.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Row { Text(f.name, style = Type.bodyStrong, color = f.ink, modifier = Modifier.weight(1f)); Text(f.net, style = Type.eyebrow, color = f.ink) }
            BackRow("Card number", "•••• •••• •••• ${f.nums}", f.ink)
            BackRow("Statement", f.stmtDay, f.ink)
            BackRow("Bill due", f.dueDay, f.ink)
            BackRow("Credit limit", f.limit, f.ink)
        }
    }
}

@Composable
private fun BackRow(k: String, v: String, ink: Color) {
    Row(Modifier.fillMaxWidth()) {
        Text(k, style = Type.small, color = ink.copy(alpha = 0.7f), modifier = Modifier.weight(1f))
        Text(v, style = Type.small.copy(fontWeight = FontWeight(650), fontFeatureSettings = "tnum"), color = ink)
    }
}

/** The card, which turns over when tapped to show its back. It lands as its page opens: from below, tilted, then still. */
@Composable
fun FlipCard(f: Face) {
    var flipped by rememberSaveable(f.key) { mutableStateOf(false) }
    val turn by animateFloatAsState(if (flipped) 180f else 0f, Springs.move(), label = "flip")
    val land = remember(f.key) { Animatable(0f) }
    LaunchedEffect(f.key) { land.animateTo(1f, spring(0.68f, 260f)) }
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.fillMaxWidth().graphicsLayer {
            val away = 1f - land.value
            translationY = 90.dp.toPx() * away; rotationX = 16f * away; rotationZ = -3f * away; scaleX = 1f - 0.1f * away; scaleY = scaleX
            rotationY = turn; cameraDistance = 14f * density
        }.pressable { flipped = !flipped }) {
            if (turn <= 90f) CardFace(f) else CardBack(f, Modifier.graphicsLayer { rotationY = 180f })
        }
        Spacer(Modifier.height(S.s))
        Text(if (flipped) "Tap the card to turn it back" else "Tap the card to see its details", style = Type.small, color = P.ink3)
    }
}
