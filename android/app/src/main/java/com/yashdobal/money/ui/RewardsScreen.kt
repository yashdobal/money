package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/**
 * Rewards: which card to pay with. The search ("Which card for…?") and its answer first, then a line each, opening on a
 * tap: what each card earned this month, points and miles, what was left on the table, your next card, milestones and
 * how it counts.
 */
@Composable
fun RewardsScreen(d: JSONObject, search: JSONObject?, ask: (JSONObject?) -> Unit, open: (String) -> Unit, act: (String, JSONObject) -> Unit) {
    val f = d.optJSONObject("folds")
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl), verticalArrangement = Arrangement.spacedBy(S.m)) {
        // the search is what you come here for: it stays open at the top
        Rise(0, "rew-search") { SearchPanel(d, search, ask, open) }
        d.optJSONObject("month")?.let { m -> Rise(1, "rew-month") { Fold("month", m.str("title"), f) { ThisMonth(m, open) } } }
        d.optJSONObject("wallet")?.let { w -> Rise(2, "rew-wallet") { Fold("wallet", "Points and miles", f) { PointsPanel(w, open) } } }
        d.optJSONObject("missed")?.let { m -> Rise(3, "rew-missed") { Fold("missed", "Left on the table this month", f) { Missed(m) } } }
        d.optJSONObject("next")?.let { n -> Rise(4, "rew-next") { Fold("next", "Your next card", f) { NextCard(n) } } }
        val goals = d.optJSONArray("goals")?.objList().orEmpty()
        if (goals.isNotEmpty()) Rise(5, "rew-goals") { Fold("milestones", "Milestones and fee waivers", f) { Milestones(goals) } }
        d.optJSONObject("prefs")?.let { pr -> Rise(6, "rew-prefs") { Fold("prefs", "How it counts", f) { Prefs(pr, act) } } }
    }
}

@Composable
private fun ThisMonth(m: JSONObject, open: (String) -> Unit) {
    Column(Modifier.fillMaxWidth()) {
        Note(m.str("note"), modifier = Modifier.padding(start = S.l, end = S.l, top = S.m))
        m.objs("rows").forEach { r ->
            Divider()
            RewRow(r.str("title"), r.str("detail"), r.str("text"), r.str("sub"), soft = r.optBoolean("soft"), icon = "cards", chevron = true) { open("rewcard:" + r.str("g")) }
        }
        m.strOrNull("unknown")?.let { Divider(); Note(it, modifier = Modifier.padding(S.l)) }
    }
}

/** A row with a figure and a small line under it on the right. */
@Composable
fun RewRow(title: String, detail: String, value: String, sub: String, soft: Boolean = false, icon: String? = null, tone: String = "", chevron: Boolean = false, onClick: (() -> Unit)? = null) {
    val p = P
    Row((if (onClick != null) Modifier.pressable(onClick = onClick) else Modifier).fillMaxWidth().padding(horizontal = S.l, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) { ToneIcon(icon, tone.ifEmpty { "info" }.takeIf { !soft } ?: ""); Spacer(Modifier.width(S.m)) }
        Column(Modifier.weight(1f)) {
            Text(title, style = Type.body, color = if (soft) p.ink2 else p.ink, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (detail.isNotEmpty()) Text(detail, style = Type.small, color = p.ink3)
        }
        Spacer(Modifier.width(S.s))
        Column(horizontalAlignment = Alignment.End) {
            Text(value, style = Type.amount, color = if (soft) p.ink3 else toneColor(p, tone))
            if (sub.isNotEmpty()) Text(sub, style = Type.small, color = p.ink3)
        }
        if (chevron) { Spacer(Modifier.width(S.s)); Icon("chev", size = 16.dp, color = p.ink3) }
    }
}

@Composable
private fun PointsPanel(w: JSONObject, open: (String) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        w.strOrNull("worth")?.let {
            Row(Modifier.padding(S.l), verticalAlignment = Alignment.Bottom) {
                SerifAmount(it, Type.figure); Spacer(Modifier.width(S.s)); Text("worth in all", style = Type.small, color = p.ink3, modifier = Modifier.padding(bottom = 4.dp))
            }
        }
        w.objs("rows").forEach { r ->
            Divider()
            RewRow(r.str("title"), r.str("detail"), r.str("text"), r.str("sub"), icon = "spark", chevron = true) { open("pts:" + r.str("g")) }
        }
        w.strOrNull("cash")?.let { Divider(); Note(it, modifier = Modifier.padding(S.l)) }
    }
}

