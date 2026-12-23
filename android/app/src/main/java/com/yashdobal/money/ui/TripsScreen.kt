package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

/**
 * Trips: from any city to any city, the cheapest way to book the flight and the hotel, the points programmes that work
 * there, the best cards for them and the cards you can get. `set` changes one thing about the trip (the engine's
 * "setTrip"); `web` opens a page to look up today's prices.
 */
@Composable
fun TripsScreen(d: JSONObject, set: (String, Any?) -> Unit, open: (String) -> Unit, web: (String) -> Unit = {}, go: (String) -> Unit = {}, act: (String, JSONObject) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl), verticalArrangement = Arrangement.spacedBy(S.xl)) {
        d.optJSONObject("trip")?.let { t ->
            Rise(0, "trip-trip") { Ticket(t, set, open, act) }
            Rise(1, "trip-book") { BestWay(d, open, go, act) }
            Rise(2, "trip-how") { Details(t, set, web) }
        }
        d.optJSONObject("systems")?.let { x -> Rise(3, "trip-pts") { Systems(x, d.optJSONObject("trip")?.optJSONObject("to")?.str("name").orEmpty()) } }
        d.optJSONObject("best")?.let { b -> if (b.objs("rows").isNotEmpty()) Rise(4, "trip-best") { Best(b, set, open) } }
        d.optJSONObject("get")?.let { g -> Rise(5, "trip-get") { Get(g, open) } }
        d.optJSONObject("foot")?.let { f -> Rise(6, "trip-foot") { Foot(f, open) } }
    }
}

/** The ticket: two cities either side of a swap button; tap a city to search for another. */
@Composable
private fun Ticket(t: JSONObject, set: (String, Any?) -> Unit, open: (String) -> Unit, act: (String, JSONObject) -> Unit) {
    val p = P
    val again: (@Composable () -> Unit)? = if (t.optBoolean("touched")) { { LinkButton("Start again") { act("resetTrip", JSONObject()) } } } else null
    var turns by rememberSaveable { mutableStateOf(0) }
    val turn by animateFloatAsState(turns * 180f, spring(dampingRatio = 0.55f, stiffness = 260f), label = "swap")
    Panel("Your trip", trailing = again) {
        Row(Modifier.fillMaxWidth().padding(horizontal = S.s, vertical = S.m), verticalAlignment = Alignment.CenterVertically) {
            End("From", t.optJSONObject("from"), false, Modifier.weight(1f)) { open("tripplace:from") }
            Box(Modifier.size(48.dp).pressable { turns += 1; set("swap", true) }.semantics { contentDescription = "Swap the two cities" }, contentAlignment = Alignment.Center) {
                Box(Modifier.size(44.dp).clip(CircleShape).background(p.accent).graphicsLayer { rotationZ = turn }, contentAlignment = Alignment.Center) { Icon("swap", size = 20.dp, color = p.accentInk) }
            }
            End("To", t.optJSONObject("to"), true, Modifier.weight(1f)) { open("tripplace:to") }
        }
        // the tear line
        Canvas(Modifier.fillMaxWidth().height(2.dp)) {
            drawLine(p.line2, Offset(16.dp.toPx(), 1.dp.toPx()), Offset(size.width - 16.dp.toPx(), 1.dp.toPx()), strokeWidth = 2.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 6.dp.toPx())))
        }
        Column(Modifier.padding(vertical = S.s)) {
            Stepper("Travellers", t.optInt("people"), 1, 6) { set("people", it) }
            Stepper("Nights", t.optInt("nights"), 1, 30) { set("nights", it) }
        }
    }
}
/** The city as large as its longest word fits beside the other one. */
private fun fitted(name: String): androidx.compose.ui.text.TextStyle {
    val size = (220f / (name.split(" ", "\u00AD").maxOfOrNull { it.length } ?: 1)).coerceIn(15f, Type.title.fontSize.value)
    return Type.title.copy(fontSize = size.sp, lineHeight = (size * 1.15f).sp)
}
@Composable
private fun End(label: String, x: JSONObject?, right: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val p = P
    val name = x?.str("name").orEmpty()
    val shown = name.replace("nanthapuram", "nantha\u00ADpuram") // where a long name may break
    val side = if (right) TextAlign.End else TextAlign.Start
    Column(modifier.clip(RoundedCornerShape(14.dp)).pressable(onClick = onClick).padding(S.s).semantics { contentDescription = "$label $name. Change it" },
        horizontalAlignment = if (right) Alignment.End else Alignment.Start) {
        Text(label, style = Type.small, color = p.ink3)
        Text(shown, style = fitted(shown), color = p.ink, textAlign = side)
        Text(x?.str("sub").orEmpty(), style = Type.small, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = side)
    }
}

