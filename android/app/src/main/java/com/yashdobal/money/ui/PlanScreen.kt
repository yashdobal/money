package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** The colour of a part of the salary: EMIs, family, SIP, emergency fund, card bills, yours; "ink" for the salary. */
fun partColor(p: Palette, kind: String): Color {
    val c = when (kind) {
        "emi" -> Color(0xFFB5523B); "family" -> Color(0xFFB98A2E); "sip" -> Color(0xFF3C8AA0); "ef" -> Color(0xFF7D62A8)
        "card" -> Color(0xFF5A6FB8); "yours" -> return p.accent; "ink" -> return p.ink; else -> Color(0xFFA39C8E)
    }
    return if (p.dark) lerp(c, Color.White, 0.2f) else c
}

/** What Plan can ask of the app: a slider moving (`drag`, shown at once, not saved) and let go (`set`, saved). */
class PlanActions(
    val drag: (String, Double) -> Unit,
    val set: (String, Double) -> Unit,
    val view: (String) -> Unit,
    val change: (String, JSONObject) -> Unit,
    val open: (String) -> Unit,
    val web: (String) -> Unit,
)

/**
 * Plan: the salary planner (split each salary with sliders), then where it goes, the next five weeks, goals, EMIs and
 * subscriptions, each folded to one line until you tap it. Every figure and sentence is the engine's ("plan").
 */
@Composable
fun PlanScreen(d: JSONObject, a: PlanActions) {
    val f = d.optJSONObject("folds")
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl), verticalArrangement = Arrangement.spacedBy(S.m)) {
        d.optJSONObject("planner")?.let { Rise(0, "plan-planner") { Planner(it, a) } }
        d.optJSONObject("flow")?.let { Rise(1, "plan-flow") { Fold("flow", "Where it goes", f) { Flow(it) } } }
        d.optJSONObject("calendar")?.let { Rise(2, "plan-cal") { Fold("cal", "Calendar", f) { Calendar(it) } } }
        d.optJSONObject("goals")?.let { Rise(3, "plan-goals") { Fold("goals", "Goals", f, loose = true) { Goals(it, a) } } }
        Rise(4, "plan-emis") { Fold("emis", "EMIs", f) { Emis(d.optJSONArray("emis")?.objList().orEmpty()) } }
        d.optJSONObject("subs")?.let { Rise(5, "plan-subs") { Fold("subs", "Subscriptions", f, loose = true) { Subs(it, a) } } }
    }
}

/* ---------------- the salary planner ---------------- */

