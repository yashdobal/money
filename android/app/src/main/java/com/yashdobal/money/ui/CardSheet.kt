package com.yashdobal.money.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

private fun JSONObject.s(k: String) = if (isNull(k) || !has(k)) "" else optString(k)
private fun JSONArray?.objs(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).map { getJSONObject(it) }

/** A tone's colour, with "ink" for the plain ink and "soft" for the faint line colour. */
private fun tc(p: Palette, t: String): Color = when (t) { "ink" -> p.ink; "soft" -> p.line2; "" -> p.ink3; else -> toneColor(p, t) }

/**
 * Everything about one card (rust/mobile/src/cards.rs card()): the card (tap it to turn it over), what's left of the
 * limit or what's on it, what to pay and by when, the billing cycle as a line with today on it, the limit in use, what's
 * been spent since the bill, and what you can do.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CardSheet(d: JSONObject, open: (String) -> Unit, web: (String) -> Unit) {
    val p = P
    val key = d.s("key")
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xxl)) {
        Text(d.s("name"), style = Type.title, color = p.ink)
        Spacer(Modifier.height(S.l))
        FlipCard(parseFace(d.getJSONObject("face")))
        Spacer(Modifier.height(S.xl))

        // what's left of the limit, or what's on the card
        val top = d.getJSONObject("top")
        Text(top.s("label"), style = Type.small, color = p.ink2)
        Row(verticalAlignment = Alignment.CenterVertically) {
            SerifAmount(top.s("text"), Type.display.copy(fontSize = 48.sp, lineHeight = 54.sp), modifier = Modifier.weight(1f, fill = false))
            Spacer(Modifier.width(S.m))
            Pill(top.s("pill"), top.s("pillTone"))
        }
        if (!top.isNull("bar")) {
            Spacer(Modifier.height(S.s))
            Grow(top.optDouble("bar").toFloat(), p.ink, key)
            Row(Modifier.fillMaxWidth().padding(top = 6.dp)) {
                Text(top.s("left"), style = Type.small, color = p.ink2, modifier = Modifier.weight(1f))
                Text(top.s("right"), style = Type.small, color = p.ink2)
            }
        }
        Spacer(Modifier.height(S.l))
        Row(horizontalArrangement = Arrangement.spacedBy(S.s)) {
            Duo("To pay", d.s("toPay"), p.ink, Modifier.weight(1f))
            Duo("Since the bill", d.s("since"), p.warn, Modifier.weight(1f))
        }

        if (d.optBoolean("overdue")) {
            Spacer(Modifier.height(S.l))
            Column(Modifier.fillMaxWidth().clip(Round).background(p.alertSoft).padding(S.l)) {
                Text("Money hasn't seen a payment for this bill. It only sees payments you make from your own accounts or through CRED, so one made by the main cardholder or from the bank's own app can't show up here.",
                    style = Type.small, color = p.ink)
                Spacer(Modifier.height(S.m))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(S.s), verticalArrangement = Arrangement.spacedBy(S.s)) {
                    Chip("Record the payment", false, small = true) { open("pay:$key") }
                    if (d.optBoolean("canEditBill")) Chip("The real bill is different", false, small = true) { open("stmt:$key") }
                }
            }
        }

        // the one line that matters
        val a = d.getJSONObject("action")
        Spacer(Modifier.height(S.xl))
        Text(a.s("head"), style = Type.heading.copy(fontSize = 22.sp, lineHeight = 28.sp), color = toneColor(p, a.s("headTone")))
        Text(a.s("line"), style = Type.body, color = when (a.s("lineTone")) { "soft" -> p.ink2; else -> toneColor(p, a.s("lineTone")) })
        a.optJSONArray("notes").objs().forEach { n ->
            Spacer(Modifier.height(S.s))
            Text(n.s("text"), style = Type.small, color = when (n.s("tone")) { "soft", "" -> p.ink2; else -> toneColor(p, n.s("tone")) })
        }

        Spacer(Modifier.height(S.xl))
        Timeline(d.getJSONObject("timeline"), key)
        d.optJSONObject("limitBar")?.let { Spacer(Modifier.height(S.xl)); LimitBar(it, key) }
        d.optJSONObject("cycle")?.let { Spacer(Modifier.height(S.xl)); Cycle(it, key) }

        Spacer(Modifier.height(S.xl))
        Primary("Record payment") { open("pay:$key") }
        Spacer(Modifier.height(S.m))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(S.s), verticalArrangement = Arrangement.spacedBy(S.s)) {
            Chip("Payments", false) { open("payments:$key") }
            Chip(if (d.optBoolean("hasLimit")) "Edit limit" else "Add limit", false) { open("limit:$key") }
            if (d.optBoolean("canEditBill")) Chip(if (d.optBoolean("hasOverride")) "Edit bill" else "Bill differs?", false) { open("stmt:$key") }
            Chip("Transactions", false) { web("activity?card=$key") }
            Chip("Edit card", false) { web("cards?sheet=editcard:$key") }
        }
        if (d.s("source").isNotEmpty()) Text(d.s("source"), style = Type.small, color = p.ink3, modifier = Modifier.padding(top = S.l))
    }
}

@Composable
private fun Pill(text: String, tone: String) {
    val p = P
    Box(Modifier.clip(RoundedCornerShape(50)).background(toneSoft(p, tone)).padding(horizontal = 10.dp, vertical = 4.dp)) {
        Text(text, style = Type.small.copy(fontWeight = FontWeight(650)), color = if (tone.isEmpty()) p.ink2 else toneColor(p, tone))
    }
}

@Composable
private fun Duo(label: String, value: String, dot: Color, modifier: Modifier) {
    val p = P
    Row(modifier.clip(Round).background(p.fill).padding(S.m), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
        Spacer(Modifier.width(S.s))
        Text(label, style = Type.small, color = p.ink2, modifier = Modifier.weight(1f))
        Text(value, style = Type.amount, color = p.ink)
    }
}

/** A bar that grows to its length when the sheet opens. */
@Composable
private fun Grow(frac: Float, color: Color, key: String) {
    val p = P
    val a = remember { Animatable(0f) }
    LaunchedEffect(key, frac) { a.animateTo(frac.coerceIn(0f, 1f), Springs.move()) }
    Box(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(50)).background(p.fill)) {
        Box(Modifier.fillMaxWidth(a.value).fillMaxHeight().clip(RoundedCornerShape(50)).background(color))
    }
}