/* ---------------- which card for…? ---------------- */

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SearchPanel(d: JSONObject, res: JSONObject?, ask: (JSONObject?) -> Unit, open: (String) -> Unit) {
    val p = P
    var text by rememberSaveable { mutableStateOf(res?.optString("q").orEmpty()) }
    val focus = LocalFocusManager.current
    fun go(t: String) { focus.clearFocus(); ask(if (t.isBlank()) null else JSONObject().put("q", t.trim())) }
    Column(verticalArrangement = Arrangement.spacedBy(S.l)) {
        Panel("Which card for…?") {
            Column(Modifier.padding(S.l)) {
                val shape = RoundedCornerShape(14.dp)
                Row(Modifier.fillMaxWidth().height(52.dp).clip(shape).background(p.page).border(1.dp, p.line2, shape).padding(horizontal = S.m), verticalAlignment = Alignment.CenterVertically) {
                    Icon("search", size = 19.dp, color = p.ink3)
                    Spacer(Modifier.width(S.s))
                    Box(Modifier.weight(1f)) {
                        if (text.isEmpty()) Text("A flight, a phone, a Swiggy order…", style = Type.input.copy(fontSize = Type.body.fontSize), color = p.ink3, maxLines = 1)
                        BasicTextField(text, { text = it.take(120) }, singleLine = true, textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { go(text) }),
                            modifier = Modifier.fillMaxWidth().semantics { contentDescription = "What are you buying?" })
                    }
                    if (text.isNotEmpty()) Box(Modifier.size(40.dp).pressable { text = ""; go("") }.semantics { contentDescription = "Clear" }, contentAlignment = Alignment.Center) {
                        Icon("close", size = 16.dp, color = p.ink3)
                    }
                }
                Spacer(Modifier.height(S.m))
                Primary("Find the best card", enabled = text.isNotBlank()) { go(text) }
                if (res == null) {
                    Spacer(Modifier.height(S.m))
                    Note("Say what it is, and the amount if you know it. Try:")
                    Spacer(Modifier.height(S.xs))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(S.s), verticalArrangement = Arrangement.spacedBy(S.s)) {
                        d.strs("examples").forEach { x -> Chip(x, false, small = true) { text = x; go(x) } }
                    }
                } else Understood(res, ask)
            }
        }
        if (res != null) {
            res.optJSONObject("answer")?.let { Answer(it) }
            val yours = res.objs("yours")
            if (yours.isNotEmpty() || res.strOrNull("unknown") != null) Panel("Your cards for this") {
                yours.forEachIndexed { i, y -> if (i > 0) Divider(); RewRow(y.str("title"), y.str("detail"), y.str("text"), y.str("sub"), soft = y.optBoolean("soft"), icon = "cards") }
                res.strOrNull("unknown")?.let { Divider(); Note(it, modifier = Modifier.padding(S.l)) }
            }
            Panel("If you had…") {
                val could = res.objs("could")
                if (could.isEmpty()) Note("None of the cards open to you would do better than yours on this.", modifier = Modifier.padding(S.l))
                could.forEachIndexed { i, x ->
                    if (i > 0) Divider()
                    Row(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
                        ToneIcon("cards", "")
                        Spacer(Modifier.width(S.m))
                        Column(Modifier.weight(1f)) {
                            Row(verticalAlignment = Alignment.CenterVertically) { Text(x.str("title"), style = Type.body, color = p.ink); Spacer(Modifier.width(6.dp)); Tag(x.str("badge"), "pos") }
                            Text(x.str("detail"), style = Type.small, color = p.ink3)
                        }
                        Column(horizontalAlignment = Alignment.End) { Text(x.str("text"), style = Type.amount, color = p.ink); Text(x.str("sub"), style = Type.small, color = p.ink3) }
                    }
                }
                Divider()
                Column(Modifier.padding(horizontal = S.l, vertical = S.s)) {
                    Note(res.str("couldNote"))
                    LinkButton(res.str("income")) { open("tripincome") }
                }
            }
        }
    }
}

