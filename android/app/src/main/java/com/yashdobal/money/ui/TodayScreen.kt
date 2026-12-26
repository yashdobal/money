package com.yashdobal.money.ui

import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import android.view.HapticFeedbackConstants
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- what Today shows (rust/mobile/src/views.rs today()) ---------------- */

data class HeroRow(val title: String, val detail: String, val text: String, val tone: String, val total: Boolean)
data class Tile(val label: String, val value: String, val sub: String)
/** What comes in or goes out on a day of the graph. */
data class Move(val title: String, val text: String, val into: Boolean, val card: String?)
/** A day of the graph: its name, the balance at the end of it, and its moves (or, on a quiet day, a line saying so). */
data class ChartDay(val name: String, val v: Double, val text: String, val note: String, val items: List<Move>)
data class Chart(val buffer: Double, val now: ChartDay, val days: List<ChartDay>, val paydays: List<Pair<Int, String>>, val low: Int, val lowText: String, val end: String)
data class Hero(val ok: Boolean, val value: Double, val text: String, val line: String, val tone: String, val explain: String,
                val rows: List<HeroRow>, val tiles: List<Tile>, val chart: Chart?)
data class Attn(val tone: String, val icon: String, val title: String, val detail: String, val amt: String?, val go: String)
data class Figure(val value: String, val sub: String, val tone: String)
data class DayItem(val dot: String, val title: String, val detail: String, val amt: String?, val tone: String, val soft: Boolean, val card: String?)
data class Day(val left: String, val right: String, val items: List<DayItem>)
data class BankLine(val name: String, val value: String, val detail: String, val tone: String)
data class BankPanel(val total: String, val rows: List<BankLine>)
data class Today(val date: String, val hero: Hero, val attention: List<Attn>, val stand: Figure, val spent: Figure, val comingUp: List<Day>,
                 val bank: BankPanel? = null)

private fun JSONObject.s(k: String) = if (isNull(k)) "" else optString(k)
private fun JSONObject.sn(k: String): String? = if (isNull(k) || !has(k)) null else optString(k)
private fun <T> JSONArray?.map(f: (JSONObject) -> T): List<T> = if (this == null) emptyList() else (0 until length()).map { f(getJSONObject(it)) }

private fun day(d: JSONObject) = ChartDay(d.s("name"), d.optDouble("v", 0.0), d.s("text"), d.s("note"),
    d.optJSONArray("items").map { Move(it.s("title"), it.s("text"), it.optBoolean("in"), it.sn("card")) })

fun parseToday(o: JSONObject): Today {
    val h = o.getJSONObject("hero")
    val c = h.optJSONObject("chart")
    return Today(
        date = o.s("date"),
        hero = Hero(
            ok = h.optBoolean("ok"), value = h.optDouble("value", 0.0), text = h.s("text"), line = h.s("line"), tone = h.s("tone"), explain = h.s("explain"),
            rows = h.optJSONArray("rows").map { HeroRow(it.s("title"), it.s("detail"), it.s("text"), it.s("tone"), it.optBoolean("total")) },
            tiles = h.optJSONArray("tiles").map { Tile(it.s("label"), it.s("value"), it.s("sub")) },
            chart = c?.takeIf { it.optJSONObject("now") != null }?.let { ch ->
                val pay = ch.getJSONArray("payAt")
                Chart(ch.optDouble("buffer"), day(ch.getJSONObject("now")), ch.optJSONArray("days").map(::day),
                    (0 until pay.length()).map { pay.getJSONArray(it).let { a -> a.getInt(0) to a.getString(1) } }, ch.getInt("lowAt"), ch.s("lowText"), ch.s("end"))
            },
        ),
        attention = o.optJSONArray("attention").map { Attn(it.s("tone"), it.s("icon"), it.s("title"), it.s("detail"), it.sn("amt"), it.s("go")) },
        stand = o.getJSONObject("stand").let { Figure(it.s("value"), it.s("sub"), it.s("tone")) },
        spent = o.getJSONObject("spent").let { Figure(it.s("value"), it.s("sub"), "") },
        comingUp = o.optJSONArray("comingUp").map { d ->
            Day(d.s("left"), d.s("right"), d.optJSONArray("items").map { DayItem(it.s("dot"), it.s("title"), it.s("detail"), it.sn("amt"), it.s("tone"), it.optBoolean("soft"), it.sn("card")) })
        },
        bank = o.optJSONObject("bank")?.let { b -> BankPanel(b.s("total"), b.optJSONArray("rows").map { BankLine(it.s("name"), it.s("value"), it.s("detail"), it.s("tone")) }) },
    )
}