/**
 * The billing cycle as a line: this bill → its due date → the next bill → its due date. The bill's stretch is coloured
 * by where it stands, today is a ring on the line, and each date is labelled above or below.
 */
@Composable
private fun Timeline(t: JSONObject, key: String) {
    val p = P
    val marks = t.optJSONArray("marks").objs()
    val bill = t.getJSONArray("bill"); val next = t.getJSONArray("next")
    val billCol = tc(p, t.s("billTone"))
    val grow = remember { Animatable(0f) }
    LaunchedEffect(key) { grow.animateTo(1f, Springs.move()) }
    BoxWithConstraints(Modifier.fillMaxWidth().height(84.dp).semantics { contentDescription = t.s("note") }) {
        val w = maxWidth
        val inset = 12.dp
        val span = w - inset * 2
        fun at(x: Double) = inset + span * x.coerceIn(0.0, 1.0).toFloat()
        Canvas(Modifier.fillMaxWidth().height(84.dp)) {
            val y = size.height / 2
            val i = inset.toPx(); val s = span.toPx()
            val px = { x: Double -> i + s * x.coerceIn(0.0, 1.0).toFloat() }
            drawLine(p.line, Offset(i, y), Offset(i + s, y), strokeWidth = 4.dp.toPx(), cap = StrokeCap.Round)
            drawLine(billCol, Offset(px(bill.getDouble(0)), y), Offset(px(bill.getDouble(0)) + (px(bill.getDouble(1)) - px(bill.getDouble(0))) * grow.value, y),
                strokeWidth = 6.dp.toPx(), cap = StrokeCap.Round)
            drawLine(p.line2, Offset(px(next.getDouble(0)), y), Offset(px(next.getDouble(0)) + (px(next.getDouble(1)) - px(next.getDouble(0))) * grow.value, y),
                strokeWidth = 6.dp.toPx(), cap = StrokeCap.Round)
            marks.forEach { m -> drawCircle(tc(p, m.s("tone")), 5.dp.toPx(), Offset(px(m.optDouble("x")), y)) }
            val tx = px(t.optDouble("today"))
            drawCircle(p.sheet, 9.dp.toPx(), Offset(tx, y))
            drawCircle(p.accent, 9.dp.toPx(), Offset(tx, y), style = androidx.compose.ui.graphics.drawscope.Stroke(3.dp.toPx()))
        }
        marks.forEach { m ->
            val x = m.optDouble("x")
            val labelW = 76.dp
            val left = (at(x) - labelW / 2).coerceIn(0.dp, w - labelW)
            val align = when { x < 0.12 -> TextAlign.Start; x > 0.88 -> TextAlign.End; else -> TextAlign.Center }
            Column(Modifier.width(labelW).offset(x = left, y = if (m.optBoolean("top")) 0.dp else 52.dp),
                horizontalAlignment = when (align) { TextAlign.Start -> Alignment.Start; TextAlign.End -> Alignment.End; else -> Alignment.CenterHorizontally }) {
                Text(m.s("label"), style = Type.small.copy(fontSize = 11.sp, fontWeight = FontWeight(650)), color = if (m.s("tone").isEmpty()) p.ink2 else tc(p, m.s("tone")), textAlign = align)
                Text(m.s("date"), style = Type.small.copy(fontSize = 11.sp), color = p.ink3, textAlign = align)
            }
        }
    }
    Row(Modifier.fillMaxWidth().clip(Round).background(p.accentSoft).padding(S.m), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(10.dp).clip(CircleShape).background(p.accent))
        Spacer(Modifier.width(S.s))
        Text(t.s("note"), style = Type.small, color = p.ink)
    }
}