/** "Understood as": what the search took your words to mean, each part changeable. */
@Composable
private fun Understood(res: JSONObject, ask: (JSONObject?) -> Unit) {
    val p = P
    var openIt by remember { mutableStateOf(false) }
    val sp = res.optJSONObject("sp") ?: JSONObject()
    fun edit(k: String, v: Any?) { ask(JSONObject(res.optJSONObject("args")?.toString() ?: JSONObject().put("q", res.optString("q")).toString()).put(k, v ?: JSONObject.NULL)) }
    Column(Modifier.padding(top = S.l).fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(p.fill).padding(S.m)) {
        Text("Understood as:", style = Type.eyebrow, color = p.ink3)
        Text(res.str("understood"), style = Type.body, color = p.ink)
        LinkButton(if (openIt) "Show less" else "Not what you meant?") { openIt = !openIt }
        AnimatedVisibility(openIt) {
            Column {
                Label("Kind of spending", top = S.s)
                ChipLineFlat(res.opts("kinds"), sp.str("kind")) { edit("kind", it) }
                Label("Shop", top = S.m)
                ChipLineFlat(res.opts("shops"), sp.str("shop")) { edit("shop", it) }
                var amt by remember { mutableStateOf(if (sp.isNull("amt")) "" else Math.round(sp.optDouble("amt")).toString()) }
                InputField("Amount (₹)", amt, "1,000", numeric = true) { amt = it }
                if ((amt.toDoubleOrNull() ?: -1.0) != (if (sp.isNull("amt")) -1.0 else sp.optDouble("amt"))) LinkButton("Use this amount") { edit("amt", amt.toDoubleOrNull()) }
                Label("Where you pay", top = S.m)
                Seg(listOf(Opt("on", "Online"), Opt("off", "In a shop")), if (sp.optBoolean("online")) "on" else "off") { edit("online", it == "on") }
                Row(Modifier.padding(top = S.m), verticalAlignment = Alignment.CenterVertically) {
                    Text("In a foreign currency", style = Type.body, color = p.ink, modifier = Modifier.weight(1f))
                    Toggle(sp.optBoolean("intl"), "In a foreign currency") { edit("intl", it) }
                }
            }
        }
    }
}

/** Chips in one sideways-scrolling line, inside a panel (no page margins). */
@Composable
private fun ChipLineFlat(options: List<Opt>, value: String, onPick: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(S.s)) {
        options.forEach { o -> Chip(o.label, o.key == value, small = true) { onPick(o.key) } }
    }
}

/** The best card: the dark card with the figure, the way to pay, and what it's worth. */
@Composable
private fun Answer(a: JSONObject) {
    val p = P
    val ink = p.page
    Column(Modifier.fillMaxWidth().clip(Round).background(p.ink).padding(S.l)) {
        Text(a.str("title").uppercase(), style = Type.eyebrow, color = ink.copy(alpha = 0.6f))
        Spacer(Modifier.height(S.s))
        if (a.has("card")) {
            Text(a.str("card"), style = Type.figure, color = ink)
            Text(a.str("way"), style = Type.small, color = ink.copy(alpha = 0.75f))
            Row(Modifier.padding(top = S.m), verticalAlignment = Alignment.Bottom) {
                SerifAmount(a.str("fig"), Type.display.copy(fontSize = Type.display.fontSize * 0.8f), color = ink)
                Spacer(Modifier.width(S.s))
                Text(a.str("figSub"), style = Type.small, color = ink.copy(alpha = 0.75f), modifier = Modifier.padding(bottom = 8.dp).weight(1f))
            }
            Row(Modifier.padding(top = S.m), horizontalArrangement = Arrangement.spacedBy(S.s)) {
                a.objs("tiles").forEach { t ->
                    Column(Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(ink.copy(alpha = 0.08f)).padding(S.m)) {
                        Text(t.str("k"), style = Type.small, color = ink.copy(alpha = 0.6f))
                        Text(t.str("v"), style = Type.amount, color = ink)
                        if (t.str("d").isNotEmpty()) Text(t.str("d"), style = Type.small, color = ink.copy(alpha = 0.6f), maxLines = 2)
                    }
                }
            }
            a.strOrNull("rate")?.let { Text(it, style = Type.small, color = ink.copy(alpha = 0.6f), modifier = Modifier.padding(top = S.s)) }
            a.strOrNull("runner")?.let { Text(it, style = Type.small, color = ink.copy(alpha = 0.85f), modifier = Modifier.padding(top = S.s)) }
            a.strs("notes").forEach { Text(it, style = Type.small, color = ink.copy(alpha = 0.6f), modifier = Modifier.padding(top = S.xs)) }
        } else {
            Text(a.str("head"), style = Type.heading, color = ink)
            a.strs("lines").forEach { Text(it, style = Type.small, color = ink.copy(alpha = 0.75f), modifier = Modifier.padding(top = S.xs)) }
        }
    }
}

/* ---------------- left on the table, your next card, milestones ---------------- */

