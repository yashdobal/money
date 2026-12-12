package com.yashdobal.money.ui

import androidx.compose.animation.core.Animatable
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
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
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
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- what Cards shows (rust/mobile/src/cards.rs cards()) ---------------- */

data class Face(val key: String, val name: String, val label: String, val owed: String, val badge: String, val tone: String,
                val nums: String, val net: String, val colors: List<Color>, val ink: Color,
                val stmtDay: String = "", val dueDay: String = "", val limit: String = "")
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
        hex(o.s("ink").ifEmpty { "#F5F5F3" }), o.s("stmtDay"), o.s("dueDay"), o.s("limit"))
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
 * the cards, the best card to use today, and every card as a wallet (tap one for everything about it).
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
                else Wallet(v.cards) { open("card:$it") }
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

/**
 * Every card as a wallet: the cards overlap, each showing its top edge (its name and where its bill stands), the last
 * one whole. They deal in from above, one after another.
 */
@Composable
private fun Wallet(cards: List<Face>, open: (String) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val cardH = maxWidth / 1.586f
        val peek = 66.dp
        Box(Modifier.fillMaxWidth().height(peek * (cards.size - 1) + cardH)) {
            cards.forEachIndexed { i, f ->
                val a = remember { Animatable(0f) }
                LaunchedEffect(Unit) { kotlinx.coroutines.delay(70L * i); a.animateTo(1f, Springs.move()) }
                CardFace(f, Modifier.offset(y = peek * i).graphicsLayer {
                    alpha = a.value.coerceIn(0f, 1f); translationY = (1f - a.value) * -40.dp.toPx()
                }) { open(f.key) }
            }
        }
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

/** The card, which turns over when tapped to show its back. */
@Composable
fun FlipCard(f: Face) {
    var flipped by rememberSaveable(f.key) { mutableStateOf(false) }
    val turn by animateFloatAsState(if (flipped) 180f else 0f, Springs.move(), label = "flip")
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.fillMaxWidth().graphicsLayer { rotationY = turn; cameraDistance = 14f * density }.pressable { flipped = !flipped }) {
            if (turn <= 90f) CardFace(f) else CardBack(f, Modifier.graphicsLayer { rotationY = 180f })
        }
        Spacer(Modifier.height(S.s))
        Text(if (flipped) "Tap the card to turn it back" else "Tap the card to see its details", style = Type.small, color = P.ink3)
    }
}