@Composable
private fun Planner(pl: JSONObject, a: PlanActions) {
    val p = P
    if (pl.optBoolean("setUp")) {
        Panel("Your salary") {
            Column(Modifier.padding(S.l)) {
                Text("Set your monthly take-home pay and the planner splits each salary for you.", style = Type.body, color = p.ink2)
                Spacer(Modifier.height(S.l))
                Primary("Set take-home pay") { a.web("plan?sheet=salary") }
            }
        }
        return
    }
    Column(Modifier.fillMaxWidth().clip(Round).background(p.sheet).border(1.dp, p.line, Round).padding(S.l)) {
        Row(verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Text("SALARY PLANNER", style = Type.eyebrow, color = p.ink3)
                Text(pl.str("title"), style = Type.figure, color = p.ink)
            }
            Tag(pl.str("chip"), pl.str("tone"))
        }
        val views = pl.opts("views")
        if (views.isNotEmpty()) { Spacer(Modifier.height(S.m)); Seg(views, pl.str("view")) { a.view(it) } }
        Spacer(Modifier.height(S.m))
        Text(pl.str("note"), style = Type.small, color = p.ink2)
        pl.optJSONObject("salary")?.let { PlanSlider(it, a) }
        // your bank balance counts too: what you don't spend before payday adds to it
        pl.objs("bank").forEach { b ->
            Row(Modifier.fillMaxWidth().padding(vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
                Swatch(if (b.optBoolean("out")) p.line2 else p.accent)
                Column(Modifier.weight(1f).padding(end = S.m)) {
                    Text(b.str("title"), style = Type.body, color = p.ink)
                    Text(b.str("detail"), style = Type.small, color = p.ink3)
                }
                Text(b.str("text"), style = Type.amount, color = p.ink)
            }
        }
        val fixed = pl.objs("fixed")
        fixed.forEach { f ->
            Row(Modifier.fillMaxWidth().padding(vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
                Swatch(partColor(p, "emi"))
                Column(Modifier.weight(1f)) {
                    Text(f.str("title"), style = Type.body, color = p.ink)
                    Text(f.str("detail"), style = Type.small, color = p.ink3)
                }
                Text(f.str("text"), style = Type.amount, color = p.ink)
            }
        }
        pl.strOrNull("left")?.let { left ->
            Row(Modifier.fillMaxWidth().padding(vertical = S.s).clip(RoundedCornerShape(12.dp)).background(p.fill).padding(S.m)) {
                Text("Left to split", style = Type.small, color = p.ink2, modifier = Modifier.weight(1f))
                Text(left, style = Type.amount, color = p.ink)
            }
        }
        Text("Split it", style = Type.heading, color = p.ink, modifier = Modifier.padding(top = S.l))
        pl.objs("sliders").forEach { PlanSlider(it, a) }
        val cards = pl.objs("cards")
        if (pl.str("cardsNote").isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(top = S.l, bottom = 2.dp)) {
                Text("Card bills · paid from this salary", style = Type.heading, color = p.ink, modifier = Modifier.weight(1f))
                if (cards.isNotEmpty()) Text(pl.str("cardsTotal"), style = Type.amount, color = p.ink2)
            }
            Text(pl.str("cardsNote"), style = Type.small, color = p.ink2, modifier = Modifier.padding(bottom = S.s))
            // each card's line wraps (it can be long: the bill, its due day, what's coming back from others), and under a
            // part-paid amount sits the whole bill, "of ₹3,316"
            cards.forEach { c ->
                Row(Modifier.fillMaxWidth().padding(vertical = S.s), verticalAlignment = Alignment.Top) {
                    Box(Modifier.padding(top = 5.dp)) { Swatch(partColor(p, "card")) }
                    Column(Modifier.weight(1f).padding(end = S.m)) {
                        Text(c.str("title"), style = Type.body, color = p.ink)
                        Text(c.str("detail"), style = Type.small, color = p.ink3)
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text(c.str("text"), style = Type.amount, color = if (c.optBoolean("soft")) p.ink2 else p.ink)
                        c.strOrNull("of")?.takeIf { it.isNotEmpty() }?.let { Text(it, style = Type.small, color = p.ink3) }
                    }
                }
            }
        }
        pl.optJSONObject("yours")?.let { Yours(it) }
        Row(Modifier.fillMaxWidth().padding(top = S.s), verticalAlignment = Alignment.CenterVertically) {
            if (pl.optBoolean("edited")) LinkButton(pl.str("reset")) { a.change("planReset", JSONObject()) }
            Spacer(Modifier.weight(1f))
            LinkButton("Salary settings") { a.web("plan?sheet=salary") }
        }
    }
}

@Composable
private fun Swatch(c: Color) {
    Box(Modifier.padding(end = S.m).size(10.dp).clip(RoundedCornerShape(3.dp)).background(c))
}

/**
 * One slider: its label and why it is what it is, the amount (tap to type it), the share of the salary, and the
 * slider itself with a tick at the rule's amount. While you drag, the figures follow; it's saved when you let go.
 */
