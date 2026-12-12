package com.yashdobal.money.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/**
 * Trips: a trip paid for with card points. Where and how → the airline → the points it takes → the best cards for
 * that airline → the cards you can get. `set` changes one thing about the trip (the engine's "setTrip").
 */
@Composable
fun TripsScreen(d: JSONObject, set: (String, Any?) -> Unit, open: (String) -> Unit, act: (String, JSONObject) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl), verticalArrangement = Arrangement.spacedBy(S.xl)) {
        d.optJSONObject("trip")?.let { t -> Rise(0, "trip-trip") { Trip(t, set, act) } }
        d.optJSONObject("airline")?.let { a -> Rise(1, "trip-air") { Airline(a, set) } }
        d.optJSONObject("points")?.let { pt -> Rise(2, "trip-pts") { Points(pt) } }
        d.optJSONObject("best")?.let { b -> Rise(3, "trip-best") { Best(b, open) } }
        d.optJSONObject("get")?.let { g -> Rise(4, "trip-get") { Get(g, open) } }
        d.optJSONObject("foot")?.let { f -> Rise(5, "trip-foot") { Foot(f, open) } }
    }
}

@Composable
private fun Trip(t: JSONObject, set: (String, Any?) -> Unit, act: (String, JSONObject) -> Unit) {
    val p = P
    val again: (@Composable () -> Unit)? = if (t.optBoolean("touched")) { { LinkButton("Start again") { act("resetTrip", JSONObject()) } } } else null
    Panel("Your trip", trailing = again) {
        Column(Modifier.padding(start = S.l, end = S.l, top = S.l)) {
            Label("WHERE TO")
            Chips(t.opts("countries"), t.str("country")) { set("country", it) }
            Label("HOTEL", top = S.xl)
        }
        SetRow("bed", "Pay for the hotel with points", if (t.optBoolean("stay")) "with Accor points, priced from the room" else "off: you pay for the stay yourself",
            right = { Toggle(t.optBoolean("stay"), "Pay for the hotel with points") { v -> set("stay", if (v) null else false) } })
        if (t.optBoolean("stay")) {
            Column(Modifier.padding(horizontal = S.l)) {
                Label("Budget", top = S.s)
                Seg(t.opts("tiers"), t.str("hotel")) { set("hotel", it.toIntOrNull() ?: 1) }
                var night by remember(t.str("night")) { mutableStateOf(t.str("night")) }
                InputField("A room for a night (₹) · ${t.str("nightSub")}", night, t.str("usual"), numeric = true) { night = it }
                if (night != t.str("night")) LinkButton(if (night.isEmpty()) "Use the usual price" else "Use this price") { set("night", night.toDoubleOrNull()?.let { Math.round(it) }) }
            }
        }
        Column(Modifier.padding(S.l)) {
            Label("FLIGHT", top = S.s)
            Seg(t.opts("cabins"), t.str("cabin")) { set("cabin", it) }
            Label("TRAVEL DAYS", top = S.xl)
        }
        Stepper("Nights", t.optInt("nights"), 1, 30) { set("nights", it) }
        Stepper("Travellers", t.optInt("people"), 1, 6) { set("people", it) }
        Column(Modifier.padding(start = S.l, end = S.l, bottom = S.l)) {
            Label("When you want to fly (if you know)", top = S.l)
            Row(Modifier.fillMaxWidth().horizontalScroll(androidx.compose.foundation.rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(S.s)) {
                t.opts("months").take(25).forEach { o -> Chip(o.label, o.key == t.str("when"), small = true) { set("when", o.key.ifEmpty { null }) } }
            }
        }
    }
}

@Composable
private fun Airline(a: JSONObject, set: (String, Any?) -> Unit) {
    val p = P
    Panel("Airline") {
        a.objs("rows").forEachIndexed { i, r ->
            if (i > 0) Divider()
            Row(Modifier.fillMaxWidth().pressable { set("air", if (r.optBoolean("preferred")) null else r.str("id")) }.padding(horizontal = S.l, vertical = 13.dp),
                verticalAlignment = Alignment.CenterVertically) {
                ToneIcon("trips", if (r.optBoolean("on")) "pos" else "")
                Spacer(Modifier.width(S.m))
                Column(Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(r.str("title"), style = Type.body, color = p.ink)
                        if (r.optBoolean("preferred")) { Spacer(Modifier.width(6.dp)); Tag("Preferred", "pos") }
                    }
                    Text(r.str("detail"), style = Type.small, color = p.ink3)
                }
                Column(horizontalAlignment = Alignment.End) { Text(r.str("text"), style = Type.amount, color = p.ink); Text(r.str("sub"), style = Type.small, color = p.ink3) }
            }
        }
        Divider()
        Column(Modifier.padding(S.l)) {
            Note(a.str("note"))
            a.strOrNull("warn")?.let { Note(it, "warn") }
        }
    }
}

