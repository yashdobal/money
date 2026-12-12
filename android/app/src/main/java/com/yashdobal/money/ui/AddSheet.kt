package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

/* ---------------- the add sheet's choices (rust/mobile/src/views.rs add_form()) ---------------- */

data class Bank(val key: String, val label: String, val full: String)
data class AddForm(val today: String, val yesterday: String, val cats: List<String>, val banks: List<Bank>, val cards: List<Opt>,
                   val inPick: List<Opt>, val cardIn: List<Opt>)

private fun JSONObject.s(k: String) = if (isNull(k)) "" else optString(k)
private fun <T> JSONArray?.map(f: (JSONObject) -> T): List<T> = if (this == null) emptyList() else (0 until length()).map { f(getJSONObject(it)) }

fun parseAddForm(o: JSONObject): AddForm {
    val cats = o.optJSONArray("cats")
    return AddForm(
        today = o.s("today"), yesterday = o.s("yesterday"),
        cats = if (cats == null) emptyList() else (0 until cats.length()).map { cats.getString(it) },
        banks = o.optJSONArray("banks").map { Bank(it.s("key"), it.s("label"), it.s("full")) },
        cards = o.optJSONArray("cards").map { Opt(it.s("key"), it.s("label")) },
        inPick = o.optJSONArray("inPick").map { Opt(it.s("key"), it.s("label"), it.s("key")) },
        cardIn = o.optJSONArray("cardIn").map { Opt(it.s("key"), it.s("label"), it.s("key")) },
    )
}

/** What the add sheet hands the engine (the "add" action): see views.rs add(). */
data class AddResult(val error: String?, val field: String)

/**
 * Add money the alerts missed: money out (what for, its category, what you paid with) or money in (salary, from
 * someone, paid back, a refund; on a card a bill payment, a refund or cashback), and when. The same choices and
 * rules as the website's add sheet; the engine does the adding and the app saves it to your account.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddSheet(f: AddForm, save: (JSONObject, (AddResult) -> Unit) -> Unit) {
    val p = P
    val firstBank = f.banks.firstOrNull()?.key ?: "cash"
    val second = if (f.banks.size > 1) f.banks[1].key else firstBank
    val isCard = { k: String -> f.cards.any { it.key == k } }
    var dir by rememberSaveable { mutableStateOf("out") }
    var amount by rememberSaveable { mutableStateOf("") }
    var desc by rememberSaveable { mutableStateOf("") }
    var cat by rememberSaveable { mutableStateOf("Food & dining") }
    var acct by rememberSaveable { mutableStateOf(firstBank) }
    var into by rememberSaveable { mutableStateOf(second) }
    var kind by rememberSaveable { mutableStateOf(if (isCard(second)) "Card payment" else "Salary") }
    var whenPick by rememberSaveable { mutableStateOf("today") }
    var date by rememberSaveable { mutableStateOf(f.yesterday) }
    var busy by remember { mutableStateOf(false) }
    var err by remember { mutableStateOf(AddResult(null, "")) }

    val inn = dir == "in"
    val cardIn = isCard(into)
    val bill = inn && cardIn && kind == "Card payment"
    val cardName = f.cards.firstOrNull { it.key == into }?.label ?: ""
    val hint = when {
        !inn -> "Auto to office"
        cardIn && kind == "Other income" -> "Cashback"
        else -> when (kind) { "Salary" -> "Salary from work"; "Money in" -> "Who sent it"; "Paid back" -> "A friend, for dinner"; "Refunds" -> "A shop's refund"; else -> "What it's for" }
    }

    fun submit() {
        if (busy) return
        val d = when (whenPick) { "today" -> f.today; "yest" -> f.yesterday; else -> date }
        val a = JSONObject().put("dir", dir).put("amount", amount).put("desc", desc).put("cat", cat).put("acct", acct)
            .put("into", into).put("kind", kind).put("date", d)
        busy = true
        save(a) { r -> busy = false; err = r }
    }

    Column(Modifier.fillMaxWidth().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xl)) {
        Text("Add a payment", style = Type.title, color = p.ink)
        Spacer(Modifier.height(S.l))
        Seg(listOf(Opt("out", "Money out"), Opt("in", "Money in")), dir) { dir = it; err = AddResult(null, "") }
        Spacer(Modifier.height(S.l))
        AmountField(amount, err.field == "amount") { amount = it.filter { c -> c.isDigit() || c == '.' }.take(10); err = AddResult(null, "") }
        if (err.field == "amount") FieldError(err.error ?: "")

        AnimatedVisibility(!bill) {
            Column {
                Spacer(Modifier.height(S.l))
                Label(if (inn) "From / what for" else "What for")
                TextLine(desc, hint, err.field == "desc") { desc = it; err = AddResult(null, "") }
                if (err.field == "desc") FieldError(err.error ?: "")
            }
        }

        AnimatedContent(inn, transitionSpec = { fadeIn(Springs.move()) togetherWith fadeOut(Springs.move()) }, label = "dir") { moneyIn ->
            Column {
                if (!moneyIn) {
                    Label("Category", top = S.xl)
                    Chips(f.cats.map { Opt(it, it, it) }, cat) { cat = it }
                    Label("Paid with", top = S.xl)
                    Chips(f.banks.map { Opt(it.key, it.label) } + f.cards + Opt("cash", "Cash"), acct) { acct = it }
                } else {
                    Label("Received in", top = S.xl)
                    Chips(f.banks.map { Opt(it.key, it.full) } + f.cards + Opt("cash", "Cash"), into) { v ->
                        // the kinds differ for a card: keep the one picked when it fits, else the first that does
                        if (isCard(v) && f.cardIn.none { it.key == kind }) kind = "Card payment"
                        if (!isCard(v) && f.inPick.none { it.key == kind }) kind = "Salary"
                        into = v
                    }
                    Label("What is it", top = S.xl)
                    Chips(if (cardIn) f.cardIn else f.inPick, kind) { kind = it }
                    Spacer(Modifier.height(S.m))
                    Text(
                        when {
                            bill -> "A payment towards the $cardName bill, from somewhere these emails don't cover. A payment from your bank account is found by itself."
                            cardIn -> "Money back on $cardName comes off what the card owes, and off your spending."
                            else -> "A salary added here counts as that month's salary, and money into a bank goes into its balance."
                        }, style = Type.small, color = p.ink2,
                    )
                }
            }
        }

        Label("When", top = S.xl)
        DayChips(f.today, f.yesterday, when (whenPick) { "today" -> f.today; "yest" -> f.yesterday; else -> date }) { d ->
            whenPick = when (d) { f.today -> "today"; f.yesterday -> "yest"; else -> "pick" }; date = d
        }
        if (err.error != null && err.field.isEmpty()) FieldError(err.error ?: "")

        Spacer(Modifier.height(S.xl))
        Primary(if (bill) "Record payment" else if (inn) "Add money in" else "Add payment", busy) { submit() }
    }

}

internal fun utc(iso: String): Long = runCatching { LocalDate.parse(iso).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }.getOrDefault(System.currentTimeMillis())
internal fun iso(utcMs: Long): String = Instant.ofEpochMilli(utcMs).atZone(ZoneOffset.UTC).toLocalDate().toString()
internal fun niceDay(iso: String): String = runCatching { LocalDate.parse(iso).format(DateTimeFormatter.ofPattern("EEE d MMM", Locale.ENGLISH)) }.getOrDefault(iso)

@Composable
internal fun Label(text: String, top: androidx.compose.ui.unit.Dp = 0.dp) {
    Text(text, style = Type.eyebrow, color = P.ink3, modifier = Modifier.padding(top = top, bottom = S.s, start = 2.dp))
}

@Composable
internal fun FieldError(text: String) {
    Text(text, style = Type.small, color = P.alert, modifier = Modifier.padding(top = S.xs, start = 2.dp))
}

/** The amount, big: a small ₹ and the figure in the serif. Opens with the number keys up. */
@Composable
internal fun AmountField(value: String, bad: Boolean, onChange: (String) -> Unit) {
    val p = P
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    val shape = RoundedCornerShape(16.dp)
    Row(Modifier.fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, if (bad) p.alert else p.line2, shape).padding(horizontal = S.l, vertical = S.m),
        verticalAlignment = Alignment.CenterVertically) {
        Text("₹", style = Type.heading.copy(fontSize = 22.sp, fontWeight = FontWeight(600)), color = p.ink2)
        Spacer(Modifier.width(S.s))
        Box(Modifier.weight(1f)) {
            val big = Type.display.copy(fontSize = 44.sp, lineHeight = 52.sp, fontFeatureSettings = "tnum")
            if (value.isEmpty()) Text("0", style = big, color = p.ink3)
            BasicTextField(value, onChange, singleLine = true, textStyle = big.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Next),
                modifier = Modifier.fillMaxWidth().focusRequester(focus))
        }
    }
}