@Composable
private fun Missed(m: JSONObject) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(S.l)) {
            Text(m.str("head"), style = Type.heading, color = p.ink)
            Text(m.str("line"), style = Type.small, color = p.ink2)
            Spacer(Modifier.height(S.m))
            Bar(m.optDouble("share", 1.0).toFloat(), if (m.optBoolean("gap")) p.warn else p.accent, "missed")
            Row(Modifier.fillMaxWidth().padding(top = S.xs)) {
                Text(m.str("got"), style = Type.small, color = p.ink3, modifier = Modifier.weight(1f)); Text(m.str("could"), style = Type.small, color = p.ink3)
            }
            val tips = m.objs("tips")
            if (tips.isNotEmpty()) Text("Next time", style = Type.heading, color = p.ink, modifier = Modifier.padding(top = S.l, bottom = S.xs))
            tips.forEach { t ->
                Row(Modifier.padding(vertical = S.s), verticalAlignment = Alignment.Top) {
                    ToneIcon("spark", "warn")
                    Spacer(Modifier.width(S.m))
                    Column(Modifier.weight(1f)) {
                        Text(t.str("title"), style = Type.bodyStrong, color = p.ink)
                        Text(t.str("detail"), style = Type.small, color = p.ink3)
                    }
                    Text(t.str("text"), style = Type.amount, color = p.warn)
                }
            }
            Note("Every spend this month against the best of your cards for it, paid straight on the card, with the caps counted. ₹ is used here only to compare cards whose points are worth different amounts. Money sent to people isn't counted.")
        }
    }
}

@Composable
private fun NextCard(n: JSONObject) {
    Column(Modifier.fillMaxWidth()) {
        Note(n.str("note"), modifier = Modifier.padding(start = S.l, end = S.l, top = S.m))
        val rows = n.objs("rows")
        if (rows.isEmpty()) Note("None of the cards open to you would beat yours after the fee.", modifier = Modifier.padding(S.l))
        rows.forEach { r -> Divider(); RewRow(r.str("title"), r.str("detail"), r.str("text"), r.str("sub"), icon = "cards", tone = "pos") }
    }
}

@Composable
private fun Milestones(goals: List<JSONObject>) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(S.l), verticalArrangement = Arrangement.spacedBy(S.l)) {
            goals.forEachIndexed { i, g ->
                Column {
                    Row { Text(g.str("title"), style = Type.bodyStrong, color = p.ink, modifier = Modifier.weight(1f)); Text(g.str("right"), style = Type.small, color = if (g.optBoolean("done")) p.accent else p.ink3) }
                    Text(g.str("detail"), style = Type.small, color = p.ink3)
                    Spacer(Modifier.height(S.xs))
                    Bar(g.optDouble("pct", 0.0).toFloat(), if (g.optBoolean("done")) p.accent else p.info, "ms$i")
                }
            }
        }
    }
}

@Composable
private fun Prefs(pr: JSONObject, act: (String, JSONObject) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth()) {
        ToggleRow("spark", "I have Amazon Prime", "Amazon Pay ICICI pays 5% on Amazon with Prime, 3% without",
            on = pr.optBoolean("prime"), label = "I have Amazon Prime") { v -> act("setRew", JSONObject().put("k", "prime").put("v", if (v) JSONObject.NULL else false)) }
        Divider()
        RupeeLine("An Air India point is worth", "in rupees, for one Maharaja Club point", pr.optDouble("ai")) { v -> act("setRew", JSONObject().put("k", "ai").put("v", v ?: JSONObject.NULL)) }
        Divider()
        RupeeLine("A KrisFlyer mile is worth", "in rupees, for one Singapore Airlines mile", pr.optDouble("kf")) { v -> act("setRew", JSONObject().put("k", "kf").put("v", v ?: JSONObject.NULL)) }
        Divider()
        Column(Modifier.padding(S.l)) { Note(pr.str("accor")); Note(pr.str("checked")) }
    }
}
@Composable
private fun RupeeLine(title: String, sub: String, value: Double, done: (Double?) -> Unit) {
    val p = P
    var t by remember(value) { mutableStateOf(value.toString().removeSuffix(".0")) }
    val shape = RoundedCornerShape(10.dp)
    Row(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Text(title, style = Type.body, color = p.ink); Text(sub, style = Type.small, color = p.ink3) }
        Row(Modifier.width(92.dp).clip(shape).border(1.dp, p.line2, shape).padding(horizontal = S.s, vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
            Text("₹", style = Type.body, color = p.ink3)
            BasicTextField(t, { t = it.filter { c -> c.isDigit() || c == '.' }.take(5) }, singleLine = true, textStyle = Type.input.copy(color = p.ink),
                cursorBrush = SolidColor(p.accent), keyboardOptions = KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal, imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { val v = t.toDoubleOrNull(); if (v != null && v in 0.0..10.0) done(v) else if (t.isEmpty()) done(null) }),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = title })
        }
    }
}

