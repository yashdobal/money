package com.yashdobal.money.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** What a form sends: the change's name, its fields, and what to do with the engine's answer. */
typealias Save = (String, JSONObject, (AddResult) -> Unit) -> Unit

/** Add a goal: what for, the target, what's saved already, by when, and how much it matters. */
@Composable
fun GoalSheet(save: Save) {
    var name by rememberSaveable { mutableStateOf("") }
    var target by rememberSaveable { mutableStateOf("") }
    var start by rememberSaveable { mutableStateOf("") }
    var date by rememberSaveable { mutableStateOf("") }
    var prio by rememberSaveable { mutableStateOf("2") }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    SheetBody("Add a goal") {
        InputField("What for", name, "Laptop") { name = it; err = null }
        Row(horizontalArrangement = Arrangement.spacedBy(S.m)) {
            Column(Modifier.weight(1f)) { InputField("Target (₹)", target, "1,20,000", numeric = true) { target = it; err = null } }
            Column(Modifier.weight(1f)) { InputField("Already saved (₹)", start, "0", numeric = true) { start = it } }
        }
        DateField("By", date, "When you want it by") { date = it }
        Label("Priority", top = S.l)
        Seg(listOf(Opt("1", "High"), Opt("2", "Medium"), Opt("3", "Low")), prio) { prio = it }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        Primary("Add goal", busy) {
            busy = true
            save("addGoal", JSONObject().put("name", name).put("target", target).put("start", start).put("date", date).put("prio", prio)) { busy = false; err = it.error }
        }
    }
}