private fun iconOf(k: String) = when (k) { "goal", "plan", "bank", "mail", "db", "gap" -> k; else -> "card" }

/* ---------------- the screen ---------------- */

@Composable
fun TodayScreen(t: Today, go: (String) -> Unit, explain: () -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page), verticalArrangement = Arrangement.spacedBy(S.xl)) {
        Rise(0, "today-hero") { HeroBlock(t.hero, go, explain) }
        if (t.attention.isNotEmpty()) Rise(1, "today-attn") {
            Panel("Needs attention") {
                t.attention.forEachIndexed { i, a ->
                    if (i > 0) Divider()
                    ListRow(a.title, a.detail, value = a.amt, tone = if (a.tone == "alert") "alert" else "", lead = { ToneIcon(iconOf(a.icon), a.tone) },
                        chevron = a.amt == null, onClick = { go(a.go) })
                }
            }
        }
        Rise(2, "today-tiles") {
            Row(horizontalArrangement = Arrangement.spacedBy(S.m)) {
                StatTile("Where you stand", t.stand.value, t.stand.sub, t.stand.tone, Modifier.weight(1f)) { go("sheet:net") }
                StatTile("Spent today", t.spent.value, t.spent.sub, "", Modifier.weight(1f)) { go("activity") }
            }
        }
        // your bank accounts: always here, so the balances are one tap away (not only when Today asks you to check them)
        t.bank?.let { b -> Rise(3, "today-bank") { BankBlock(b, go) } }
        if (t.comingUp.isNotEmpty()) Rise(4, "today-coming") { ComingUp(t.comingUp, go) }
        Spacer(Modifier.height(S.s))
    }
}

/** Your bank accounts: the total, each bank with when you last checked it, "Check balances" and the history. */
@Composable
private fun BankBlock(b: BankPanel, go: (String) -> Unit) {
    val p = P
    Panel("Bank balance", trailing = { Text(b.total, style = Type.amount, color = p.ink) }) {
        b.rows.forEach { r ->
            ListRow(r.name, r.detail, value = r.value, tone = r.tone, soft = r.detail.startsWith("not set"), lead = { ToneIcon("bank", r.tone) },
                onClick = { go("sheet:balance") })
            Divider()
        }
        Row(Modifier.fillMaxWidth()) {
            Box(Modifier.weight(1f).pressable { go("sheet:balance") }.padding(vertical = 14.dp), contentAlignment = Alignment.Center) {
                Text("Check balances", style = Type.bodyStrong, color = p.accent)
            }
            Box(Modifier.weight(1f).pressable { go("sheet:bank") }.padding(vertical = 14.dp), contentAlignment = Alignment.Center) {
                Text("History", style = Type.bodyStrong, color = p.ink2)
            }
        }
    }
}

/** Safe to spend, on the page itself: the label, the big rolling figure, its line, the chart and the tiles. */
@Composable
private fun HeroBlock(h: Hero, go: (String) -> Unit, explain: () -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Safe to spend until payday", style = Type.eyebrow, color = p.ink2, modifier = Modifier.weight(1f))
            Text("How it's worked out", style = Type.small.copy(fontWeight = Type.bodyStrong.fontWeight), color = p.accent,
                modifier = Modifier.pressable(onClick = explain).padding(vertical = S.s, horizontal = S.xs))
        }
        Spacer(Modifier.height(S.s))
        if (h.ok) {
            RollingAmount(h.value, Type.display, color = if (h.value < 0) p.alert else p.ink)
            Spacer(Modifier.height(S.s))
            Text(h.line, style = Type.body, color = toneColor(p, h.tone).let { if (h.tone.isEmpty()) p.ink2 else it })
            if (h.chart != null) { Spacer(Modifier.height(S.l)); ForecastChart(h.chart, go) }
            Spacer(Modifier.height(S.l))
            HeroTiles(h.tiles)
        } else {
            Text("—", style = Type.display, color = p.ink3)
            Spacer(Modifier.height(S.s))
            Text(h.line, style = Type.body, color = p.ink2)
        }
    }
}

