package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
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
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- what Spending shows (rust/mobile/src/views.rs spend()) ---------------- */

data class Piece(val name: String, val share: Double, val short: String)
data class Pay(val id: String, val title: String, val detail: String, val text: String)
data class CatRow(val name: String, val text: String, val pct: String, val bar: Double, val n: String, val items: List<Pay>, val more: String, val limit: Limit?)
/** A category's monthly limit: "82% of ₹10,000", how much of it is used (0 to 1) and its colour. */
data class Limit(val text: String, val share: Double, val tone: String)
data class BackRow(val icon: String, val title: String, val detail: String, val text: String)
data class Payee(val name: String, val cat: String, val detail: String, val text: String)
data class Bar(val ym: String, val label: String, val amt: Double, val text: String, val cur: Boolean)
data class Spend(
    val ym: String, val name: String, val empty: Boolean, val months: List<Opt>, val total: Double, val totalText: String,
    val ring: List<Piece>, val perDay: Pair<String, String>, val biggest: Triple<String, String, String>?,
    val vsLabel: String, val vsPct: String?, val vsUp: Boolean, val vsDown: Boolean, val vsSub: String,
    val cats: List<CatRow>, val back: List<BackRow>, val payees: List<Payee>, val bars: List<Bar>, val avg: Double?, val avgText: String?,
    val canLimit: Boolean = false, val limits: Int = 0,
)

private fun JSONObject.s(k: String) = if (isNull(k)) "" else optString(k)
private fun <T> JSONArray?.map(f: (JSONObject) -> T): List<T> = if (this == null) emptyList() else (0 until length()).map { f(getJSONObject(it)) }

fun parseSpend(o: JSONObject): Spend {
    val vs = o.getJSONObject("vs")
    val pill = vs.optJSONObject("pill")
    val six = o.getJSONObject("six")
    return Spend(
        ym = o.s("ym"), name = o.s("name"), empty = o.optBoolean("empty"),
        months = o.optJSONArray("months").map { Opt(it.s("ym"), it.s("label")) },
        total = o.optDouble("total", 0.0), totalText = o.s("totalText"),
        ring = o.optJSONArray("ring").map { Piece(it.s("name"), it.optDouble("share"), it.s("short")) },
        perDay = o.getJSONObject("perDay").let { it.s("text") to it.s("sub") },
        biggest = o.optJSONObject("biggest")?.let { Triple(it.s("id"), it.s("text"), it.s("sub")) },
        vsLabel = vs.s("label"), vsPct = pill?.s("pct"), vsUp = pill?.optBoolean("up") ?: false, vsDown = pill?.optBoolean("down") ?: false, vsSub = vs.s("sub"),
        cats = o.optJSONArray("cats").map { c ->
            CatRow(c.s("name"), c.s("text"), c.s("pct"), c.optDouble("bar"), c.s("n"),
                c.optJSONArray("items").map { Pay(it.s("id"), it.s("title"), it.s("detail"), it.s("text")) }, c.s("more"),
                c.optJSONObject("limit")?.let { Limit(it.s("text"), it.optDouble("share"), it.s("tone")) })
        },
        back = o.optJSONArray("back").map { BackRow(it.s("icon"), it.s("title"), it.s("detail"), it.s("text")) },
        payees = o.optJSONArray("payees").map { Payee(it.s("name"), it.s("cat"), it.s("detail"), it.s("text")) },
        bars = six.optJSONArray("bars").map { Bar(it.s("ym"), it.s("label"), it.optDouble("amt"), it.s("text"), it.optBoolean("cur")) },
        avg = if (six.isNull("avg")) null else six.optDouble("avg"), avgText = if (six.isNull("avgText")) null else six.s("avgText"),
        canLimit = o.optBoolean("canLimit"), limits = o.optInt("limits"),
    )
}

/* ---------------- the screen ---------------- */