@Composable
private fun PlanSlider(s: JSONObject, a: PlanActions) {
    val p = P
    val k = s.str("k")
    val big = s.optBoolean("big")
    val v0 = s.optDouble("v", 0.0).toFloat()
    val max = s.optDouble("max", 1000.0).toFloat().coerceAtLeast(v0)
    val def = s.optDouble("def", 0.0).toFloat()
    var dragging by remember { mutableStateOf(false) }
    var v by remember { mutableFloatStateOf(v0) }
    if (!dragging && v != v0) v = v0
    var last by remember { mutableLongStateOf(0L) }
    var typing by remember { mutableStateOf(false) }
    val color = partColor(p, s.str("kind"))
    Column(Modifier.fillMaxWidth().padding(top = S.m)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (!big) Swatch(color)
            Column(Modifier.weight(1f)) {
                Text(s.str("label"), style = if (big) Type.bodyStrong else Type.body, color = p.ink)
                if (s.str("sub").isNotEmpty()) Text(s.str("sub"), style = Type.small, color = p.ink3)
            }
            Box(Modifier.clip(RoundedCornerShape(8.dp)).pressable { typing = true }.padding(horizontal = 6.dp, vertical = 2.dp)
                .semantics { contentDescription = "${s.str("label")} amount, tap to type it" }) {
                if (big) SerifAmount(rupees(v.toDouble()), Type.figure) else Text(rupees(v.toDouble()), style = Type.amount, color = p.ink)
            }
            if (!big) Text(if (dragging) pctOf(v, s) else s.str("pct"), style = Type.small, color = p.ink3, textAlign = TextAlign.End, modifier = Modifier.width(44.dp))
        }
        Box(Modifier.fillMaxWidth()) {
            // the rule's amount, as a small tick on the track
            if (def >= 1f && max > 0f) BoxWithConstraints(Modifier.fillMaxWidth().height(40.dp).padding(horizontal = 10.dp)) {
                Box(Modifier.offset(x = maxWidth * (def / max).coerceIn(0f, 1f) - 1.dp, y = 12.dp).width(2.dp).height(16.dp).background(p.line2))
            }
            Slider(v, { n ->
                dragging = true; v = n
                val t = System.currentTimeMillis()
                if (t - last > 80) { last = t; a.drag(k, Math.round(n).toDouble()) }
            }, valueRange = 0f..max, onValueChangeFinished = { a.set(k, Math.round(v).toDouble()); dragging = false },
                colors = SliderDefaults.colors(thumbColor = color, activeTrackColor = color, inactiveTrackColor = p.fill),
                modifier = Modifier.semantics { contentDescription = s.str("label") })
        }
    }
    if (typing) {
        var t by remember { mutableStateOf(Math.round(v0).toString()) }
        AlertDialog(onDismissRequest = { typing = false }, containerColor = p.sheet,
            title = { Text(s.str("label"), style = Type.heading, color = p.ink) },
            text = { InputField("Amount in rupees", t, numeric = true) { t = it } },
            confirmButton = { TextButton({ t.toDoubleOrNull()?.let { a.set(k, Math.round(it).toDouble()) }; typing = false }) { Text("Save", style = Type.bodyStrong, color = p.accent) } },
            dismissButton = { TextButton({ typing = false }) { Text("Cancel", style = Type.bodyStrong, color = p.ink2) } })
    }
}
private fun pctOf(v: Float, s: JSONObject): String {
    // while dragging, the share follows the finger (the salary stays as the engine last worked it out)
    val pct = s.str("pct").removeSuffix("%").toDoubleOrNull() ?: return ""
    val was = s.optDouble("v", 0.0)
    if (was < 1) return s.str("pct")
    val sal = was / (pct / 100.0)
    return if (sal > 0) "${Math.round(v / sal * 100)}%" else ""
}