/** The tiles in one row, split by hairlines (no boxes). */
@Composable
private fun HeroTiles(tiles: List<Tile>) {
    val p = P
    Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
        tiles.forEachIndexed { i, t ->
            if (i > 0) androidx.compose.material3.VerticalDivider(thickness = 1.dp, color = p.line, modifier = Modifier.padding(horizontal = S.m))
            Column(Modifier.weight(1f)) {
                Text(t.label, style = Type.small, color = p.ink3, maxLines = 1)
                Text(t.value, style = Type.amount.copy(fontSize = Type.heading.fontSize), color = p.ink, maxLines = 1)
                Text(t.sub, style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/**
 * The bank balance day by day until the salary after next. Slide along it (or tap it, or use the arrows) and it says what
 * you'd have that day and what comes in and goes out. Paydays and the lowest point are marked; it draws itself in once.
 */
@Composable
private fun ForecastChart(c: Chart, go: (String) -> Unit) {
    val p = P
    val last = c.days.lastIndex
    var picked by rememberSaveable { mutableIntStateOf(-1) }      // -1 is now, before any of it; otherwise days from today
    val sel = if (picked > last) -1 else picked
    val d = if (sel < 0) c.now else c.days[sel]
    val stops = remember(c) { listOf(-1) + c.days.indices.filter { c.days[it].items.isNotEmpty() } }
    val view = LocalView.current
    val pickNow: (Int) -> Unit = { i ->
        val n = i.coerceIn(-1, last)
        if (n != picked) { picked = n; if (n in stops) view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK) }
    }
    val pick by rememberUpdatedState(pickNow)      // the finger keeps the newest one
    val reveal = remember { Animatable(0f) }
    LaunchedEffect(Unit) { reveal.animateTo(1f, tween(900, easing = FastOutSlowInEasing)) }
    val measurer = rememberTextMeasurer()
    val label = Type.small.copy(fontSize = 12.sp, lineHeight = 16.sp)
    Column(Modifier.fillMaxWidth().clip(Round).background(p.sheet).border(1.dp, p.line, Round).padding(S.l)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(d.name, style = Type.small, color = p.ink2, maxLines = 1)
                SerifAmount(d.text, Type.figure.copy(fontSize = 34.sp, lineHeight = 40.sp), color = if (d.v < c.buffer) p.alert else p.ink)
            }
            Step("back", "Earlier", stops.any { it < sel }) { stops.lastOrNull { it < sel }?.let { pick(it) } }
            Spacer(Modifier.width(S.s))
            Step("chev", "Next day money moves", stops.any { it > sel }) { stops.firstOrNull { it > sel }?.let { pick(it) } }
        }
        Spacer(Modifier.height(S.s))
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val dens = LocalDensity.current
            val w = with(dens) { maxWidth.toPx() }
            val g = remember(c, w, dens) { Graph(c, w, dens.density) }
            val dotX by animateFloatAsState(g.x(sel), spring(0.8f, 900f), label = "day")
            val dotY by animateFloatAsState(g.y(d.v), spring(0.8f, 900f), label = "balance")
            Canvas(
                Modifier.fillMaxWidth().height(188.dp)
                    .semantics {
                        contentDescription = "Your bank balance, day by day"
                        stateDescription = "${d.name}, ${d.text}"
                        progressBarRangeInfo = ProgressBarRangeInfo(sel.toFloat(), -1f..last.toFloat(), last)
                        setProgress { pick(it.roundToInt()); true }
                    }
                    .pointerInput(g) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            // sideways only, so scrolling the page over the graph still scrolls the page
                            val slide = awaitHorizontalTouchSlopOrCancellation(down.id) { ch, _ -> ch.consume() }
                            if (slide != null) {
                                pick(g.dayAt(slide.position.x))
                                horizontalDrag(slide.id) { ch -> ch.consume(); pick(g.dayAt(ch.position.x)) }
                            } else currentEvent.changes.firstOrNull { it.id == down.id && it.changedToUp() }?.let { up ->
                                up.consume(); pick(g.dayAt(up.position.x))      // lifted without sliding: a tap
                            }
                        }
                    },
            ) {
                val dp = density
                fun words(t: String, x: Float, y: Float, color: Color, align: Float = 0.5f) {
                    val m = measurer.measure(t, label.copy(color = color))
                    drawText(m, topLeft = Offset((x - m.size.width * align).coerceIn(0f, (size.width - m.size.width).coerceAtLeast(0f)), y))
                }
                val dash = PathEffect.dashPathEffect(floatArrayOf(3 * dp, 4 * dp))
                for ((i, _) in c.paydays) drawLine(p.line2, Offset(g.x(i), g.top - 14 * dp), Offset(g.x(i), g.base), strokeWidth = dp, pathEffect = dash)
                drawLine(p.line2, Offset(g.x(-1), g.base), Offset(g.right, g.base), strokeWidth = dp)
                clipRect(right = size.width * reveal.value) {
                    drawPath(g.area, Brush.verticalGradient(listOf(p.accent.copy(alpha = 0.30f), p.accent.copy(alpha = 0.03f)), startY = g.top, endY = g.base))
                    drawPath(g.line, p.accent, style = Stroke(width = 2.5f * dp, cap = StrokeCap.Round, join = StrokeJoin.Round))
                    // a filled dot where money comes in, a hollow one where it goes out
                    for (i in stops) if (i >= 0) {
                        val o = Offset(g.x(i), g.y(c.days[i].v))
                        val up = c.days[i].v > (if (i == 0) c.now.v else c.days[i - 1].v)
                        drawCircle(if (up) p.sheet else p.accent, 6 * dp, o)
                        drawCircle(if (up) p.accent else p.sheet, if (up) 4.5f * dp else 4 * dp, o)
                    }
                }
                val lowY = g.y(c.days[c.low.coerceIn(0, last)].v)
                val under = g.base - lowY >= 26 * dp
                words("Lowest ${c.lowText}", g.x(c.low), if (under) lowY + 7 * dp else lowY - 26 * dp, if (c.days[c.low.coerceIn(0, last)].v < c.buffer) p.alert else p.ink)
                words("Now", 0f, g.base + 6 * dp, p.ink3, 0f)
                words(c.end, size.width, g.base + 6 * dp, p.ink3, 1f)
                for ((i, day) in c.paydays) {
                    words("Payday", g.x(i), 0f, p.ink2)
                    if (g.x(i) > 72 * dp && g.x(i) < size.width - 84 * dp) words(day, g.x(i), g.base + 6 * dp, p.ink3)
                }
                // the day you're on
                drawLine(p.ink, Offset(dotX, g.top - 14 * dp), Offset(dotX, dotY), strokeWidth = 1.5f * dp)
                drawCircle(p.ink.copy(alpha = 0.14f), 13 * dp, Offset(dotX, dotY))
                drawCircle(p.sheet, 8 * dp, Offset(dotX, dotY))
                drawCircle(p.ink, 6 * dp, Offset(dotX, dotY))
            }
        }
        Spacer(Modifier.height(S.s))
        androidx.compose.material3.HorizontalDivider(thickness = 1.dp, color = p.line)
        Column(Modifier.fillMaxWidth().animateContentSize(Springs.move()).heightIn(min = 66.dp).padding(top = S.s)) {
            d.items.forEach { m ->
                val row = Modifier.fillMaxWidth().then(if (m.card != null) Modifier.pressable { go("cards:${m.card}") } else Modifier).padding(vertical = 9.dp)
                Row(row, verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(8.dp).clip(CircleShape).background(if (m.into) p.accent else p.ink3))
                    Spacer(Modifier.width(S.m))
                    Text(m.title, style = Type.body, color = p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                    Spacer(Modifier.width(S.s))
                    Text(m.text, style = Type.amount, color = if (m.into) p.accent else p.ink)
                }
            }
            if (d.note.isNotEmpty()) Text(d.note, style = Type.small, color = p.ink2)
            if (sel < 0) Text("Slide along the graph to see any day.", style = Type.small, color = p.ink3, modifier = Modifier.padding(top = S.xs))
        }
    }
}