@Composable
internal fun TextLine(value: String, hint: String, bad: Boolean, onChange: (String) -> Unit) {
    val p = P
    val shape = RoundedCornerShape(14.dp)
    Box(Modifier.fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, if (bad) p.alert else p.line2, shape).padding(horizontal = S.l, vertical = 14.dp)) {
        if (value.isEmpty()) Text(hint, style = Type.input, color = p.ink3)
        BasicTextField(value, onChange, singleLine = true, textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(),
            modifier = Modifier.fillMaxWidth())
    }
}

/** Today, Yesterday or a day from the calendar (none after today). `day` is yyyy-mm-dd. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DayChips(today: String, yesterday: String, day: String, onDay: (String) -> Unit) {
    val p = P
    var picking by remember { mutableStateOf(false) }
    val other = day != today && day != yesterday
    Chips(listOf(Opt("today", "Today"), Opt("yest", "Yesterday"), Opt("pick", if (other) niceDay(day) else "Pick a date")),
        when (day) { today -> "today"; yesterday -> "yest"; else -> "pick" }) {
        when (it) { "today" -> onDay(today); "yest" -> onDay(yesterday); else -> picking = true }
    }
    if (picking) {
        val todayUtc = utc(today)
        val state = rememberDatePickerState(initialSelectedDateMillis = utc(if (other) day else yesterday), selectableDates = object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long) = utcTimeMillis <= todayUtc
            override fun isSelectableYear(year: Int) = year <= LocalDate.parse(today).year
        })
        DatePickerDialog(onDismissRequest = { picking = false },
            confirmButton = { TextButton({ state.selectedDateMillis?.let { onDay(iso(it)) }; picking = false }) { Text("Use this day", style = Type.bodyStrong, color = p.accent) } },
            dismissButton = { TextButton({ picking = false }) { Text("Cancel", style = Type.bodyStrong, color = p.ink2) } }) {
            DatePicker(state, showModeToggle = false)
        }
    }
}

/** The day before a yyyy-mm-dd day. */
fun dayBefore(iso: String): String = runCatching { LocalDate.parse(iso).minusDays(1).toString() }.getOrDefault(iso)