/** Yours to spend: the figure, what it is of the salary, and the salary as one bar of its parts. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Yours(y: JSONObject) {
    val p = P
    val parts = y.objs("parts")
    val total = parts.sumOf { it.optDouble("v", 0.0).coerceAtLeast(0.0) }.coerceAtLeast(1.0)
    Column(Modifier.fillMaxWidth().padding(top = S.l).clip(RoundedCornerShape(16.dp)).background(p.accentSoft.copy(alpha = if (p.dark) 0.6f else 0.55f)).padding(S.l)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Yours to spend", style = Type.bodyStrong, color = p.ink)
                Text(y.str("sub"), style = Type.small, color = p.ink2)
            }
            SerifAmount(y.str("text"), Type.figure, color = if (y.optBoolean("over")) p.alert else p.ink)
        }
        Spacer(Modifier.height(S.m))
        Row(Modifier.fillMaxWidth().height(10.dp), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            parts.forEachIndexed { i, x ->
                val w = (x.optDouble("v", 0.0) / total).toFloat().coerceAtLeast(0.01f)
                val g = remember { Animatable(0f) }
                LaunchedEffect(Unit) { kotlinx.coroutines.delay(80L + i * 90L); g.animateTo(1f, Springs.move()) }
                Box(Modifier.weight(w).fillMaxHeight()) {
                    Box(Modifier.fillMaxWidth(g.value.coerceIn(0.01f, 1f)).fillMaxHeight().clip(RoundedCornerShape(3.dp)).background(partColor(p, x.str("kind"))))
                }
            }
        }
        Spacer(Modifier.height(S.s))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(S.m), verticalArrangement = Arrangement.spacedBy(S.xs)) {
            parts.forEach { x ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(8.dp).clip(CircleShape).background(partColor(p, x.str("kind"))))
                    Spacer(Modifier.width(4.dp))
                    Text("${x.str("name")} ${x.str("pct")}", style = Type.small, color = p.ink2)
                }
            }
        }
    }
}

/* ---------------- where it goes ---------------- */