/** The answer, on the dark card: for the flight and for the hotel, the cheapest way open to you, then the others. */
@Composable
private fun BestWay(d: JSONObject, open: (String) -> Unit, go: (String) -> Unit, act: (String, JSONObject) -> Unit) {
    val p = P
    val ink = p.page
    var about by rememberSaveable { mutableStateOf(false) }
    val books = d.objs("book")
    Column(Modifier.fillMaxWidth().clip(Round).background(p.ink).padding(vertical = S.l)) {
        Row(Modifier.padding(horizontal = S.l), verticalAlignment = Alignment.CenterVertically) {
            Text("Best way to book", style = Type.heading, color = ink, modifier = Modifier.weight(1f))
            Box(Modifier.size(44.dp).pressable { about = !about }.semantics { contentDescription = "About Best way to book" }, contentAlignment = Alignment.Center) {
                Icon("info", size = 18.dp, color = ink.copy(alpha = 0.7f))
            }
        }
        AnimatedVisibility(about) { Text(d.str("about"), style = Type.small, color = ink.copy(alpha = 0.85f), modifier = Modifier.padding(horizontal = S.l).padding(bottom = S.m)) }
        d.strOrNull("warn")?.let { Text(it, style = Type.small, color = ink.copy(alpha = 0.85f), modifier = Modifier.padding(horizontal = S.l).padding(bottom = S.s)) }
        if (books.isEmpty()) Text("These two are too close to fly between. Turn on “I need a hotel” below to compare ways to book one.", style = Type.body, color = ink, modifier = Modifier.padding(horizontal = S.l))
        books.forEachIndexed { i, b ->
            if (i > 0) Box(Modifier.padding(horizontal = S.l, vertical = S.l).fillMaxWidth().height(1.dp).background(ink.copy(alpha = 0.16f)))
            OneBook(b, ink, open)
        }
        // the cost as a goal on Plan, in one tap
        d.optJSONObject("goal")?.let { g ->
            Column(Modifier.padding(horizontal = S.l)) {
                Box(Modifier.padding(vertical = S.l).fillMaxWidth().height(1.dp).background(ink.copy(alpha = 0.16f)))
                Text(g.str("title"), style = Type.bodyStrong, color = ink)
                Text(g.str("line"), style = Type.small, color = ink.copy(alpha = 0.75f), modifier = Modifier.padding(top = 2.dp))
                Row(Modifier.padding(top = S.m), verticalAlignment = Alignment.CenterVertically) {
                    if (g.str("button").isNotEmpty()) {
                        Box(Modifier.height(44.dp).clip(RoundedCornerShape(14.dp)).background(ink).pressable { act("tripGoal", JSONObject()) }.padding(horizontal = S.l), contentAlignment = Alignment.Center) {
                            Text(g.str("button"), style = Type.bodyStrong, color = p.ink)
                        }
                        Spacer(Modifier.width(S.l))
                    }
                    if (g.optBoolean("on")) Box(Modifier.height(44.dp).pressable { go("plan:goals") }, contentAlignment = Alignment.Center) { Text("See it on Plan", style = Type.bodyStrong, color = ink) }
                }
            }
        }
    }
}
@Composable
private fun OneBook(b: JSONObject, ink: Color, open: (String) -> Unit) {
    val what = b.str("what")
    var more by rememberSaveable(what) { mutableStateOf(false) }
    val rest = b.objs("ways"); val later = b.objs("later"); val soon = b.objs("soon")
    Row(Modifier.fillMaxWidth().padding(horizontal = S.l), verticalAlignment = Alignment.CenterVertically) {
        Text(b.str("title"), style = Type.bodyStrong, color = ink)
        Spacer(Modifier.width(S.m))
        Text(b.str("priceSub"), style = Type.small, color = ink.copy(alpha = 0.6f), textAlign = TextAlign.End, modifier = Modifier.weight(1f))
    }
    val w = b.optJSONObject("best")
    if (w == null) Text("About ${b.str("price")}. None of your cards saves anything on it.", style = Type.body, color = ink.copy(alpha = 0.85f), modifier = Modifier.padding(horizontal = S.l, vertical = S.s))
    else Row(Modifier.fillMaxWidth().pressable { open("tripway:$what|${w.str("id")}") }.padding(horizontal = S.l, vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.Bottom) {
                if (w.str("pay") == "Free") Text("Free", style = Type.title, color = ink) else SerifAmount(w.str("pay"), Type.title, ink)
                if (w.str("pay") != b.str("price")) { Spacer(Modifier.width(S.s)); Text(b.str("price"), style = Type.small.copy(textDecoration = TextDecoration.LineThrough), color = ink.copy(alpha = 0.55f), modifier = Modifier.padding(bottom = 5.dp)) }
            }
            Text(w.str("title"), style = Type.bodyStrong, color = ink)
            Text(w.str("line"), style = Type.small, color = ink.copy(alpha = 0.75f))
            if (!w.str("line").contains(w.str("save"))) Box(Modifier.padding(top = S.s).clip(RoundedCornerShape(50)).background(ink.copy(alpha = 0.14f)).padding(horizontal = 10.dp, vertical = 4.dp)) { Text(w.str("save"), style = Type.small, color = ink) }
        }
        Icon("chev", size = 18.dp, color = ink.copy(alpha = 0.6f))
    }
    b.strOrNull("tip")?.let { Text(it, style = Type.small, color = ink.copy(alpha = 0.8f), modifier = Modifier.padding(horizontal = S.l, vertical = 4.dp)) }
    b.optJSONObject("get")?.let { g -> Text("${g.str("title")} ${g.str("line")}", style = Type.small, color = ink.copy(alpha = 0.8f), modifier = Modifier.padding(horizontal = S.l, vertical = 4.dp)) }
    val n = rest.size + later.size + soon.size
    if (n > 0) {
        Box(Modifier.padding(horizontal = S.s).height(44.dp).clip(RoundedCornerShape(12.dp)).pressable { more = !more }.padding(horizontal = S.s), contentAlignment = Alignment.CenterStart) {
            Text(if (more) "Hide the other ways" else if (n == 1) "1 other way" else "$n other ways", style = Type.bodyStrong, color = ink)
        }
        AnimatedVisibility(more) {
            Column(Modifier.padding(horizontal = S.m).fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(ink.copy(alpha = 0.08f))) {
                rest.forEach { WayLine(it, what, ink, open) }
                if (soon.isNotEmpty()) Text("If you can wait", style = Type.small, color = ink.copy(alpha = 0.6f), modifier = Modifier.padding(start = S.m, top = S.m))
                soon.forEach { WayLine(it, what, ink, open) }
                if (later.isNotEmpty()) Text("If you had more points", style = Type.small, color = ink.copy(alpha = 0.6f), modifier = Modifier.padding(start = S.m, top = S.m))
                later.forEach { WayLine(it, what, ink, open) }
            }
        }
    }
}
@Composable
private fun WayLine(w: JSONObject, what: String, ink: Color, open: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().pressable { open("tripway:$what|${w.str("id")}") }.padding(horizontal = S.m, vertical = S.m), verticalAlignment = Alignment.CenterVertically) {
        Icon(w.str("icon"), size = 20.dp, color = ink.copy(alpha = 0.8f))
        Spacer(Modifier.width(S.m))
        Column(Modifier.weight(1f)) { Text(w.str("title"), style = Type.body, color = ink); Text(w.str("line"), style = Type.small, color = ink.copy(alpha = 0.65f)) }
        Spacer(Modifier.width(S.s))
        Column(horizontalAlignment = Alignment.End) { Text(w.str("pay"), style = Type.amount, color = ink); Text(w.str("save"), style = Type.small, color = ink.copy(alpha = 0.65f)) }
    }
}