/** A round arrow button beside the graph's figure. */
@Composable
private fun Step(icon: String, desc: String, enabled: Boolean, onClick: () -> Unit) {
    val p = P
    Box(Modifier.size(44.dp).pressable(enabled = enabled, onClick = onClick).semantics { contentDescription = desc }.clip(CircleShape).border(1.dp, p.line2, CircleShape),
        contentAlignment = Alignment.Center) { Icon(icon, size = 18.dp, color = if (enabled) p.ink else p.line2, stroke = 2f) }
}

/** Where everything on the graph goes: "now" at the left edge, then the days evenly; the line steps with soft corners. */
private class Graph(private val c: Chart, w: Float, private val dp: Float) {
    val top = 34 * dp
    val base = 164 * dp
    val right = w - 8 * dp
    private val x0 = 8 * dp
    private val x1 = 26 * dp
    private val n = (c.days.size - 1).coerceAtLeast(1)
    private val hi = maxOf(c.now.v, c.days.maxOfOrNull { it.v } ?: 0.0, 1.0)
    private val lo = minOf(0.0, c.now.v, c.days.minOfOrNull { it.v } ?: 0.0)
    private val moves = c.days.indices.filter { c.days[it].items.isNotEmpty() }
    fun x(d: Int): Float = if (d < 0) x0 else x1 + d.toFloat() / n * (right - x1)
    fun y(v: Double): Float = base - ((v - lo) / (hi - lo)).toFloat() * (base - top)
    /** The day under a finger. A day when money moves pulls it in a little. */
    fun dayAt(px: Float): Int {
        if (px < (x0 + x1) / 2) return -1
        val near = moves.minByOrNull { abs(x(it) - px) }
        if (near != null && abs(x(near) - px) < 9 * dp) return near
        return ((px - x1) / (right - x1) * n).roundToInt().coerceIn(0, c.days.lastIndex)
    }
    val line = Path()
    val area = Path()
    init {
        var px = x0; var py = y(c.now.v)
        line.moveTo(px, py)
        moves.forEachIndexed { i, d ->
            val nx = x(d); val ny = y(c.days[d].v); val after = if (i < moves.lastIndex) x(moves[i + 1]) else right
            val r = minOf(6 * dp, abs(ny - py) / 2, minOf((nx - px) / 2, (after - nx) / 2)).coerceAtLeast(0f)
            val s = if (ny >= py) 1f else -1f
            line.lineTo(nx - r, py); line.quadraticTo(nx, py, nx, py + s * r)
            line.lineTo(nx, ny - s * r); line.quadraticTo(nx, ny, nx + r, ny)
            px = nx; py = ny
        }
        line.lineTo(right, py)
        area.addPath(line); area.lineTo(right, base); area.lineTo(x0, base); area.close()
    }
}