/** How much of the limit is in use: billed and unpaid, spent since the bill, and a mark at 30 %. */
@Composable
private fun LimitBar(l: JSONObject, key: String) {
    val p = P
    val grow = remember { Animatable(0f) }
    LaunchedEffect(key) { grow.animateTo(1f, Springs.move()) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(l.s("title"), style = Type.bodyStrong, color = p.ink, modifier = Modifier.weight(1f))
        Text(l.s("word"), style = Type.small.copy(fontWeight = FontWeight(650)), color = toneColor(p, l.s("tone")))
    }
    Spacer(Modifier.height(S.s))
    val (billed, since) = l.optDouble("billed").toFloat() to l.optDouble("since").toFloat()
    Canvas(Modifier.fillMaxWidth().height(14.dp)) {
        val r = CornerRadius(size.height / 2)
        drawRoundRect(p.fill, size = size, cornerRadius = r)
        val k = grow.value
        drawRoundRect(p.info, size = Size(size.width * (billed + since) * k, size.height), cornerRadius = r)
        drawRoundRect(p.ink, size = Size(size.width * billed * k, size.height), cornerRadius = r)
        val m = size.width * 0.3f
        drawLine(p.accent, Offset(m, -2.dp.toPx()), Offset(m, size.height + 2.dp.toPx()), strokeWidth = 2.dp.toPx())
    }
    Text("30%", style = Type.small.copy(fontSize = 11.sp), color = p.accent, modifier = Modifier.fillMaxWidth(0.34f).padding(top = 2.dp), textAlign = TextAlign.End)
    val legs = l.getJSONArray("legs")
    listOf(p.ink, p.info, p.line2).forEachIndexed { i, c ->
        Row(Modifier.padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(c))
            Spacer(Modifier.width(S.s))
            Text(legs.optString(i), style = Type.small, color = p.ink2)
        }
    }
}

/** What's on the card since the bill, by category: a bar shared out, then each with its share. */
@Composable
private fun Cycle(c: JSONObject, key: String) {
    val p = P
    val parts = c.optJSONArray("parts").objs()
    val hue = { n: String -> if (n == "Everything else") p.line2 else catHue(p, n) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(c.s("head"), style = Type.bodyStrong, color = p.ink, modifier = Modifier.weight(1f))
        Text(c.s("text"), style = Type.amount, color = p.ink)
    }
    Spacer(Modifier.height(S.s))
    val grow = remember { Animatable(0f) }
    LaunchedEffect(key) { grow.animateTo(1f, Springs.move()) }
    Canvas(Modifier.fillMaxWidth().height(12.dp).clip(RoundedCornerShape(50))) {
        var x = 0f
        val gap = 2.dp.toPx()
        parts.forEach { pt ->
            val w = size.width * pt.optDouble("share").toFloat() * grow.value
            drawRect(hue(pt.s("name")), Offset(x, 0f), Size((w - gap).coerceAtLeast(1f), size.height))
            x += w
        }
    }
    Spacer(Modifier.height(S.s))
    parts.forEach { pt ->
        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(9.dp).clip(CircleShape).background(hue(pt.s("name"))))
            Spacer(Modifier.width(S.s))
            Text(pt.s("name"), style = Type.body, color = p.ink, modifier = Modifier.weight(1f))
            Text(pt.s("pct"), style = Type.small, color = p.ink3)
            Spacer(Modifier.width(S.m))
            Text(pt.s("text"), style = Type.amount, color = p.ink)
        }
    }
}