/** The flight's class and fare, the hotel and its price, and when. */
@Composable
private fun Details(t: JSONObject, set: (String, Any?) -> Unit, web: (String) -> Unit) {
    Panel("Prices and dates") {
        if (t.optBoolean("flies")) Column(Modifier.padding(start = S.l, end = S.l, top = S.l)) {
            Label("FLIGHT")
            Seg(t.opts("cabins"), t.str("cabin")) { set("cabin", it) }
            Price("Fare for one, there and back (₹) · ${t.str("fareSub")}", t.str("fare"), t.str("fareUsual"), "our guess") { set("fare", it) }
            LinkButton("See today's fares") { web(t.str("flightLink")) }
        }
        ToggleRow("bed", "I need a hotel", if (t.optBoolean("stay")) "one room for every two people" else "off: only the flight is worked out", on = t.optBoolean("stay"), label = "I need a hotel") { v -> set("stay", if (v) null else false) }
        if (t.optBoolean("stay")) Column(Modifier.padding(horizontal = S.l)) {
            Seg(t.opts("tiers"), t.str("hotel")) { set("hotel", it.toIntOrNull() ?: 1) }
            Price("A room for a night (₹) · ${t.str("nightSub")}", t.str("night"), t.str("usual"), "the usual price") { set("night", it) }
            LinkButton("See today's hotel prices") { web(t.str("hotelLink")) }
        }
        Column(Modifier.padding(start = S.l, end = S.l, bottom = S.l)) {
            Label("When you want to go (if you know)", top = S.l)
            Row(Modifier.fillMaxWidth().horizontalScroll(androidx.compose.foundation.rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(S.s)) {
                t.opts("months").take(25).forEach { o -> Chip(o.label, o.key == t.str("when"), small = true) { set("when", o.key.ifEmpty { null }) } }
            }
        }
    }
}
/** A price you can type over; emptied, it goes back to the app's own. */
@Composable
private fun Price(label: String, value: String, usual: String, back: String, set: (Any?) -> Unit) {
    var v by remember(value, usual) { mutableStateOf(value) }
    InputField(label, v, usual, numeric = true) { v = it }
    if (v != value) LinkButton(if (v.isEmpty()) "Use $back" else "Use this price") { set(v.toDoubleOrNull()?.let { Math.round(it) }) }
}

/** The points programmes that work for this route and this place. */
@Composable
private fun Systems(x: JSONObject, to: String) {
    val flight = x.objs("flight"); val hotel = x.objs("hotel"); val none = x.strOrNull("none")
    Panel("Points for $to") {
        if (flight.isNotEmpty() || none != null) {
            Box(Modifier.padding(start = S.l, top = S.l)) { Label("FLIGHTS") }
            flight.forEachIndexed { i, r -> if (i > 0) Divider(); SystemLine(r, "trips") }
            none?.let { Note(it, modifier = Modifier.padding(horizontal = S.l, vertical = S.s)) }
        }
        if (hotel.isNotEmpty()) {
            Box(Modifier.padding(start = S.l, top = S.l)) { Label("HOTELS") }
            hotel.forEachIndexed { i, r -> if (i > 0) Divider(); SystemLine(r, "bed") }
        }
        Divider()
        Note("“Check first” means the figure is an estimate or from a blog, not the programme's own page.", modifier = Modifier.padding(S.l))
    }
}
@Composable
private fun SystemLine(r: JSONObject, icon: String) {
    val p = P
    Row(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = S.m)) {
        ToneIcon(icon, if (r.isNull("yours")) "" else "pos")
        Spacer(Modifier.width(S.m))
        Column(Modifier.weight(1f)) {
            Text(r.str("title"), style = Type.bodyStrong, color = p.ink)
            Text(r.str("price"), style = Type.body, color = p.ink)
            Text(r.str("line"), style = Type.small, color = p.ink3)
            r.strOrNull("yours")?.let { Text(it, style = Type.small, color = p.accent, modifier = Modifier.padding(top = 4.dp)) }
            r.strOrNull("others")?.let { Text(it, style = Type.small, color = p.ink3, modifier = Modifier.padding(top = 4.dp)) }
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (r.str("worth").isNotEmpty()) Tag("${r.str("rate")} · ${r.str("worth")}", if (r.str("rate") == "Good value") "pos" else "")
                if (!r.optBoolean("sure")) Tag("Check first", "warn")
            }
        }
    }
}