/** The salary as one bar on the left, flowing out in ribbons to what it pays for. Tap one to pick it out. */
@Composable
private fun Flow(f: JSONObject) {
    val p = P
    val parts = f.objs("parts")
    if (parts.isEmpty()) return
    var sel by rememberSaveable { mutableStateOf(-1) }
    val total = f.optDouble("total", 1.0).coerceAtLeast(1.0)
    val n = parts.size
    val rowH = 46f
    val hDp = maxOf(200f, n * rowH)
    val grow = remember { Animatable(0f) }
    LaunchedEffect(Unit) { grow.animateTo(1f, Springs.roll()) }
    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(S.l)) {
            Text(f.str("lead"), style = Type.small, color = p.ink3)
            Spacer(Modifier.height(S.m))
            Row(Modifier.fillMaxWidth().height(hDp.dp)) {
                val density = LocalDensity.current
                Canvas(Modifier.weight(0.5f).fillMaxHeight()) {
                    val h = size.height; val w = size.width
                    val bar = 12.dp.toPx(); val nx = w - 10.dp.toPx(); val mx = (bar + nx) / 2
                    val avail = h * if (n > 1) 0.6f else 1f
                    val gap = if (n > 1) (h - avail) / (n - 1) else 0f
                    val hn = parts.map { (it.optDouble("v") / total * avail).toFloat().coerceAtLeast(3f) }
                    val scale = avail / hn.sum()
                    var s0 = 0f; var y = 0f
                    drawRoundRect(p.ink, Offset.Zero, Size(bar, h), CornerRadius(4.dp.toPx()))
                    parts.forEachIndexed { i, x ->
                        val hh = (x.optDouble("v") / total * h).toFloat(); val a0 = s0; val a1 = s0 + hh; s0 = a1
                        val nh = hn[i] * scale; val n0 = y; val n1 = y + nh; y = n1 + gap
                        val c = partColor(p, x.str("kind"))
                        val dim = if (sel >= 0 && sel != i) 0.25f else 1f
                        val k = grow.value
                        val path = Path().apply {
                            moveTo(bar, a0); cubicTo(mx, a0, mx, n0, bar + (nx - bar) * k, n0)
                            lineTo(bar + (nx - bar) * k, n1); cubicTo(mx, n1, mx, a1, bar, a1); close()
                        }
                        drawPath(path, Brush.horizontalGradient(listOf(p.ink.copy(alpha = 0.1f * dim), c.copy(alpha = 0.55f * dim)), startX = bar, endX = nx))
                        drawRoundRect(c.copy(alpha = dim), Offset(nx, n0), Size(10.dp.toPx(), (n1 - n0).coerceAtLeast(3f)), CornerRadius(3.dp.toPx()))
                    }
                }
                // the labels, each beside its ribbon's end
                Column(Modifier.weight(0.5f).fillMaxHeight().padding(start = S.s)) {
                    val hPx = with(density) { hDp.dp.toPx() }
                    val avail = hPx * if (n > 1) 0.6f else 1f
                    val gap = if (n > 1) (hPx - avail) / (n - 1) else 0f
                    val hn = parts.map { (it.optDouble("v") / total * avail).toFloat().coerceAtLeast(3f) }
                    val scale = avail / hn.sum()
                    var y = 0f
                    val mids = hn.map { val nh = it * scale; val m = y + nh / 2; y += nh + gap; m }.toMutableList()
                    val row = with(density) { 40.dp.toPx() }
                    for (i in 1 until n) mids[i] = maxOf(mids[i], mids[i - 1] + row)
                    if (mids[n - 1] > hPx - row / 2) { mids[n - 1] = hPx - row / 2; for (i in n - 2 downTo 0) mids[i] = minOf(mids[i], mids[i + 1] - row) }
                    Box(Modifier.fillMaxWidth().fillMaxHeight()) {
                        parts.forEachIndexed { i, x ->
                            val top = with(density) { (mids[i].coerceAtLeast(row / 2) - row / 2).toDp() }
                            val alpha by animateFloatAsState(if (sel >= 0 && sel != i) 0.4f else 1f, Springs.move(), label = "fl")
                            Column(Modifier.offset(y = top).fillMaxWidth().height(40.dp).pressable { sel = if (sel == i) -1 else i }
                                .semantics { contentDescription = "${x.str("name")}, ${x.str("pct")}" }) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(x.str("name"), style = Type.small.copy(fontWeight = FontWeight(650)), color = p.ink.copy(alpha = alpha), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                                    Spacer(Modifier.width(4.dp))
                                    Text(x.str("pct"), style = Type.small, color = p.ink3.copy(alpha = alpha))
                                }
                                Text(x.str("text"), style = Type.amount, color = p.ink2.copy(alpha = alpha))
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ---------------- the calendar ---------------- */

/** The next five weeks, Monday first; the chosen day's highlight glides to where you tap. */
@Composable
private fun Calendar(c: JSONObject) {
    val p = P
    val days = c.objs("days")
    if (days.size < 35) return
    var sel by rememberSaveable { mutableStateOf(c.str("today")) }
    val si = days.indexOfFirst { it.str("iso") == sel }.coerceAtLeast(0)
    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(S.l)) {
            Row(horizontalArrangement = Arrangement.spacedBy(S.m)) {
                Legend(p.accent, "Money in"); Legend(p.alert, "Card bill"); Legend(p.ink2, "Transfers")
            }
            Spacer(Modifier.height(S.m))
            Row(Modifier.fillMaxWidth()) {
                listOf("M", "T", "W", "T", "F", "S", "S").forEach { Text(it, style = Type.eyebrow, color = p.ink3, textAlign = TextAlign.Center, modifier = Modifier.weight(1f)) }
            }
            Spacer(Modifier.height(S.xs))
            BoxWithConstraints(Modifier.fillMaxWidth().height((52 * 5).dp)) {
                val cw = maxWidth / 7
                val x by animateDpAsState(cw * (si % 7), Springs.move(), label = "calx")
                val y by animateDpAsState((52 * (si / 7)).dp, Springs.move(), label = "caly")
                Box(Modifier.offset(x = x + 3.dp, y = y + 3.dp).width(cw - 6.dp).height(46.dp).clip(RoundedCornerShape(12.dp)).background(p.fill))
                Column {
                    for (w in 0 until 5) Row(Modifier.fillMaxWidth().height(52.dp)) {
                        for (j in 0 until 7) {
                            val d = days[w * 7 + j]
                            Column(Modifier.weight(1f).fillMaxHeight().pressable { sel = d.str("iso") }.semantics { contentDescription = d.str("label") },
                                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                                if (d.str("month").isNotEmpty()) Text(d.str("month"), style = Type.eyebrow.copy(fontSize = Type.eyebrow.fontSize * 0.85f), color = p.accent)
                                val t = d.optBoolean("today")
                                Box(Modifier.size(28.dp).clip(CircleShape).background(if (t) p.ink else Color.Transparent), contentAlignment = Alignment.Center) {
                                    Text(d.optInt("n").toString(), style = Type.bodyStrong, color = if (t) p.page else if (d.optBoolean("past")) p.ink3 else p.ink)
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(2.dp), modifier = Modifier.height(6.dp)) {
                                    d.strs("dots").forEach { k -> Box(Modifier.size(5.dp).clip(CircleShape).background(when (k) { "in" -> p.accent; "bill" -> p.alert; else -> p.ink2 })) }
                                }
                            }
                        }
                    }
                }
            }
            val day = days[si]
            Row(Modifier.fillMaxWidth().padding(top = S.m), verticalAlignment = Alignment.Bottom) {
                Text(day.str("head"), style = Type.heading, color = p.ink, modifier = Modifier.weight(1f))
                Text(day.str("date"), style = Type.small, color = p.ink3)
            }
            val items = day.objs("items")
            if (items.isEmpty()) Text("Nothing on this day.", style = Type.small, color = p.ink3, modifier = Modifier.padding(vertical = S.m))
            items.forEach { e ->
                Row(Modifier.fillMaxWidth().padding(vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
                    ToneIcon(when (e.str("dot")) { "in" -> "arrowIn"; "out" -> "arrowOut"; "stmt" -> "calendar"; else -> "card" },
                        when (e.str("dot")) { "in" -> "pos"; "bill" -> "warn"; else -> "" })
                    Spacer(Modifier.width(S.m))
                    Column(Modifier.weight(1f)) {
                        Text(e.str("title"), style = Type.body, color = if (e.optBoolean("soft")) p.ink2 else p.ink)
                        Text(e.str("detail"), style = Type.small, color = p.ink3)
                    }
                    e.strOrNull("text")?.let { Text(it, style = Type.amount, color = toneColor(p, e.str("tone"))) }
                }
            }
        }
    }
}
@Composable
private fun Legend(c: Color, t: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(c)); Spacer(Modifier.width(4.dp)); Text(t, style = Type.small, color = P.ink3)
    }
}

/* ---------------- goals ---------------- */

@Composable
private fun Goals(g: JSONObject, a: PlanActions) {
    val p = P
    val list = g.objs("list")
    var armed by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(armed) { if (armed != null) { kotlinx.coroutines.delay(4000); armed = null } }
    Column(verticalArrangement = Arrangement.spacedBy(S.m)) {
        if (list.isEmpty()) Note("No goals yet. Add one and Safe to spend makes room for it.")
        list.forEach { x ->
            val id = x.str("id")
            Column(Modifier.fillMaxWidth().clip(Round).background(p.sheet).border(1.dp, p.line, Round).padding(S.l)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    GoalRing(x.optDouble("pct", 0.0).toFloat(), when (x.str("tone")) { "pos" -> p.accent; "warn" -> p.warn; else -> p.info }, id)
                    Spacer(Modifier.width(S.m))
                    Column(Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(x.str("name"), style = Type.bodyStrong, color = p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                            if (x.str("badge").isNotEmpty()) { Spacer(Modifier.width(6.dp)); Tag(x.str("badge")) }
                        }
                        Text(x.str("detail"), style = Type.small, color = p.ink3)
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text(x.str("saved"), style = Type.amount, color = p.ink)
                        Text(x.str("of"), style = Type.small, color = p.ink3)
                    }
                }
                if (x.str("line").isNotEmpty()) Text(x.str("line"), style = Type.small, color = if (x.optBoolean("short")) p.warn else p.ink2, modifier = Modifier.padding(top = S.m))
                if (x.str("next").isNotEmpty()) Text(x.str("next"), style = Type.small, color = p.ink3, modifier = Modifier.padding(top = S.xs))
                Row(Modifier.padding(top = S.m), horizontalArrangement = Arrangement.spacedBy(S.s)) {
                    if (x.optBoolean("canMove")) Chip("Move money", false, small = true) { a.open("move:$id") }
                    if (x.optBoolean("canSet")) Chip("Set this month", x.optBoolean("mine"), small = true) { a.open("goalmonth:$id") }
                    val on = armed == id
                    Chip(if (on) "Tap again to remove" else "Remove", false, small = true) {
                        if (on) { armed = null; a.change("delGoal", JSONObject().put("id", id)) } else armed = id
                    }
                }
                val recent = x.objs("recent")
                if (recent.isNotEmpty()) Column(Modifier.padding(top = S.s)) {
                    recent.forEach { r ->
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f).padding(vertical = S.s)) {
                                Text(r.str("title"), style = Type.small.copy(fontWeight = FontWeight(600)), color = p.ink)
                                Text(r.str("detail"), style = Type.small, color = p.ink3)
                            }
                            Text(r.str("text"), style = Type.amount, color = p.accent)
                            Box(Modifier.size(40.dp).pressable { a.change("delMove", JSONObject().put("id", r.str("id"))) }.semantics { contentDescription = "Remove this move" },
                                contentAlignment = Alignment.Center) { Icon("close", size = 15.dp, color = p.ink3) }
                        }
                    }
                }
            }
        }
        AddRow("Add a goal") { a.open("goal") }
    }
}

