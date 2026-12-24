package com.yashdobal.money.ui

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
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/**
 * Activity: search, filters, and every transaction, a card for each day (the engine's "activity" for `args`:
 * q, f, cat, card, acct, m, d, limit). `query` asks again with new args; `openTx` opens one transaction.
 */
@Composable
fun ActivityScreen(d: JSONObject, args: JSONObject, query: (JSONObject) -> Unit, openTx: (String, Boolean) -> Unit) {
    val p = P
    // the box keeps what you type; a search set from elsewhere (a subscription's "Transactions") comes with a new seq
    var q by remember(args.optLong("seq")) { mutableStateOf(args.str("q")) }
    // the search follows your typing, a moment after you stop
    LaunchedEffect(q) {
        if (q == args.str("q")) return@LaunchedEffect
        kotlinx.coroutines.delay(220)
        query(JSONObject(args.toString()).put("q", q).put("limit", 60))
    }
    val focus = LocalFocusManager.current
    Column(Modifier.fillMaxWidth().padding(bottom = S.xxl)) {
        Rise(0, "act-search") {
            val shape = RoundedCornerShape(16.dp)
            Row(Modifier.padding(horizontal = S.page).fillMaxWidth().height(52.dp).clip(shape).background(p.sheet).border(1.dp, p.line2, shape).padding(horizontal = S.l),
                verticalAlignment = Alignment.CenterVertically) {
                Icon("search", size = 19.dp, color = p.ink3)
                Spacer(Modifier.width(S.s))
                Box(Modifier.weight(1f)) {
                    if (q.isEmpty()) Text("Search payee, category, amount or note", style = Type.input.copy(fontSize = Type.body.fontSize), color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    BasicTextField(q, { q = it.take(60) }, singleLine = true, textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
                        modifier = Modifier.fillMaxWidth().semantics { contentDescription = "Search transactions" })
                }
                if (q.isNotEmpty()) Box(Modifier.size(40.dp).pressable { q = "" }.semantics { contentDescription = "Clear the search" }, contentAlignment = Alignment.Center) {
                    Icon("close", size = 16.dp, color = p.ink3)
                }
            }
        }
        Spacer(Modifier.height(S.m))
        Rise(1, "act-filters") {
            val f = args.str("f").ifEmpty { "all" }
            ChipLine(d.opts("filters"), f) { v ->
                val a = JSONObject(args.toString()).put("f", if (v == "all") "" else v).put("limit", 60)
                // the card picked under Cards goes when you leave Cards (and no card has bank payments)
                if (v != f && (f == "cards" || v == "bank")) a.put("card", "")
                query(a)
            }
        }
        // under Cards: which card
        val cards = d.opts("cards")
        if (cards.isNotEmpty()) {
            Spacer(Modifier.height(S.s))
            ChipLine(cards, args.str("card")) { v -> query(JSONObject(args.toString()).put("card", v).put("limit", 60)) }
        }
        val active = d.objs("active")
        if (active.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = S.page, vertical = S.s), horizontalArrangement = Arrangement.spacedBy(S.s)) {
                active.forEach { x ->
                    Chip("${x.str("label")}  ✕", true, small = true) { query(JSONObject(args.toString()).put(x.str("k"), "").put("limit", 60)) }
                }
            }
        }
        Spacer(Modifier.height(S.m))
        val days = d.objs("days")
        Rise(2, "act-list") {
            Column(Modifier.padding(horizontal = S.page), verticalArrangement = Arrangement.spacedBy(S.l)) {
                if (days.isEmpty()) Panel(null) { Text(d.str("empty"), style = Type.body, color = p.ink3, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(S.xl)) }
                days.forEach { day ->
                    Column {
                        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = S.xs)) {
                            Text(day.str("head"), style = Type.small.copy(fontWeight = Type.bodyStrong.fontWeight), color = p.ink2, modifier = Modifier.weight(1f))
                            Text(day.str("right"), style = Type.small, color = p.ink3)
                        }
                        Panel(null) {
                            day.objs("rows").forEachIndexed { i, r ->
                                if (i > 0) Divider()
                                TxLine(r) { openTx(r.str("id"), r.optBoolean("sms")) }
                            }
                        }
                    }
                }
                d.strOrNull("more")?.let { more ->
                    Box(Modifier.fillMaxWidth().height(50.dp).clip(RoundedCornerShape(14.dp)).border(1.dp, p.line2, RoundedCornerShape(14.dp))
                        .pressable { query(JSONObject(args.toString()).put("limit", args.optInt("limit", 60) + 120)) }, contentAlignment = Alignment.Center) {
                        Text(more, style = Type.bodyStrong, color = p.ink)
                    }
                }
            }
        }
    }
}

/** One transaction: its category's icon, the payee, where and what, the amount and the time. */
@Composable
fun TxLine(r: JSONObject, onClick: () -> Unit) {
    val p = P
    val unc = r.optBoolean("uncounted")
    Row(Modifier.fillMaxWidth().pressable(onClick = onClick).padding(horizontal = S.l, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(36.dp)) { CatIcon(r.str("cat")) }
        Spacer(Modifier.width(S.m))
        Column(Modifier.weight(1f)) {
            Text(r.str("title"), style = Type.body, color = if (unc) p.ink2 else p.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(r.str("detail"), style = Type.small, color = p.ink3, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.width(S.s))
        Column(horizontalAlignment = Alignment.End) {
            Text(r.str("text"), style = Type.amount, color = if (unc) p.ink3 else toneColor(p, r.str("tone")))
            if (r.str("clock").isNotEmpty()) Text(r.str("clock"), style = Type.small, color = p.ink3)
        }
    }
}