/**
 * Spending: pick a month; the month as a ring of categories with its total in the middle; the month in three figures
 * (a day, the biggest, against the month before); the categories, each opening to its payments; where it went; and
 * six months as bars (tap one to see that month). The blocks stay put when the month changes: figures roll, the ring
 * unfolds again and the bars grow to their new lengths.
 */
@Composable
fun SpendScreen(s: Spend, pick: (String) -> Unit, limits: () -> Unit = {}, openPay: (String) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth().padding(bottom = S.xxl)) {
        Rise(0, "spend-months") { ChipLine(s.months, s.ym) { pick(it) } }
        Spacer(Modifier.height(S.l))
        Column(Modifier.padding(horizontal = S.page), verticalArrangement = Arrangement.spacedBy(S.xl)) {
            Rise(1, "spend-ring") { RingBlock(s) }
            Rise(2, "spend-stats") { Stats(s, openPay) }
            Rise(3, "spend-cats") {
                if (s.empty) Panel("Categories") { Text("Nothing spent in ${s.name} yet.", style = Type.body, color = p.ink2, modifier = Modifier.padding(S.l)) }
                else Categories(s, limits, openPay)
            }
            if (s.payees.isNotEmpty()) Rise(4, "spend-payees") {
                Panel("Where it went") {
                    s.payees.forEachIndexed { i, py ->
                        if (i > 0) Divider()
                        ListRow(py.name, py.detail, py.text, lead = { CatIcon(py.cat) })
                    }
                }
            }
            Rise(5, "spend-six") { SixMonths(s, pick) }
        }
    }
}

/** The ring with the month's total in it, and a key under it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RingBlock(s: Spend) {
    val p = P
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(244.dp).semantics { contentDescription = "${s.totalText} spent in ${s.name}" }, contentAlignment = Alignment.Center) {
            Ring(s.ring, s.ym)
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(s.name.uppercase(), style = Type.eyebrow, color = p.ink3)
                RollingAmount(s.total, Type.title.copy(fontSize = 40.sp, lineHeight = 44.sp))
                Text("spent", style = Type.small, color = p.ink3)
            }
        }
        if (s.ring.isNotEmpty()) {
            Spacer(Modifier.height(S.l))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(S.l, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(S.s), modifier = Modifier.fillMaxWidth()) {
                s.ring.forEach { pc ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(9.dp).clip(CircleShape).background(catHue(p, pc.name)))
                        Spacer(Modifier.width(6.dp))
                        Text(pc.short, style = Type.small, color = p.ink2)
                        Spacer(Modifier.width(4.dp))
                        Text("${Math.round(pc.share * 100)}%", style = Type.small.copy(fontWeight = FontWeight(650), fontFeatureSettings = "tnum"), color = p.ink)
                    }
                }
            }
        }
    }
}

/**
 * The ring: a thick round-ended piece for each category with a gap between each. Every piece is wide enough to see (the
 * bigger ones give up the room); the ring unfolds clockwise from the top when a month opens.
 */
