package com.yashdobal.money.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- small pieces for the forms ---------------- */

/** Words over a few lines (a note, a pasted setup). */
@Composable
fun NoteField(label: String, value: String, hint: String = "", onChange: (String) -> Unit) {
    val p = P
    val shape = RoundedCornerShape(14.dp)
    Column(Modifier.fillMaxWidth().padding(top = S.m)) {
        Label(label)
        Box(Modifier.fillMaxWidth().heightIn(min = 96.dp).clip(shape).background(p.sheet).border(1.dp, p.line2, shape).padding(horizontal = S.l, vertical = 14.dp)) {
            if (value.isEmpty() && hint.isNotEmpty()) Text(hint, style = Type.input, color = p.ink3)
            BasicTextField(value, { onChange(it.take(4000)) }, textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = label })
        }
    }
}

/** A number saved on its own when you leave the box or press Done (the salary settings). */
@Composable
fun CommitField(label: String, start: String, hint: String = "", modifier: Modifier = Modifier, commit: (String) -> Unit) {
    val p = P
    val shape = RoundedCornerShape(14.dp)
    var v by remember(start) { mutableStateOf(start) }
    var focused by remember { mutableStateOf(false) }
    fun done() { if (v != start) commit(v) }
    Column(modifier.padding(top = S.m)) {
        Label(label)
        Box(Modifier.fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, if (focused) p.accent else p.line2, shape).padding(horizontal = S.l, vertical = 14.dp)) {
            if (v.isEmpty() && hint.isNotEmpty()) Text(hint, style = Type.input, color = p.ink3, maxLines = 1)
            BasicTextField(v, { v = it.filter { c -> c.isDigit() || c == '.' }.take(12) }, singleLine = true,
                textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { done() }),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = label }.onFocusChanged { f ->
                    if (focused && !f.isFocused) done()
                    focused = f.isFocused
                })
        }
    }
}

/** Two things side by side. */
@Composable
fun Pair2(a: @Composable (Modifier) -> Unit, b: @Composable (Modifier) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(S.m)) {
        a(Modifier.weight(1f)); b(Modifier.weight(1f))
    }
}

/** A plain list of rows from the engine ({title, detail, text, tone}). */
@Composable
fun Rows(list: List<JSONObject>) {
    if (list.isEmpty()) return
    Panel(null) { list.forEachIndexed { i, r -> if (i > 0) Divider(); ListRow(r.str("title"), r.str("detail"), r.str("text").ifEmpty { null }, r.str("tone")) } }
}

/** A line saying how a sum comes out ("Take-home: …"). */
@Composable
fun OutLine(text: String, tone: String = "") {
    val p = P
    if (text.isEmpty()) return
    Text(text, style = Type.body, color = if (tone.isEmpty()) p.ink else toneColor(p, tone),
        modifier = Modifier.padding(top = S.m).fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(p.fill).padding(S.m))
}

/* ---------------- a transaction ---------------- */

/**
 * One transaction (the engine's "tx"): change its category (and save a payee rule), mark it spent for someone else
 * or a friend paying you back, add a note; say a bank payment was a card bill or money to family; mark a card payment
 * reversed or refunded; delete one you added.
 */