/** What's coming: three days at first, the rest a tap away. */
@Composable
private fun ComingUp(days: List<Day>, go: (String) -> Unit) {
    val p = P
    var more by rememberSaveable { mutableStateOf(false) }
    Panel("Coming up") {
        days.forEachIndexed { k, d ->
            val body = @Composable {
                Column {
                    if (k > 0) androidx.compose.material3.HorizontalDivider(thickness = 1.dp, color = p.line)
                    Row(Modifier.fillMaxWidth().padding(start = S.l, end = S.l, top = S.m, bottom = 2.dp)) {
                        Text(d.left, style = Type.eyebrow, color = p.ink, modifier = Modifier.weight(1f))
                        Text(d.right, style = Type.small, color = p.ink3)
                    }
                    d.items.forEach { e ->
                        ListRow(e.title, e.detail, value = e.amt, tone = e.tone, soft = e.soft, lead = { Dot(e.dot) },
                            onClick = if (e.card != null) ({ go("cards:${e.card}") }) else null)
                    }
                }
            }
            if (k < 3) body() else AnimatedVisibility(more, enter = expandVertically(Springs.move()) + fadeIn(), exit = shrinkVertically(Springs.move()) + fadeOut()) { body() }
        }
        if (days.size > 3) {
            androidx.compose.material3.HorizontalDivider(thickness = 1.dp, color = p.line)
            Text(if (more) "Show fewer" else "${days.size - 3} more ${if (days.size - 3 == 1) "day" else "days"}",
                style = Type.bodyStrong, color = p.accent,
                modifier = Modifier.fillMaxWidth().pressable { more = !more }.padding(S.l))
        }
    }
}

/** How Safe to spend is worked out: the engine's own sentence and every line that goes into it. */
@Composable
fun ExplainSheet(h: Hero) {
    val p = P
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xxl)) {
        Text("How it's worked out", style = Type.title, color = p.ink)
        Spacer(Modifier.height(S.s))
        Text(h.explain, style = Type.body, color = p.ink2)
        Spacer(Modifier.height(S.l))
        Panel(null) {
            h.rows.forEachIndexed { i, r ->
                if (i > 0) Divider()
                ListRow(r.title, r.detail, value = r.text, tone = r.tone)
            }
        }
    }
}