/** Money moved to a goal: how much, and on which day. */
@Composable
fun MoveSheet(d: JSONObject, save: Save) {
    if (d.optBoolean("gone")) { SheetBody("Move money") { Note("This goal isn't there any more.") }; return }
    var amount by rememberSaveable { mutableStateOf(d.str("amount")) }
    var day by rememberSaveable { mutableStateOf(d.str("today")) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    SheetBody("Move money to ${d.str("name")}") {
        Label("Amount", top = S.m)
        AmountField(amount, err != null) { amount = it.filter { c -> c.isDigit() || c == '.' }.take(12); err = null }
        err?.let { FieldError(it) }
        Label("Moved on", top = S.xl)
        DayChips(d.str("today"), dayBefore(d.str("today")), day) { day = it }
        Spacer(Modifier.height(S.xl))
        Primary("Save", busy) {
            busy = true
            save("move", JSONObject().put("goal", d.str("id")).put("amount", amount).put("date", day)) { busy = false; err = it.error }
        }
    }
}

/**
 * A goal's amount for this month (the month runs from the 1st, and the amount stays put all month): the plan's own
 * suggestion, or what you'll actually move. As you type, what the months after then ask for: anything not moved is
 * shared over them, and moving more makes them smaller.
 */
@Composable
fun GoalMonthSheet(d: JSONObject, save: Save) {
    val p = P
    if (d.optBoolean("gone")) { SheetBody("This month") { Note("This goal isn't there any more.") }; return }
    val month = d.str("month")
    val suggested = Math.round(d.optDouble("suggested", 0.0)).toString()
    var amount by rememberSaveable { mutableStateOf(d.str("amount")) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    SheetBody("${d.str("name")} in $month") {
        Note(d.str("note"))
        Label("You'll move in $month", top = S.l)
        AmountField(amount, err != null) { amount = it.filter { c -> c.isDigit() }.take(9); err = null }
        err?.let { FieldError(it) }
        Row(Modifier.padding(top = S.s), horizontalArrangement = Arrangement.spacedBy(S.s)) {
            Chip("${d.str("suggestedText")} · on track", amount == suggested, small = true) { amount = suggested; err = null }
        }
        val after = d.optInt("after")
        if (after > 0) {
            val v = amount.toDoubleOrNull() ?: d.optDouble("suggested", 0.0)
            val left = kotlin.math.max(v - d.optDouble("moved", 0.0), 0.0)
            val next = kotlin.math.ceil(kotlin.math.max(d.optDouble("still", 0.0) - left, 0.0) / after)
            Text("Then from ${d.str("nextMonth")}: ${rupees(next)} a month, once $month's amount is moved.",
                style = Type.body, color = p.ink, modifier = Modifier.padding(top = S.l))
        }
        if (d.str("movedText").isNotEmpty()) Text(d.str("movedText"), style = Type.small, color = p.ink3, modifier = Modifier.padding(top = S.xs))
        Spacer(Modifier.height(S.xl))
        Primary("Save", busy) {
            busy = true
            // the plan's own amount is just the plan's (not "your amount")
            val v = if (amount.trim() == suggested) "" else amount
            save("setGoalMonth", JSONObject().put("id", d.str("id")).put("amount", v)) { busy = false; err = it.error }
        }
        if (d.optBoolean("mine")) Ghost("Use the plan's ${d.str("suggestedText")}") {
            busy = true
            save("setGoalMonth", JSONObject().put("id", d.str("id")).put("amount", "")) { busy = false; err = it.error }
        }
    }
}

/** One subscription: the price, when it charges next, a month and a year, every charge so far. */
@Composable
fun SubSheet(d: JSONObject, open: (String) -> Unit, web: (String) -> Unit, act: (String, JSONObject) -> Unit) {
    val p = P
    if (d.optBoolean("gone")) { SheetBody("Subscription") { Note("This one isn't charging any more, so it's off the list.") }; return }
    SheetBody(d.str("name")) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            LetterIcon(d.str("letter"), d.optInt("hue"), size = 48.dp)
            Spacer(Modifier.width(S.m))
            Text(d.str("line"), style = Type.body, color = p.ink2)
        }
        Row(Modifier.padding(top = S.m), verticalAlignment = Alignment.CenterVertically) {
            SerifAmount(d.str("text"), Type.display.copy(fontSize = Type.display.fontSize * 0.75f))
            Spacer(Modifier.width(S.m))
            Tag(d.str("pill"), if (d.optBoolean("late")) "warn" else "")
        }
        d.strOrNull("change")?.let { Text(it, style = Type.small, color = p.ink2, modifier = Modifier.padding(top = S.xs)) }
        Row(Modifier.padding(top = S.l), horizontalArrangement = Arrangement.spacedBy(S.s)) {
            Mini("A month", d.str("monthly"), Modifier.weight(1f)); Mini("A year", d.str("yearly"), Modifier.weight(1f)); Mini("Paid so far", d.str("paid"), Modifier.weight(1f))
        }
        d.strOrNull("lateNote")?.let { Spacer(Modifier.height(S.m)); Note(it, "warn") }
        val charges = d.objs("charges")
        SubHead("Charges (${charges.size})")
        if (charges.isNotEmpty()) Panel(null) { charges.forEachIndexed { i, c -> if (i > 0) Divider(); ListRow(c.str("title"), value = c.str("text")) } }
        Spacer(Modifier.height(S.s))
        Note(d.str("note"))
        Spacer(Modifier.height(S.l))
        val mine = d.strOrNull("mine")
        Row(horizontalArrangement = Arrangement.spacedBy(S.s)) {
            Chip("Transactions", false, small = true) { open("activity?q=" + d.str("q")) }
            when {
                mine != null -> {
                    Chip("Edit", false, small = true) { open("subform:$mine") }
                    Chip("Remove", false, small = true) { act("delSub", JSONObject().put("id", mine)) }
                }
                d.optBoolean("hidden") -> Chip("Put back on the list", false, small = true) { act("hideSub", JSONObject().put("key", d.str("key")).put("hide", false)) }
                else -> {
                    Chip("Edit", false, small = true) { open("subform:found:" + d.str("key")) }
                    Chip("Take off the list", false, small = true) { act("hideSub", JSONObject().put("key", d.str("key")).put("hide", true)) }
                }
            }
        }
    }
}
@Composable
private fun Mini(label: String, value: String, modifier: Modifier) {
    val p = P
    Column(modifier.clip(RoundedCornerShape(14.dp)).background(p.fill).padding(S.m)) {
        Text(label, style = Type.small, color = p.ink2)
        Text(value, style = Type.amount, color = p.ink)
    }
}

/** Add a subscription yourself, or change one (yours, or one Money found: saved as yours). */
@Composable
fun SubFormSheet(d: JSONObject, save: Save, remove: (String) -> Unit) {
    var name by rememberSaveable { mutableStateOf(d.str("name")) }
    var amount by rememberSaveable { mutableStateOf(d.str("amount")) }
    var every by rememberSaveable { mutableStateOf(d.str("every")) }
    var first by rememberSaveable { mutableStateOf(d.str("first")) }
    var on by rememberSaveable { mutableStateOf(d.str("on")) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val id = d.strOrNull("id")
    SheetBody(d.str("title")) {
        if (d.optBoolean("found")) Note("Save it with the right price or date and it becomes one of yours; Money's own guess then steps aside.")
        InputField("Name", name, "Netflix") { name = it; err = null }
        InputField("What it charges (₹)", amount, "649", numeric = true) { amount = it; err = null }
        Label("How often", top = S.l)
        Chips(d.opts("everies"), every) { every = it }
        DateField("Next charge", first) { first = it; err = null }
        Label("Paid from", top = S.l)
        Chips(d.opts("ons"), on) { on = it }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        Primary(d.str("button"), busy) {
            busy = true
            save("saveSub", JSONObject().put("id", id ?: "").put("found", d.optBoolean("found")).put("name", name).put("amount", amount)
                .put("every", every).put("first", first).put("on", on)) { busy = false; err = it.error }
        }
        if (id != null) Ghost("Remove") { remove(id) }
    }
}