@Composable
fun TxSheet(d: JSONObject, keep: Save, act: (String, JSONObject) -> Unit, close: () -> Unit, openUrl: (String) -> Unit) {
    val p = P
    val h = d.optJSONObject("head") ?: JSONObject()
    val id = d.str("id")
    var err by remember { mutableStateOf<String?>(null) }
    // a long sheet (category, switches, a note): it scrolls, so nothing is out of reach
    Column(Modifier.fillMaxWidth().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xxl)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (d.str("mode") == "rev") ToneIcon("undo", if (d.optBoolean("gone")) "alert" else "info") else CatIcon(h.str("cat"), 48.dp)
            Spacer(Modifier.width(S.m))
            Column(Modifier.weight(1f)) {
                SerifAmount(h.str("amount"), Type.figure, color = if (d.optBoolean("gone")) p.ink3 else toneColor(p, h.str("tone")).let { if (h.str("tone").isEmpty()) p.ink else it })
                Text(h.str("when"), style = Type.small, color = p.ink3)
            }
        }
        Spacer(Modifier.height(S.m))
        Text(h.str("title"), style = Type.heading, color = p.ink)
        if (d.str("mode") == "rev") {
            Spacer(Modifier.height(S.m))
            Text(d.str("text"), style = Type.body, color = p.ink2)
            Spacer(Modifier.height(S.xl))
            Ghost(d.str("button")) { act("unreverse", JSONObject().put("id", d.str("back"))) }
            return@Column
        }
        if (d.str("extra").isNotEmpty()) Text(d.str("extra"), style = Type.small, color = p.ink3)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(d.str("source"), style = Type.small, color = p.ink3)
            if (d.str("gmail").isNotEmpty()) LinkButton("Open it in Gmail") { openUrl(d.str("gmail")) }
        }
        var what by rememberSaveable(id) { mutableStateOf(d.str("what")) }
        var famAll by rememberSaveable(id) { mutableStateOf(d.optBoolean("famAll")) }
        var card by rememberSaveable(id) { mutableStateOf(d.str("card")) }
        var cat by rememberSaveable(id) { mutableStateOf(d.str("cat")) }
        var fold by rememberSaveable(id) { mutableStateOf(d.optBoolean("folded")) }
        var always by rememberSaveable(id) { mutableStateOf(d.optBoolean("always")) }
        var other by rememberSaveable(id) { mutableStateOf(d.optBoolean("forOther")) }
        var back by rememberSaveable(id) { mutableStateOf(d.optBoolean("paidBack")) }
        var backFor by rememberSaveable(id) { mutableStateOf(d.str("backFor")) }
        var note by rememberSaveable(id) { mutableStateOf(d.str("note")) }

        // every change saves on its own, a moment after the last tap (a note once you stop typing), and anything not
        // saved yet goes when the sheet closes, however it's closed: nothing you change is lost
        var rev by remember(id) { mutableIntStateOf(0) }
        var slow by remember(id) { mutableStateOf(false) }
        var pending by remember(id) { mutableStateOf(false) }
        var state by remember(id) { mutableStateOf("") }
        fun push() {
            pending = false
            if (what == "card" && card.isEmpty()) return            // a card bill: saved once you pick the card
            state = "saving"
            keep("txSave", JSONObject().put("id", id).put("what", what).put("famAll", famAll).put("card", card).put("cat", cat).put("always", always)
                .put("forOther", other).put("paidBack", back).put("backFor", backFor).put("note", note)) { r -> err = r.error; state = if (r.error == null) "saved" else "" }
        }
        fun changed(typing: Boolean = false) { err = null; pending = true; slow = typing; state = ""; rev++ }
        LaunchedEffect(rev) { if (rev > 0) { delay(if (slow) 1200 else 350); if (pending) push() } }
        DisposableEffect(id) { onDispose { if (pending) push() } }

        val inn = d.optBoolean("inn")
        if (d.optBoolean("bankOut")) {
            SubHead("What was it?")
            Chips(d.opts("whats"), what) { what = it; changed() }
        }
        when {
            what == "family" -> Panel(null, Modifier.padding(top = S.m)) {
                ToggleRow("user", d.str("famAllTitle"), d.str("famAllDetail"), on = famAll, label = d.str("famAllTitle")) { famAll = it; changed() }
            }
            what == "card" || (d.optBoolean("isPay") && !d.optBoolean("bankOut")) -> {
                SubHead("Which card did this pay?")
                Chips(d.opts("cards"), card) { card = it; changed() }
                if (d.optBoolean("payConfirmed")) Note("A confirmation email already says which card; pick only if it's wrong.")
            }
            else -> {
                SubHead("Category")
                Chips(d.opts("cats").map { Opt(it.key, it.label, it.key) }, cat) { cat = it; changed() }
                if (!inn) {
                    Spacer(Modifier.height(S.s))
                    Chip(if (fold) "Not spending ▴" else "Not spending ▾", false, small = true) { fold = !fold }
                    if (fold) { Spacer(Modifier.height(S.s)); Chips(d.opts("notSpend").map { Opt(it.key, it.label, it.key) }, cat) { cat = it; changed() } }
                }
                if (d.optBoolean("canRule")) Panel(null, Modifier.padding(top = S.m)) {
                    ToggleRow("rule", d.str("alwaysTitle"), "saves a payee rule, for past and future payments", on = always, label = d.str("alwaysTitle")) { always = it; changed() }
                }
            }
        }
        val notesOk = d.optBoolean("notesOk")
        val canBack = d.optBoolean("canPaidBack")
        if ((notesOk && !inn && what == "spend") || canBack) Panel(null, Modifier.padding(top = S.m)) {
            if (notesOk && !inn && what == "spend") ToggleRow("user", "Spent for someone else", "not your spending, and on a card bill it's left out of what you have to pay",
                on = other, label = "Spent for someone else") { other = it; changed() }
            if (notesOk && !inn && what == "spend" && canBack) Divider()
            if (canBack) ToggleRow("undo", "A friend paying me back", "comes off your spending, like a refund", on = back, label = "A friend paying me back") { back = it; changed() }
        }
        // which spending it was for: a card's bill (it's then kept for that bill), or anything else (it's yours)
        val backCards = d.opts("backCards")
        if (backCards.size > 1 && (if (canBack) back else d.optBoolean("canDelete") && cat == "Paid back")) {
            SubHead("What was it for?")
            Chips(backCards, backFor) { backFor = it; changed() }
            Note(if (backFor.isEmpty()) "It's yours to spend. Pick a card only if it was for something on its bill." else "Kept for that card's bill, so it isn't counted as yours to spend.")
        }
        if (notesOk) NoteField("Note", note, "Anything to remember about it") { note = it; changed(typing = true) }
        if (d.optBoolean("notesNeedUpdate")) Note("Notes and \"spent for someone else\" need one database update first (see Settings).")
        d.optJSONObject("rev")?.let { r -> Reverse(r, id, act) }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        // where the saving is: a tick once it's in
        Row(Modifier.fillMaxWidth().padding(bottom = S.s), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
            when (state) {
                "saving" -> Text("Saving…", style = Type.small, color = p.ink3)
                "saved" -> { Icon("tick", size = 16.dp, color = p.accent, stroke = 2.2f); Spacer(Modifier.width(S.xs)); Text("Saved", style = Type.small, color = p.accent) }
                else -> Text(if (pending) "Saving…" else "Changes save as you make them", style = Type.small, color = p.ink3)
            }
        }
        Primary("Done") { if (pending) push(); close() }
        if (d.optBoolean("canDelete")) {
            var sure by remember { mutableStateOf(false) }
            Ghost(if (sure) "Tap again to delete" else "Delete") { if (sure) act("delTx", JSONObject().put("id", id)) else sure = true }
        }
    }
}