/** A ring for a goal's progress, filling once. */
@Composable
private fun GoalRing(pct: Float, color: Color, key: String) {
    val p = P
    val k = remember { Animatable(0f) }
    LaunchedEffect(key, pct) { k.animateTo((pct / 100f).coerceIn(0f, 1f), Springs.roll()) }
    Box(Modifier.size(52.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(52.dp)) {
            val st = 5.dp.toPx()
            drawArc(p.fill, 0f, 360f, false, Offset(st / 2, st / 2), Size(size.width - st, size.height - st), style = Stroke(st))
            drawArc(color, -90f, 360f * k.value, false, Offset(st / 2, st / 2), Size(size.width - st, size.height - st), style = Stroke(st, cap = StrokeCap.Round))
        }
        Text("${Math.round(pct)}%", style = Type.small.copy(fontWeight = FontWeight(700), fontSize = Type.eyebrow.fontSize), color = p.ink)
    }
}

/** "+ Add a goal": a dashed-feeling row at the end of a list. */
@Composable
fun AddRow(label: String, onClick: () -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth().height(52.dp).clip(Round).border(1.dp, p.line2, Round).pressable(onClick = onClick).padding(horizontal = S.l),
        verticalAlignment = Alignment.CenterVertically) {
        Icon("plus", size = 18.dp, color = p.accent, stroke = 2.2f)
        Spacer(Modifier.width(S.s))
        Text(label, style = Type.bodyStrong, color = p.accent)
    }
}