/** Points for this trip: the dark card with the figure, the flights and the hotel. */
@Composable
private fun Points(pt: JSONObject) {
    val p = P
    val ink = p.page
    var about by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().clip(Round).background(p.ink).padding(S.l)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("POINTS FOR THIS TRIP", style = Type.eyebrow, color = ink.copy(alpha = 0.6f), modifier = Modifier.weight(1f))
            Box(Modifier.size(36.dp).pressable { about = !about }.semantics { contentDescription = "About Points for this trip" }, contentAlignment = Alignment.Center) {
                Icon("info", size = 18.dp, color = ink.copy(alpha = 0.7f))
            }
        }
        Text(pt.str("where"), style = Type.small, color = ink.copy(alpha = 0.75f))
        Text(pt.str("fig"), style = Type.display.copy(fontSize = Type.display.fontSize * 0.85f), color = ink)
        Text(pt.str("line"), style = Type.small, color = ink.copy(alpha = 0.85f))
        pt.optJSONObject("hotel")?.let { h ->
            Row(Modifier.padding(top = S.m).fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(ink.copy(alpha = 0.08f)).padding(S.m), verticalAlignment = Alignment.CenterVertically) {
                Icon("bed", size = 20.dp, color = ink.copy(alpha = 0.8f))
                Spacer(Modifier.width(S.m))
                Column(Modifier.weight(1f)) { Text(h.str("title"), style = Type.bodyStrong, color = ink); Text(h.str("detail"), style = Type.small, color = ink.copy(alpha = 0.7f)) }
                Column(horizontalAlignment = Alignment.End) { Text(h.str("text"), style = Type.amount, color = ink); Text(h.str("sub"), style = Type.small, color = ink.copy(alpha = 0.6f)) }
            }
        }
        pt.strOrNull("soft")?.let { Text(it, style = Type.small, color = ink.copy(alpha = 0.6f), modifier = Modifier.padding(top = S.m)) }
        pt.strs("notes").forEach { Text(it, style = Type.small, color = ink.copy(alpha = 0.6f), modifier = Modifier.padding(top = S.s)) }
        if (about) Text(pt.str("about"), style = Type.small, color = ink.copy(alpha = 0.85f), modifier = Modifier.padding(top = S.m))
    }
}

@Composable
private fun Best(b: JSONObject, open: (String) -> Unit) {
    Panel(b.str("title")) {
        Note(b.str("note"), modifier = Modifier.padding(start = S.l, end = S.l, top = S.m))
        b.objs("rows").forEach { r -> Divider(); CardLine(r, open) }
        b.strOrNull("off")?.let { Divider(); Note(it, modifier = Modifier.padding(S.l)) }
    }
}
@Composable
private fun CardLine(r: JSONObject, open: (String) -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth().pressable { open("tripcard:" + r.str("id")) }.padding(horizontal = S.l, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
        ToneIcon("cards", "")
        Spacer(Modifier.width(S.m))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(r.str("title"), style = Type.body, color = p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                if (r.str("badge").isNotEmpty()) { Spacer(Modifier.width(6.dp)); Tag(r.str("badge"), if (r.str("badge") == "Yours") "pos" else "") }
            }
            if (r.str("detail").isNotEmpty()) Text(r.str("detail"), style = Type.small, color = p.ink3)
        }
        if (r.str("text").isNotEmpty()) Column(horizontalAlignment = Alignment.End) { Text(r.str("text"), style = Type.amount, color = p.ink); Text(r.str("sub"), style = Type.small, color = p.ink3) }
        else Icon("chev", size = 16.dp, color = p.ink3)
    }
}

