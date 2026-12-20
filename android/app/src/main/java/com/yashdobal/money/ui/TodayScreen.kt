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
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- what Today shows (rust/mobile/src/views.rs today()) ---------------- */

data class HeroRow(val title: String, val detail: String, val text: String, val tone: String, val total: Boolean)
data class Tile(val label: String, val value: String, val sub: String)
data class Chart(val from: Long, val to: Long, val start: Double, val buffer: Double, val pts: List<Pair<Long, Double>>,
                 val low: Pair<Long, Double>, val lowText: String, val lowDay: String, val paydays: List<Long>)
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

fun parseToday(o: JSONObject): Today {
    val h = o.getJSONObject("hero")
    val c = h.optJSONObject("chart")
    val pair = { a: JSONArray -> a.getLong(0) to a.getDouble(1) }
    return Today(
        date = o.s("date"),
        hero = Hero(
            ok = h.optBoolean("ok"), value = h.optDouble("value", 0.0), text = h.s("text"), line = h.s("line"), tone = h.s("tone"), explain = h.s("explain"),
            rows = h.optJSONArray("rows").map { HeroRow(it.s("title"), it.s("detail"), it.s("text"), it.s("tone"), it.optBoolean("total")) },
            tiles = h.optJSONArray("tiles").map { Tile(it.s("label"), it.s("value"), it.s("sub")) },
            chart = c?.let { ch ->
                val pts = ch.getJSONArray("pts")
                Chart(ch.getLong("from"), ch.getLong("to"), ch.optDouble("start"), ch.optDouble("buffer"), (0 until pts.length()).map { pair(pts.getJSONArray(it)) },
                    pair(ch.getJSONArray("low")), ch.s("lowText"), ch.s("lowDay"), ch.getJSONArray("paydays").let { a -> (0 until a.length()).map { a.getLong(it) } })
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
        Rise(0, "today-hero") { HeroBlock(t.hero, explain) }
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
private fun HeroBlock(h: Hero, explain: () -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Safe to spend until payday", style = Type.eyebrow, color = p.ink2, modifier = Modifier.weight(1f))
            Row(Modifier.pressable(onClick = explain).padding(S.xs), verticalAlignment = Alignment.CenterVertically) {
                Text("How?", style = Type.small, color = p.accent)
                Spacer(Modifier.width(4.dp))
                Icon("info", size = 16.dp, color = p.accent)
            }
        }
        Spacer(Modifier.height(S.s))
        if (h.ok) {
            RollingAmount(h.value, Type.display, color = if (h.value < 0) p.alert else p.ink)
            Spacer(Modifier.height(S.s))
            Text(h.line, style = Type.body, color = toneColor(p, h.tone).let { if (h.tone.isEmpty()) p.ink2 else it })
            if (h.chart != null) { Spacer(Modifier.height(S.l)); ForecastChart(h.chart) }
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

/** The bank balance day by day until the salary after next: a step at each date money moves, the buffer as a dashed
 *  line, paydays as ticks, and the lowest point marked. It draws itself in from the left once. */
@Composable
private fun ForecastChart(c: Chart) {
    val p = P
    val reveal = remember { Animatable(0f) }
    LaunchedEffect(c) { reveal.snapTo(0f); reveal.animateTo(1f, Springs.move()) }
    Column {
        Canvas(Modifier.fillMaxWidth().height(96.dp)) {
            val span = (c.to - c.from).coerceAtLeast(1).toFloat()
            val vals = c.pts.map { it.second } + c.start + c.buffer + 0.0
            val hi = vals.max(); val lo = vals.min()
            val range = (hi - lo).takeIf { it > 0 } ?: 1.0
            fun x(t: Long) = ((t - c.from) / span).coerceIn(0f, 1f) * size.width
            fun y(v: Double) = (size.height - 6.dp.toPx()) * (1f - ((v - lo) / range).toFloat()) + 3.dp.toPx()
            // paydays
            for (d in c.paydays) drawLine(p.line2, Offset(x(d), 0f), Offset(x(d), size.height), strokeWidth = 1.dp.toPx())
            // the buffer you keep
            if (c.buffer > 0) drawLine(p.ink3, Offset(0f, y(c.buffer)), Offset(size.width, y(c.buffer)), strokeWidth = 1.dp.toPx(),
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())))
            // the balance as steps
            val line = Path(); val area = Path()
            var lastY = y(c.start)
            line.moveTo(0f, lastY); area.moveTo(0f, size.height); area.lineTo(0f, lastY)
            for ((t, v) in c.pts) {
                val px = x(t); val py = y(v)
                line.lineTo(px, lastY); line.lineTo(px, py)
                area.lineTo(px, lastY); area.lineTo(px, py)
                lastY = py
            }
            line.lineTo(size.width, lastY); area.lineTo(size.width, lastY); area.lineTo(size.width, size.height); area.close()
            clipRect(right = size.width * reveal.value) {
                drawPath(area, Brush.verticalGradient(listOf(p.accent.copy(alpha = 0.16f), p.accent.copy(alpha = 0f))))
                drawPath(line, p.accent, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
                drawCircle(if (c.low.second < c.buffer) p.alert else p.ink, radius = 3.5.dp.toPx(), center = Offset(x(c.low.first), y(c.low.second)))
            }
        }
        Spacer(Modifier.height(6.dp))
        Text("Lowest ${c.lowText} on ${c.lowDay}", style = Type.small, color = p.ink3)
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