/* ---------------- EMIs ---------------- */

private val EMI_HUES = listOf(0xFF4A78A8, 0xFF3C8AA0, 0xFF7D62A8, 0xFF5A6FB8, 0xFFB5523B, 0xFF3A3630, 0xFFC0607A, 0xFF5E8C4A)

/** The EMIs, one colour each: what it is and where it's paid from, the monthly amount and how far along it is. */
@Composable
private fun Emis(list: List<JSONObject>) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        if (list.isEmpty()) Note("No EMIs. Card EMIs show up here from the bank's \"EMI 1 of 3\" alerts, and fixed payments named \"… 1 of 3\" from Salary settings.", modifier = Modifier.padding(S.l))
        list.forEachIndexed { i, x ->
            if (i > 0) Divider()
            val c = Color(EMI_HUES[i % EMI_HUES.size]).let { if (p.dark) lerp(it, Color.White, 0.2f) else it }
            Column(Modifier.fillMaxWidth().padding(S.l)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(36.dp).clip(CircleShape).background(c), contentAlignment = Alignment.Center) {
                        Icon(if (x.optBoolean("card")) "card" else "bank", size = 18.dp, color = Color.White, stroke = 2f)
                    }
                    Spacer(Modifier.width(S.m))
                    Column(Modifier.weight(1f)) {
                        Text(x.str("name"), style = Type.bodyStrong, color = p.ink)
                        Text(x.str("sub"), style = Type.small, color = p.ink3)
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text(x.str("text"), style = Type.amount, color = p.ink)
                        Tag(x.str("pill"), if (x.str("pill") == "All paid") "pos" else "")
                    }
                }
                Spacer(Modifier.height(S.s))
                Bar(x.optDouble("progress", 0.0).toFloat(), c, "emi$i", height = 6.dp)
            }
        }
    }
}