@Composable
private fun Ring(pieces: List<Piece>, key: String) {
    val p = P
    val grow = remember { Animatable(0f) }
    LaunchedEffect(key) { grow.snapTo(0f); grow.animateTo(1f, Springs.roll()) }
    val hues = pieces.map { catHue(p, it.name) }
    Canvas(Modifier.fillMaxSize()) {
        val t = 26.dp.toPx()
        val r = (size.minDimension - t) / 2f
        val deg = { px: Float -> (px / r) * (180f / Math.PI.toFloat()) }
        val tl = Offset(center.x - r, center.y - r)
        val box = Size(r * 2, r * 2)
        if (pieces.isEmpty()) { drawCircle(p.fill, r, style = Stroke(t)); return@Canvas }
        if (pieces.size == 1) { drawArc(hues[0], -90f, 360f * grow.value, false, tl, box, style = Stroke(t, cap = StrokeCap.Butt)); return@Canvas }
        val gap = deg(5.dp.toPx())
        val cap = deg(t)                 // the two round ends together
        val min = gap + cap + 1f
        // shares → spans, with the smallest pieces raised to the minimum
        var spans = pieces.map { (it.share * 360).toFloat() }
        repeat(pieces.size) {
            val small = spans.map { it < min - 1e-3f }
            if (small.none { it }) return@repeat
            val fixed = small.count { it } * min
            val rest = pieces.filterIndexed { i, _ -> !small[i] }.sumOf { it.share }.toFloat()
            if (rest <= 0f) return@repeat
            spans = pieces.mapIndexed { i, pc -> if (small[i]) min else (pc.share.toFloat() / rest) * (360f - fixed) }
        }
        val k = grow.value
        var a = -90f
        spans.forEachIndexed { i, span ->
            val sweep = (span - gap - cap).coerceAtLeast(0.1f)
            drawArc(hues[i], a + (gap + cap) / 2f, sweep * k, false, tl, box, style = Stroke(t, cap = StrokeCap.Round))
            a += span * k
        }
    }
}