/** Reversed or refunded: mark a card payment (or undo the mark). */
@Composable
private fun Reverse(r: JSONObject, id: String, act: (String, JSONObject) -> Unit) {
    val p = P
    if (r.optBoolean("on")) {
        Column(Modifier.padding(top = S.l).fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(p.fill).padding(S.l)) {
            Text(r.str("title"), style = Type.bodyStrong, color = p.ink)
            Text(r.str("text"), style = Type.small, color = p.ink2)
            Spacer(Modifier.height(S.s))
            Chip("Undo: not refunded", false, small = true) { act("unreverse", JSONObject().put("id", id)) }
        }
        return
    }
    SubHead("Reversed or refunded?")
    r.strOrNull("matched")?.let { Note(it) }
    Panel(null) {
        ListRow("This payment was reversed or refunded", r.str("detail"), lead = { ToneIcon("undo", "alert") }, chevron = true) {
            act("reverse", JSONObject().put("id", id))
        }
    }
}

/* ---------------- cards ---------------- */

/** Add a card: its bank and which card it is, a name, the last 4 digits, the network, the bill day, the limit. */
@Composable
fun AddCardSheet(f: JSONObject, save: Save) {
    var bank by rememberSaveable { mutableStateOf("Axis") }
    var other by rememberSaveable { mutableStateOf("") }
    var catalog by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    var last4 by rememberSaveable { mutableStateOf("") }
    var net by rememberSaveable { mutableStateOf("Visa") }
    var stmt by rememberSaveable { mutableStateOf("") }
    var due by rememberSaveable { mutableStateOf("20") }
    var lim by rememberSaveable { mutableStateOf("") }
    var isNew by rememberSaveable { mutableStateOf(true) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val known = f.optJSONObject("known")?.optJSONArray(bank)?.objList().orEmpty().map { Opt(it.str("value"), it.str("label")) }
    SheetBody("Add a card") {
        Note("Your other cards stay as they are. Payments already in Money with these last 4 digits move onto it.")
        Label("Bank", top = S.l)
        Chips(f.opts("banks"), bank) { bank = it; catalog = ""; err = null }
        if (bank == "Other") InputField("Bank's name", other) { other = it }
        if (known.isNotEmpty()) {
            Label("Which card is it?", top = S.l)
            Chips(known + Opt("", "Another card"), catalog) { v -> known.firstOrNull { it.key == v }?.let { name = it.label }; catalog = v }
        }
        InputField("Name in Money", name, "Axis Horizon") { name = it; err = null }
        Pair2({ m -> Box(m) { InputField("Last 4 digits", last4, "1234", numeric = true) { last4 = it.filter(Char::isDigit).take(4); err = null } } },
            { m -> Box(m) { InputField("Credit limit (₹)", lim, "optional", numeric = true) { lim = it } } })
        Label("Network", top = S.l)
        Chips(f.opts("nets"), net) { net = it }
        Pair2({ m -> Box(m) { InputField("Statement day", stmt, "1 to 31", numeric = true) { stmt = it.filter(Char::isDigit).take(2); err = null } } },
            { m -> Box(m) { InputField("Bill due, days later", due, numeric = true) { due = it.filter(Char::isDigit).take(2) } } })
        Note("Both are in your bank's app or on the card's welcome letter: the day each bill is made, and how many days after it the bill is due.")
        Panel(null, Modifier.padding(top = S.m)) {
            ToggleRow("card", "It's a new card", "no bill yet: the first one comes on the next statement day", on = isNew, label = "It's a new card") { isNew = it }
        }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        Primary("Add card", busy) {
            busy = true
            save("addCard", JSONObject().put("bank", bank).put("other", other).put("catalog", catalog).put("name", name).put("last4", last4).put("net", net)
                .put("stmt", stmt).put("due", due).put("limit", lim).put("isNew", isNew)) { busy = false; err = it.error }
        }
    }
}

/** Change a card: name, bank, which card it is, bill day and days to pay, limit, network, numbers, first bill, closed. */
@Composable
fun EditCardSheet(d: JSONObject, save: Save, nextBill: suspend (String, String) -> JSONObject?) {
    val g = d.str("g")
    var name by rememberSaveable(g) { mutableStateOf(d.str("name")) }
    var issuer by rememberSaveable(g) { mutableStateOf(d.str("issuer")) }
    var catalog by rememberSaveable(g) { mutableStateOf(d.str("catalog")) }
    var stmt by rememberSaveable(g) { mutableStateOf(d.str("stmt")) }
    var due by rememberSaveable(g) { mutableStateOf(d.str("due")) }
    var lim by rememberSaveable(g) { mutableStateOf(d.str("limit")) }
    var net by rememberSaveable(g) { mutableStateOf(d.str("net")) }
    var nums by remember(g) { mutableStateOf(d.strs("numbers")) }
    var more by rememberSaveable(g) { mutableStateOf("") }
    var first by rememberSaveable(g) { mutableStateOf(d.str("first")) }
    var firstAuto by rememberSaveable(g) { mutableStateOf(d.optBoolean("firstAuto")) }
    var closed by rememberSaveable(g) { mutableStateOf(d.str("closed")) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var preview by remember { mutableStateOf("") }
    LaunchedEffect(stmt, due) {
        val r = nextBill(stmt, due) ?: return@LaunchedEffect
        preview = r.str("text")
        if (firstAuto && r.str("first").isNotEmpty()) first = r.str("first")
    }
    SheetBody("Edit card") {
        InputField("Name in Money", name) { name = it; err = null }
        InputField("Bank", issuer) { issuer = it; err = null }
        val cats = d.opts("catalogs")
        if (cats.isNotEmpty()) {
            Label("Which card is it?", top = S.l)
            Chips(cats, catalog) { catalog = it }
            Note("Rewards and points follow this card's rules.")
        }
        Pair2({ m -> Box(m) { InputField("Bill day", stmt, "1 to 31", numeric = true) { stmt = it.filter(Char::isDigit).take(2); err = null } } },
            { m -> Box(m) { InputField("Due, days after the bill", due, numeric = true) { due = it.filter(Char::isDigit).take(2); err = null } } })
        if (preview.isNotEmpty()) Note(preview)
        InputField("Credit limit (₹)", lim, "not set", numeric = true) { lim = it; err = null }
        Label("Network", top = S.l)
        Chips(d.opts("nets"), net) { net = it }
        Label("Card numbers on this account", top = S.l)
        Panel(null) {
            nums.forEachIndexed { i, n ->
                if (i > 0) Divider()
                Row(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
                    Text("•••• $n", style = Type.body, color = P.ink, modifier = Modifier.weight(1f))
                    if (nums.size > 1) Box(Modifier.size(44.dp).pressable { nums = nums - n; err = null }.semantics { contentDescription = "Take off $n" },
                        contentAlignment = Alignment.Center) { Icon("close", size = 16.dp, color = P.ink3) }
                }
            }
        }
        InputField("Add another card number (last 4 digits)", more, "an add-on, or the RuPay twin", numeric = true) { more = it.filter(Char::isDigit).take(4); err = null }
        if (d.optBoolean("hadFirst")) {
            DateField("First bill", first) { first = it; firstAuto = false; err = null }
            Note("Until then it's a new card with no bill. Clear it once the first bill is out.")
            if (first.isNotEmpty()) LinkButton("Clear the first bill") { first = ""; firstAuto = false }
        }
        Panel(null, Modifier.padding(top = S.m)) {
            ToggleRow("lock", "Closed", if (closed.isEmpty()) "turn on if you've closed this card" else "closed on ${niceDay(closed)}",
                on = closed.isNotEmpty(), label = "Closed") { closed = if (it) d.str("today") else "" }
        }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        Primary("Save", busy) {
            busy = true
            save("editCard", JSONObject().put("g", g).put("name", name).put("issuer", issuer).put("catalog", catalog).put("stmt", stmt).put("due", due)
                .put("limit", lim).put("net", net).put("numbers", JSONArray(nums)).put("more", more).put("first", first).put("closed", closed)) { busy = false; err = it.error }
        }
    }
}

/* ---------------- salary & fixed payments ---------------- */

/** Salary & fixed payments: your pay, the payslip, your split, fixed payments. Each figure saves when you leave it. */
@Composable
fun SalarySheet(d: JSONObject, set: (String, String) -> Unit, act: (String, JSONObject) -> Unit, open: (String) -> Unit) {
    val v = d.optJSONObject("values") ?: JSONObject()
    @Composable fun num(label: String, k: String, m: Modifier = Modifier, hint: String = "") =
        CommitField(label, if (k in listOf("inc", "buffer")) d.str(k) else v.str(k), hint, m) { set(k, it) }
    @Composable fun date(label: String, k: String) = DateField(label, if (k == "joined") d.str(k) else v.str(k), "Not set") { set(k, it) }
    SheetBody("Salary & fixed payments") {
        SubHead("Your pay")
        num("Take-home a month (₹)", "inc")
        Label("Payday", top = S.l)
        ChipLine(d.opts("days"), d.str("payDay"), Modifier.padding(horizontal = 0.dp)) { set("payDay", it) }
        date("Joined on", "joined")
        num("Buffer to keep (₹)", "buffer")

        SubHead("Payslip, per month")
        Pair2({ m -> num("Gross (₹)", "offer.gross", m) }, { m -> num("Basic (₹)", "offer.basic", m) })
        Pair2({ m -> num("PF (% of basic)", "offer.pf", m) }, { m -> num("Professional tax (₹)", "offer.pt", m) })
        Pair2({ m -> num("Professional tax in Feb (₹)", "offer.ptFeb", m) }, { m -> num("Allowance (₹)", "offer.allow", m) })
        Pair2({ m -> num("PF later (₹; 0 = opted out)", "offer.pfCap", m) }, { m -> num("Stipend before (₹)", "offer.stipend", m) })
        date("PF later, from the salary on", "offer.pfCapFrom")
        date("First salary", "offer.firstPayday")
        OutLine(d.str("take"))
        if (d.optBoolean("useTake")) LinkButton("Use it as your take-home") { act("useTakeHome", JSONObject()) }

        SubHead("Your split of each salary")
        date("Starts with the salary on", "rule.from")
        Pair2({ m -> num("SIP (%)", "rule.savings", m) }, { m -> num("Emergency (%)", "rule.ef", m) })
        Pair2({ m -> num(d.str("familyLabel"), "rule.family", m) }, { m -> num("Emergency stops at (× pay)", "rule.efCapX", m) })
        Label(d.str("familyOnLabel"), top = S.l)
        Seg(listOf(Opt("first", "The 1st of the month"), Opt("payday", "Payday")), d.str("familyOn")) { set("rule.familyOn", it) }
        date("Card bills come out of the salary from", "rule.billsFrom")
        OutLine(d.str("yours"), d.str("yoursTone"))

        SubHead("Fixed payments")
        Note("Set aside from the salary of their month.")
        val fixed = d.objs("fixed")
        if (fixed.isEmpty()) Note("None.") else Panel(null) {
            fixed.forEachIndexed { i, x ->
                if (i > 0) Divider()
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { ListRow(x.str("name"), x.str("detail"), x.str("text")) }
                    Box(Modifier.size(44.dp).pressable { act("delFixed", JSONObject().put("i", x.optInt("i"))) }.semantics { contentDescription = "Remove ${x.str("name")}" },
                        contentAlignment = Alignment.Center) { Icon("close", size = 16.dp, color = P.ink3) }
                }
            }
        }
        Spacer(Modifier.height(S.m))
        AddRow("Add a fixed payment") { open("fixed") }
        Spacer(Modifier.height(S.l))
        var sure by remember { mutableStateOf(false) }
        Ghost(if (sure) "Tap again to clear all of these" else "Clear all of these") { if (sure) act("clearSalary", JSONObject()) else sure = true }
    }
}

/** Add a fixed payment (n months from the first date). */
@Composable
fun FixedSheet(save: Save) {
    var name by rememberSaveable { mutableStateOf("") }
    var amount by rememberSaveable { mutableStateOf("") }
    var n by rememberSaveable { mutableStateOf("1") }
    var due by rememberSaveable { mutableStateOf("") }
    var from by rememberSaveable { mutableStateOf("pay") }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    SheetBody("Add a fixed payment") {
        InputField("What for", name, "Phone EMI") { name = it; err = null }
        Pair2({ m -> Box(m) { InputField("Amount (₹)", amount, numeric = true) { amount = it; err = null } } },
            { m -> Box(m) { InputField("For how many months", n, numeric = true) { n = it.filter(Char::isDigit).take(2) } } })
        DateField("First date", due) { due = it; err = null }
        Label("Paid from", top = S.l)
        Seg(listOf(Opt("pay", "Salary, off the top"), Opt("savings", "Savings share first")), from) { from = it }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        Primary("Add", busy) {
            busy = true
            save("addFixed", JSONObject().put("name", name).put("amount", amount).put("n", n).put("due", due).put("from", from)) { busy = false; err = it.error }
        }
    }
}

/* ---------------- your banks and cards ---------------- */

/** Your banks and cards (tap a card to change it), adding a card, and bringing in a setup (pasted, or a link's). */
@Composable
fun SetupSheet(d: JSONObject, open: (String) -> Unit, query: suspend (String) -> JSONObject?, save: Save) {
    var text by rememberSaveable { mutableStateOf("") }
    var pasted by remember { mutableStateOf<JSONObject?>(null) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(text) { pasted = if (text.isBlank()) null else query(text) }
    // a setup from a link comes in already read (d.incoming); a pasted one is read as you paste
    val x = if (d.optBoolean("incoming")) d else pasted
    val linkText = d.str("text")
    SheetBody("Your banks and cards") {
        if (x != null && x.optBoolean("incoming")) {
            if (x.str("bad").isNotEmpty()) Note(x.str("bad"), "warn")
            else {
                Note(x.str("note"))
                Spacer(Modifier.height(S.s))
                SetupList(x.objs("list"), null)
                if (x.str("family").isNotEmpty()) Note(x.str("family"))
                err?.let { FieldError(it) }
                Spacer(Modifier.height(S.xl))
                Primary("Save to my account", busy) {
                    busy = true
                    save("importSetup", JSONObject().put("text", linkText.ifEmpty { text })) { busy = false; err = it.error }
                }
                if (!d.optBoolean("incoming")) Ghost("Not this one") { text = "" }
                return@SheetBody
            }
        }
        if (!d.optBoolean("incoming")) {
            if (d.optBoolean("has")) SetupList(d.objs("list")) { open("editcard:$it") }
            else Note("None yet. Add a card below, or bring in a setup: paste one, or open the setup link you were sent.")
            Spacer(Modifier.height(S.m))
            AddRow("Add a card") { open("addcard") }
            SubHead("Bring in a setup")
            NoteField("Paste the setup text", text, "{\"profile\": …}") { text = it; err = null }
        }
    }
}
@Composable
private fun SetupList(list: List<JSONObject>, edit: ((String) -> Unit)?) {
    if (list.isEmpty()) return
    Panel(null) {
        list.forEachIndexed { i, r ->
            if (i > 0) Divider()
            val isCard = r.str("kind") == "card"
            ListRow(r.str("title"), r.str("detail"), lead = { ToneIcon(if (isCard) "card" else "bank", "") }, chevron = isCard && edit != null,
                onClick = if (isCard && edit != null) ({ edit(r.str("key")) }) else null)
        }
    }
}

/* ---------------- where you stand ---------------- */

/** "Where you stand": the bank balance less every card and what this month's salary still has to send. */
@Composable
fun NetSheet(d: JSONObject, open: (String) -> Unit) {
    val p = P
    SheetBody("Where you stand") {
        if (d.str("none").isNotEmpty()) { Note(d.str("none")); Spacer(Modifier.height(S.m)); Primary("Set your bank balance") { open("balances") }; return@SheetBody }
        Text(d.str("lead"), style = Type.body, color = p.ink2)
        Spacer(Modifier.height(S.l))
        Panel(null) {
            d.objs("rows").forEachIndexed { i, r -> if (i > 0) Divider(); ListRow(r.str("title"), r.str("detail"), r.str("text"), r.str("tone")) }
            HorizontalLine()
            Row(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = S.l), verticalAlignment = Alignment.CenterVertically) {
                Text("Where you stand", style = Type.bodyStrong, color = p.ink, modifier = Modifier.weight(1f))
                SerifAmount(d.str("total"), Type.figure, color = if (d.str("totalTone").isEmpty()) p.ink else toneColor(p, d.str("totalTone")))
            }
        }
        d.optJSONArray("next")?.objList()?.takeIf { it.isNotEmpty() }?.let { SubHead("After the next salary"); Rows(it) }
        Spacer(Modifier.height(S.m))
        LinkButton("Bank balance, day by day") { open("bank") }
    }
}
@Composable
private fun HorizontalLine() = androidx.compose.material3.HorizontalDivider(thickness = 1.dp, color = P.line2)

/** The bank balance at the end of each day (the last 120), and the salaries, bills and balances you set. */
@Composable
fun BankSheet(d: JSONObject) {
    val p = P
    SheetBody("Bank balance") {
        if (d.str("none").isNotEmpty()) { Note(d.str("none")); return@SheetBody }
        SerifAmount(d.str("now"), Type.figure)
        Spacer(Modifier.height(S.l))
        val pts = d.optJSONArray("pts")?.let { a -> (0 until a.length()).mapNotNull { a.optJSONArray(it) }.map { it.optDouble(1) } }.orEmpty()
        if (pts.size > 1) {
            val line = p.accent
            Canvas(Modifier.fillMaxWidth().height(160.dp).clip(RoundedCornerShape(14.dp)).background(p.sheet).padding(S.m).semantics { contentDescription = "The bank balance over the last ${pts.size} days" }) {
                val lo = pts.min(); val hi = pts.max(); val span = (hi - lo).takeIf { it > 0 } ?: 1.0
                val x = { i: Int -> size.width * i / (pts.size - 1) }
                val y = { v: Double -> (size.height * (1 - (v - lo) / span)).toFloat() }
                val path = Path().apply { pts.forEachIndexed { i, v -> if (i == 0) moveTo(x(i), y(v)) else lineTo(x(i), y(v)) } }
                val fill = Path().apply { addPath(path); lineTo(size.width, size.height); lineTo(0f, size.height); close() }
                drawPath(fill, Brush.verticalGradient(listOf(line.copy(alpha = 0.18f), line.copy(alpha = 0f))))
                drawPath(path, line, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
                drawCircle(line, 4.dp.toPx(), Offset(x(pts.size - 1), y(pts.last())))
            }
        }
        SubHead("Salaries, bills and the balances you set")
        Rows(d.objs("marks"))
    }
}