/* ---------------- subscriptions ---------------- */

@Composable
private fun Subs(s: JSONObject, a: PlanActions) {
    val p = P
    val list = s.objs("list"); val hidden = s.objs("hidden")
    var showHidden by rememberSaveable { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(S.m)) {
        if (list.isEmpty()) Note("None found yet. Money spots a subscription on its own once the same charge comes back on a schedule: every month, 28 days, 3 months or a year. Or add one yourself.")
        else {
            Row(horizontalArrangement = Arrangement.spacedBy(S.m)) {
                StatTile("A month", s.str("monthly"), "", modifier = Modifier.weight(1f))
                StatTile("A year", s.str("yearly"), "", modifier = Modifier.weight(1f))
            }
            Panel(null) {
                list.forEachIndexed { i, x ->
                    if (i > 0) Divider()
                    SubLine(x) { a.open("sub:" + x.str("key")) }
                }
            }
        }
        AddRow("Add a subscription") { a.open("subform:") }
        if (hidden.isNotEmpty()) {
            LinkButton(if (showHidden) "Hide the ones you took off" else "Taken off the list (${hidden.size})") { showHidden = !showHidden }
            AnimatedVisibility(showHidden) {
                Panel(null) {
                    hidden.forEachIndexed { i, x ->
                        if (i > 0) Divider()
                        ListRow(x.str("name"), x.str("detail"), "Put back", tone = "pos", soft = false, lead = { LetterIcon(x.str("letter"), x.optInt("hue")) }) {
                            a.change("hideSub", JSONObject().put("key", x.str("key")).put("hide", false))
                        }
                    }
                }
            }
        }
    }
}
@Composable
private fun SubLine(x: JSONObject, onClick: () -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth().pressable(onClick = onClick).padding(horizontal = S.l, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        LetterIcon(x.str("letter"), x.optInt("hue"))
        Spacer(Modifier.width(S.m))
        Column(Modifier.weight(1f)) {
            Text(x.str("name"), style = Type.body, color = p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(x.str("detail"), style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Column(horizontalAlignment = Alignment.End) {
            Text(x.str("text"), style = Type.amount, color = p.ink)
            Text(x.str("next"), style = Type.small, color = if (x.str("tone") == "warn") p.warn else p.ink3)
        }
    }
}