@Composable
private fun Best(b: JSONObject, set: (String, Any?) -> Unit, open: (String) -> Unit) {
    Panel(b.str("title")) {
        val airs = b.opts("airs")
        if (airs.size > 1) Box(Modifier.padding(start = S.l, end = S.l, top = S.l)) { Seg(airs, b.str("air")) { set("air", if (it == b.str("preferred")) null else it) } }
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

/** The place search behind each end of the ticket: a few ideas, then what fits as you type. */
@Composable
fun PlaceSheet(end: String, search: suspend (String) -> JSONObject?, pick: (String) -> Unit) {
    val p = P
    var q by rememberSaveable { mutableStateOf("") }
    var d by remember { mutableStateOf<JSONObject?>(null) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(q) { d = search(q) }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    val rows = d?.objs("rows").orEmpty()
    SheetBody(if (end == "from") "Where from?" else "Where to?") {
        val shape = RoundedCornerShape(14.dp)
        Row(Modifier.padding(top = S.m).fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, p.line2, shape).padding(horizontal = S.l, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon("search", size = 20.dp, color = p.ink3)
            Spacer(Modifier.width(S.m))
            Box(Modifier.weight(1f)) {
                if (q.isEmpty()) Text("Any city, in India or abroad", style = Type.input, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
                BasicTextField(q, { q = it.take(40) }, singleLine = true, textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, autoCorrectEnabled = false, imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { if (q.isNotBlank()) rows.firstOrNull()?.let { pick(it.str("id")) } }),
                    modifier = Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = "Search a city" })
            }
        }
        if (d != null && rows.isEmpty()) Note("No place called “${q.trim()}” in the list. Try the nearest bigger city, or its older name.", modifier = Modifier.padding(top = S.l))
        if (rows.isNotEmpty()) {
            Label(if (d?.optBoolean("ideas") == true) "IDEAS" else "PLACES", top = S.xl)
            Panel(null) {
                rows.forEachIndexed { i, r ->
                    if (i > 0) Divider()
                    Row(Modifier.fillMaxWidth().pressable { pick(r.str("id")) }.padding(horizontal = S.l, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) { Text(r.str("name"), style = Type.body, color = p.ink); Text(r.str("sub"), style = Type.small, color = p.ink3) }
                        Text(r.str("air"), style = Type.small, color = p.ink3)
                    }
                }
            }
        }
    }
}

/** One way to book, step by step, with the sum behind it. */
@Composable
fun TripWaySheet(d: JSONObject) {
    val p = P
    SheetBody(d.str("title")) {
        Text(d.str("where"), style = Type.body, color = p.ink2)
        d.strOrNull("code")?.let { c ->
            val clip = LocalClipboardManager.current
            var copied by remember { mutableStateOf(false) }
            val shape = RoundedCornerShape(14.dp)
            Row(Modifier.padding(top = S.l).fillMaxWidth().height(56.dp).clip(shape).background(p.sheet).border(1.dp, p.accent, shape).pressable { clip.setText(AnnotatedString(c)); copied = true }.padding(horizontal = S.l),
                verticalAlignment = Alignment.CenterVertically) {
                Text(c, style = Type.heading, color = p.ink, modifier = Modifier.weight(1f))
                Text(if (copied) "Copied" else "Copy", style = Type.bodyStrong, color = p.accent)
            }
        }
        SubHead("What to do")
        d.strs("steps").forEachIndexed { i, t ->
            Row(Modifier.padding(bottom = S.m)) {
                Box(Modifier.size(26.dp).clip(CircleShape).background(p.accent), contentAlignment = Alignment.Center) { Text("${i + 1}", style = Type.small, color = p.accentInk) }
                Spacer(Modifier.width(S.m))
                Text(t, style = Type.body, color = p.ink, modifier = Modifier.weight(1f).padding(top = 2.dp))
            }
        }
        SubHead("The sum")
        KeyValues(d.objs("sums"))
        Spacer(Modifier.height(S.s))
        Note(d.str("price"))
        d.strs("notes").forEach { Spacer(Modifier.height(S.s)); Note(it) }
    }
}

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
        if (!auto) Panel(null) { ToggleRow("cards", "I have this card", "counts the points you already hold", on = mine, label = "I have this card") { mine = it } }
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