/* ---------------- the card's small sheets ---------------- */

/** A card's payments: what's been paid to it and how each was found. */
@Composable
fun PaymentsSheet(d: JSONObject, act: (String, JSONObject) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xxl)) {
        Text("Payments to ${d.s("name")}", style = Type.title, color = p.ink)
        Spacer(Modifier.height(S.s))
        Text(d.s("note"), style = Type.body, color = p.ink2)
        val rows = d.optJSONArray("rows").objs()
        if (rows.isNotEmpty()) {
            Spacer(Modifier.height(S.l))
            Panel(null) {
                rows.forEachIndexed { i, r ->
                    if (i > 0) Divider()
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) { ListRow(r.s("title"), r.s("detail"), r.s("text"), tone = "pos", soft = r.optBoolean("soft")) }
                        r.optJSONObject("undo")?.let { u ->
                            Box(Modifier.size(44.dp).pressable { act(u.s("act"), JSONObject().put("id", u.s("id"))) }.semantics { contentDescription = u.s("label") },
                                contentAlignment = Alignment.Center) { Icon("close", size = 16.dp, color = p.ink3) }
                        }
                    }
                }
            }
        }
    }
}

/**
 * The card's small forms: record a payment ("pay"), the credit limit ("limit"), the statement's total ("stmt").
 * `d` is the engine's cardForms; `save` sends the change and says how it went.
 */
@Composable
fun CardForm(kind: String, key: String, d: JSONObject, save: (String, JSONObject, (AddResult) -> Unit) -> Unit) {
    val p = P
    val f = d.getJSONObject(kind)
    var amount by rememberSaveable(kind, key) { mutableStateOf(f.s("amount")) }
    val today = d.s("today")
    var day by rememberSaveable(kind, key) { mutableStateOf(today) }
    var err by remember { mutableStateOf(AddResult(null, "")) }
    var busy by remember { mutableStateOf(false) }
    fun go(name: String, a: JSONObject) { if (busy) return; busy = true; save(name, a) { busy = false; err = it } }
    Column(Modifier.fillMaxWidth().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xl)) {
        Text(when (kind) { "pay" -> "Record a payment"; "limit" -> "Credit limit"; else -> "Statement total" }, style = Type.title, color = p.ink)
        Spacer(Modifier.height(S.s))
        Text(f.s("note"), style = Type.body, color = p.ink2)
        Spacer(Modifier.height(S.l))
        Label(when (kind) { "pay" -> "Amount"; "limit" -> "Credit limit"; else -> "Statement total due" })
        AmountField(amount, err.field == "amount") { amount = it.filter { c -> c.isDigit() || c == '.' }.take(12); err = AddResult(null, "") }
        if (err.error != null) FieldError(err.error ?: "")
        if (kind == "pay") {
            Label("Paid on", top = S.xl)
            DayChips(today, dayBefore(today), day) { day = it }
        }
        Spacer(Modifier.height(S.xl))
        when (kind) {
            "pay" -> Primary("Save payment", busy) { go("pay", JSONObject().put("card", key).put("amount", amount).put("date", day)) }
            "limit" -> {
                Primary("Save limit", busy) { go("limit", JSONObject().put("card", key).put("amount", amount.ifEmpty { "0" })) }
                if (f.optBoolean("has")) Ghost("Remove the limit") { go("limit", JSONObject().put("card", key).put("amount", "")) }
            }
            else -> {
                Primary("Save", busy) { go("stmt", JSONObject().put("okey", f.s("okey")).put("amount", amount)) }
                if (f.optBoolean("has")) Ghost("Use the alerts instead") { go("unstmt", JSONObject().put("okey", f.s("okey"))) }
            }
        }
    }
}

/** A quiet second button under the main one. */
@Composable
fun Ghost(label: String, onClick: () -> Unit) {
    val p = P
    Spacer(Modifier.height(S.s))
    Box(Modifier.fillMaxWidth().height(50.dp).clip(RoundedCornerShape(14.dp)).pressable(onClick = onClick), contentAlignment = Alignment.Center) {
        Text(label, style = Type.bodyStrong, color = p.ink2)
    }
}