/** The month in three figures. */
@Composable
private fun Stats(s: Spend, openPay: (String) -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(S.s)) {
        SmallStat("Per day", s.perDay.first, s.perDay.second, Modifier.weight(1f))
        val b = s.biggest
        SmallStat("Biggest", b?.second ?: "—", b?.third ?: "nothing yet", Modifier.weight(1f), onClick = b?.let { { openPay(it.first) } })
        Column(Modifier.weight(1f).clip(Round).background(p.sheet).border(1.dp, p.line, Round).padding(S.m), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(s.vsLabel, style = Type.small, color = p.ink2)
            if (s.vsPct != null) {
                val tone = if (s.vsUp) "warn" else if (s.vsDown) "pos" else ""
                Box(Modifier.padding(vertical = 4.dp).clip(RoundedCornerShape(50)).background(toneSoft(p, tone)).padding(horizontal = 10.dp, vertical = 3.dp)) {
                    Text((if (s.vsUp) "↑ " else if (s.vsDown) "↓ " else "") + s.vsPct, style = Type.amount, color = toneColor(p, tone).let { if (tone.isEmpty()) p.ink else it })
                }
            } else SerifAmount("—", Type.figure.copy(fontSize = 24.sp))
            Text(s.vsSub, style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun SmallStat(label: String, value: String, sub: String, modifier: Modifier, onClick: (() -> Unit)? = null) {
    val p = P
    Column(modifier.clip(Round).background(p.sheet).border(1.dp, p.line, Round).then(if (onClick != null) Modifier.pressable(onClick = onClick) else Modifier).padding(S.m),
        verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, style = Type.small, color = p.ink2)
        SerifAmount(value, Type.figure.copy(fontSize = 24.sp, lineHeight = 30.sp))
        Text(sub, style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** The categories, biggest first; tap one to see its payments. */
@Composable
private fun Categories(s: Spend, limits: () -> Unit, openPay: (String) -> Unit) {
    val p = P
    var open by rememberSaveable(s.ym) { mutableStateOf<String?>(null) }
    Panel("Categories", trailing = if (s.canLimit) { { LinkButton(if (s.limits > 0) "Limits" else "Set limits", onClick = limits) } } else null) {
        s.cats.forEachIndexed { i, c ->
            if (i > 0) Divider()
            Column(Modifier.fillMaxWidth().animateContentSize(Springs.move())) {
                Row(Modifier.fillMaxWidth().pressable { open = if (open == c.name) null else c.name }.padding(horizontal = S.l, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    CatIcon(c.name)
                    Spacer(Modifier.width(S.m))
                    Column(Modifier.weight(1f)) {
                        Text(c.name, style = Type.body, color = p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Spacer(Modifier.height(6.dp))
                        // with a limit, the bar is how much of it is used
                        val l = c.limit
                        if (l == null) GrowBar(c.bar.toFloat(), catHue(p, c.name), "${s.ym}-${c.name}", i)
                        else {
                            GrowBar(l.share.toFloat(), if (l.tone.isEmpty()) catHue(p, c.name) else toneColor(p, l.tone), "${s.ym}-${c.name}-limit", i)
                            Text(l.text, style = Type.small, color = if (l.tone.isEmpty()) p.ink3 else toneColor(p, l.tone), modifier = Modifier.padding(top = 4.dp))
                        }
                    }
                    Spacer(Modifier.width(S.m))
                    Column(horizontalAlignment = Alignment.End) {
                        Text(c.text, style = Type.amount, color = p.ink)
                        Text(c.pct, style = Type.small, color = p.ink3)
                    }
                    val turn by animateFloatAsState(if (open == c.name) 90f else 0f, Springs.move(), label = "chev")
                    Spacer(Modifier.width(S.s))
                    Icon("chev", size = 16.dp, color = p.ink3, modifier = Modifier.graphicsLayer { rotationZ = turn })
                }
                AnimatedVisibility(open == c.name, enter = expandVertically(Springs.move()) + fadeIn(), exit = shrinkVertically(Springs.move()) + fadeOut()) {
                    Column(Modifier.fillMaxWidth().background(p.fill.copy(alpha = 0.5f)).padding(vertical = S.xs)) {
                        Text(c.n, style = Type.eyebrow, color = p.ink3, modifier = Modifier.padding(start = 64.dp, top = S.s, bottom = S.xs))
                        c.items.forEach { x -> PayLine(x) { openPay(x.id) } }
                        if (c.more.isNotEmpty()) Text("and ${c.more}", style = Type.small, color = p.ink3, modifier = Modifier.padding(start = 64.dp, top = S.xs, bottom = S.s))
                    }
                }
            }
        }
        s.back.forEach { b ->
            Divider()
            ListRow(b.title, b.detail, b.text, tone = "pos", lead = { CatIcon(b.icon) })
        }
    }
}

@Composable
private fun PayLine(x: Pay, onClick: () -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth().pressable(onClick = onClick).padding(start = 64.dp, end = S.l, top = 10.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(x.title, style = Type.body, color = p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(x.detail, style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.width(S.m))
        Text(x.text, style = Type.amount, color = p.ink2)
    }
}

/** A thin bar that grows to its length, one after another down the list. */
@Composable
private fun GrowBar(frac: Float, color: androidx.compose.ui.graphics.Color, key: String, i: Int) {
    val p = P
    val a = remember { Animatable(0f) }
    LaunchedEffect(key, frac) { kotlinx.coroutines.delay(60L + 36L * i); a.animateTo(frac.coerceIn(0.02f, 1f), Springs.move()) }
    Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(50)).background(p.fill)) {
        Box(Modifier.fillMaxWidth(a.value).fillMaxHeight().clip(RoundedCornerShape(50)).background(color))
    }
}

/** Six months as bars, the month you're looking at lit, the average as a dashed line. Tap a bar to see that month. */
@Composable
private fun SixMonths(s: Spend, pick: (String) -> Unit) {
    val p = P
    val max = (s.bars.maxOfOrNull { it.amt } ?: 0.0).coerceAtLeast(s.avg ?: 0.0).coerceAtLeast(1.0)
    Panel("Six months", trailing = { if (s.avgText != null) Text("average ${s.avgText}", style = Type.small, color = p.ink3) }) {
        Box(Modifier.fillMaxWidth().padding(horizontal = S.m, vertical = S.l)) {
            val area = 132.dp
            // the average behind the bars, so it never runs through their figures
            val avg = s.avg
            if (avg != null) {
                Canvas(Modifier.fillMaxWidth().height(area + 20.dp)) {
                    val y = size.height - (area.toPx() * (avg / max).toFloat())
                    drawLine(p.ink3, Offset(0f, y), Offset(size.width, y), strokeWidth = 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f)))
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(S.s)) {
                s.bars.forEachIndexed { i, b ->
                    val h = remember { Animatable(0f) }
                    LaunchedEffect(b.ym, b.amt) { kotlinx.coroutines.delay(30L * i); h.animateTo((b.amt / max).toFloat(), Springs.move()) }
                    Column(Modifier.weight(1f).pressable { pick(b.ym) }, horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.height(area + 20.dp).fillMaxWidth(), contentAlignment = Alignment.BottomCenter) {
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(b.text, style = Type.small.copy(fontSize = 11.sp, fontWeight = if (b.cur) FontWeight(700) else FontWeight(500)),
                                    color = if (b.cur) p.ink else p.ink3, maxLines = 1, textAlign = TextAlign.Center,
                                    modifier = Modifier.clip(RoundedCornerShape(50)).background(p.sheet).padding(horizontal = 4.dp))
                                Spacer(Modifier.height(4.dp))
                                Box(Modifier.width(30.dp).height(area * h.value.coerceAtLeast(0.015f)).clip(RoundedCornerShape(topStart = 8.dp, topEnd = 8.dp, bottomStart = 3.dp, bottomEnd = 3.dp))
                                    .background(if (b.cur) p.accent else p.line2))
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(b.label, style = Type.small, color = if (b.cur) p.ink else p.ink3)
                    }
                }
            }
        }
    }
}

/** A monthly limit for each kind of spending: all in one list, saved together. An empty box is no limit. */
@Composable
fun LimitsSheet(d: JSONObject, save: Save) {
    val p = P
    val rows = d.objs("rows")
    val vals = remember { androidx.compose.runtime.mutableStateMapOf<String, String>().apply { rows.forEach { put(it.str("cat"), it.str("limit")) } } }
    var err by remember { mutableStateOf<String?>(null) }
    val shape = RoundedCornerShape(12.dp)
    SheetBody("Monthly limits") {
        Note(d.str("about"))
        Spacer(Modifier.height(S.s))
        rows.forEach { r ->
            val cat = r.str("cat")
            Row(Modifier.fillMaxWidth().padding(vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
                CatIcon(cat)
                Spacer(Modifier.width(S.m))
                Column(Modifier.weight(1f)) {
                    Text(cat, style = Type.body, color = p.ink)
                    Text(r.str("detail"), style = Type.small, color = p.ink3)
                }
                Spacer(Modifier.width(S.s))
                Row(Modifier.width(112.dp).height(44.dp).clip(shape).border(1.dp, p.line2, shape).padding(horizontal = S.m), verticalAlignment = Alignment.CenterVertically) {
                    Text("₹", style = Type.amount, color = p.ink3)
                    Spacer(Modifier.width(4.dp))
                    Box(Modifier.weight(1f)) {
                        val v = vals[cat].orEmpty()
                        if (v.isEmpty()) Text("none", style = Type.amount, color = p.ink3)
                        androidx.compose.foundation.text.BasicTextField(v, { t -> vals[cat] = t.filter { it.isDigit() }.take(8); err = null }, singleLine = true,
                            textStyle = Type.amount.copy(color = p.ink), cursorBrush = androidx.compose.ui.graphics.SolidColor(p.accent),
                            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Number),
                            modifier = Modifier.fillMaxWidth().semantics { contentDescription = "Limit for $cat" })
                    }
                }
            }
        }
        err?.let { Text(it, style = Type.small, color = p.alert, modifier = Modifier.padding(top = S.s)) }
        Spacer(Modifier.height(S.l))
        Primary("Save limits") {
            val all = JSONObject().apply { vals.forEach { (k, v) -> put(k, v) } }
            save("setLimits", JSONObject().put("all", all)) { r -> err = r.error }
        }
    }
}