@Composable
private fun Get(g: JSONObject, open: (String) -> Unit) {
    Panel("Cards you can get") {
        val rows = g.objs("rows")
        if (rows.isEmpty()) Note(g.str("empty"), modifier = Modifier.padding(S.l))
        rows.forEachIndexed { i, r -> if (i > 0) Divider(); CardLine(r, open) }
        Divider()
        Column(Modifier.padding(horizontal = S.l, vertical = S.s)) {
            Note(g.str("note"))
            LinkButton(g.str("income")) { open("tripincome") }
        }
    }
}

@Composable
private fun Foot(f: JSONObject, open: (String) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp)) {
        Note(f.str("spend"))
        LinkButton("Change the monthly spending") { open("tripspend") }
        Note(f.str("checked"))
    }
}

/* ---------------- the sheets ---------------- */

/** One Trips card: what it takes for this trip, at your spending, and the card itself; and whether you have it. */
@Composable
fun TripCardSheet(d: JSONObject, save: Save) {
    val p = P
    if (d.optBoolean("gone")) { SheetBody("Card") { Note("This card isn't in the list any more.") }; return }
    var mine by remember { mutableStateOf(d.optBoolean("owned")) }
    var have by remember { mutableStateOf(d.str("have")) }
    var busy by remember { mutableStateOf(false) }
    val auto = d.optBoolean("auto")
    SheetBody(d.str("title")) {
        Text(d.str("head"), style = Type.body, color = p.ink2)
        SubHead(d.str("where"))
        KeyValues(d.objs("trip"))
        d.strs("warn").forEach { Spacer(Modifier.height(S.s)); Note(it, "warn") }
        val run = d.objs("run")
        if (run.isNotEmpty()) { SubHead(d.str("runHead")); KeyValues(run) }
        SubHead("The card")
        KeyValues(d.objs("card"))
        d.strOrNull("note")?.let { Spacer(Modifier.height(S.s)); Note(it) }
        SubHead(if (auto) "Your points" else "Got this card?")
        if (!auto) Panel(null) { SetRow("cards", "I have this card", "counts the points you already hold", right = { Toggle(mine, "I have this card") { mine = it } }) }
        if (mine || auto) InputField("Points on it now", have, "0", numeric = true) { have = it }
        Spacer(Modifier.height(S.xl))
        Primary("Save", busy) { busy = true; save("tripCard", JSONObject().put("id", d.str("id")).put("mine", mine).put("have", have)) { busy = false } }
    }
}

/** The income the cards you can get go by. */
@Composable
fun TripIncomeSheet(d: JSONObject, save: Save) {
    var v by remember { mutableStateOf(d.str("income")) }
    SheetBody("Your income a year") {
        Note("Only used to pick the cards you can apply for. It starts as your take-home pay × 12; banks usually look at pay before tax, so type that if you prefer.")
        InputField("Income a year (₹)", v, numeric = true) { v = it }
        Spacer(Modifier.height(S.xl))
        Primary("Save") { save("tripIncome", JSONObject().put("amount", v)) {} }
        if (d.optBoolean("incomeYours")) Ghost("Use my salary") { save("tripIncome", JSONObject().put("amount", "")) {} }
    }
}

/** The month of card spending the time and spending figures are worked out on. */
@Composable
fun TripSpendSheet(d: JSONObject, save: Save) {
    var a by remember { mutableStateOf(d.str("everyday")) }
    var b by remember { mutableStateOf(d.str("travel")) }
    SheetBody("Your month on a card") {
        Note(d.str("spendNote"))
        InputField("Everyday spending a month (₹)", a, numeric = true) { a = it }
        InputField("Flights and hotels a month (₹)", b, numeric = true) { b = it }
        Spacer(Modifier.height(S.xl))
        Primary("Save") { save("tripSpend", JSONObject().put("everyday", a).put("travel", b)) {} }
        if (d.optBoolean("typed")) Ghost("My real spending") { save("tripSpend", JSONObject().put("real", true)) {} }
    }
}