/* ---------------- the sheets ---------------- */

/** One card this month: every spend, how it earned, and its caps. */
@Composable
fun RewCardSheet(d: JSONObject, openTx: (String) -> Unit) {
    val p = P
    if (d.optBoolean("gone")) { SheetBody("This month") { Note("The app doesn't have this card's rules yet.") }; return }
    SheetBody(d.str("title")) {
        Text(d.str("when"), style = Type.small, color = p.ink3)
        SerifAmount(d.str("fig"), Type.display.copy(fontSize = Type.display.fontSize * 0.75f))
        Text(d.str("line"), style = Type.small, color = p.ink2)
        Row(Modifier.padding(top = S.l), horizontalArrangement = Arrangement.spacedBy(S.s)) {
            d.objs("minis").forEach { m ->
                Column(Modifier.weight(1f).clip(RoundedCornerShape(14.dp)).background(p.fill).padding(S.m)) {
                    Text(m.str("k"), style = Type.small, color = p.ink2); Text(m.str("v"), style = Type.amount, color = p.ink); Text(m.str("d"), style = Type.small, color = p.ink3)
                }
            }
        }
        val ways = d.objs("ways")
        if (ways.isNotEmpty()) {
            SubHead("How you earned them")
            Panel(null) { ways.forEachIndexed { i, w -> if (i > 0) Divider(); RewRow(w.str("title"), w.str("detail"), w.str("text"), "", soft = w.optBoolean("none"), icon = if (w.optBoolean("none")) "close" else "spark") } }
        }
        val caps = d.objs("caps")
        if (caps.isNotEmpty()) {
            SubHead("Caps this month")
            caps.forEachIndexed { i, c ->
                Column(Modifier.padding(bottom = S.m)) {
                    Row { Text(c.str("title"), style = Type.bodyStrong, color = p.ink, modifier = Modifier.weight(1f)); Text(c.str("right"), style = Type.small, color = if (c.optBoolean("hot")) p.alert else p.ink3) }
                    Text(c.str("detail"), style = Type.small, color = p.ink3)
                    Spacer(Modifier.height(S.xs))
                    Bar(c.optDouble("pct").toFloat(), if (c.optBoolean("hot")) p.alert else p.info, "cap$i")
                }
            }
        }
        val items = d.objs("items")
        SubHead("Every spend")
        if (items.isEmpty()) Note("No spending on this card yet this month.")
        else Panel(null) { items.forEachIndexed { i, x -> if (i > 0) Divider(); RewRow(x.str("title"), x.str("detail"), x.str("text"), x.str("sub"), soft = !x.optBoolean("ok"), icon = if (x.optBoolean("ok")) "spark" else "close") { openTx(x.str("id")) } } }
        Spacer(Modifier.height(S.s))
        d.strs("notes").forEach { Note(it) }
    }
}

/** One card's points: the balance (type in what the bank's app shows), what they're worth, where they move. */
@Composable
fun PtsSheet(d: JSONObject, save: Save) {
    val p = P
    if (d.optBoolean("gone")) { SheetBody("Points") { Note("The app doesn't have this card's rules yet.") }; return }
    var v by remember { mutableStateOf("") }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    SheetBody(d.str("title")) {
        Text(d.str("unit"), style = Type.small, color = p.ink3)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(d.str("fig"), style = Type.display.copy(fontSize = Type.display.fontSize * 0.75f), color = p.ink)
            Spacer(Modifier.width(S.m)); Tag(d.str("pill"))
        }
        Text(d.str("line"), style = Type.small, color = p.ink2)
        InputField(d.str("field"), v, numeric = true, bad = err != null) { v = it; err = null }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.l))
        Primary("Save balance", busy) { busy = true; save("ptsBalance", JSONObject().put("g", d.str("g")).put("amount", v)) { busy = false; err = it.error; if (it.error == null) v = "" } }
        if (d.optBoolean("has")) Ghost("Remove") { save("ptsBalance", JSONObject().put("g", d.str("g")).put("amount", "")) {} }
        val to = d.objs("to")
        if (to.isNotEmpty()) {
            SubHead("Where they move")
            Panel(null) { to.forEachIndexed { i, x -> if (i > 0) Divider(); RewRow(x.str("title"), x.str("detail"), x.str("text"), x.str("sub")) } }
        }
        Spacer(Modifier.height(S.s))
        d.objs("notes").forEach { Note(it.str("text"), it.str("tone")) }
    }
}
