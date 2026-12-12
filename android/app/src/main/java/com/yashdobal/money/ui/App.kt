package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.yashdobal.money.R
import kotlinx.coroutines.launch
import org.json.JSONObject

/** A place in the app: native screens are drawn here; the rest open as the web pages until they're rebuilt. */
enum class Place(val label: String, val icon: String, val route: String, val native: Boolean) {
    Today("Today", "today", "today", true),
    Spend("Spending", "spend", "spend", true),
    Add("Add", "plus", "today?sheet=add", true),
    Cards("Cards", "cards", "cards", true),
    Plan("Plan", "plan", "plan", true),
    Activity("Activity", "activity", "activity", true),
    Rewards("Rewards", "rewards", "rewards", true),
    Trips("Trips", "trips", "trips", true),
    Settings("Settings", "settings", "settings", true),
}
private val BAR = listOf(Place.Today, Place.Spend, Place.Add, Place.Cards, Place.Plan)
private val MORE = listOf(Place.Activity, Place.Rewards, Place.Trips, Place.Settings)
/** The sheets drawn natively; any other opens as the web page. */
private val NATIVE_SHEETS = setOf("add", "explain", "card", "payments", "pay", "limit", "stmt", "goal", "move", "sub", "subform", "rewcard", "pts",
    "tripcard", "tripincome", "tripspend", "rules", "balances", "tx", "addcard", "editcard", "salary", "fixed", "setup", "net", "bank")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun App(m: MoneyModel, locked: Boolean, lockText: CharSequence, unlock: () -> Unit, host: HomeActivity) {
    val p = P
    var place by rememberSaveable { mutableStateOf(Place.Today) }
    var sheet by rememberSaveable { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    /** A sheet by its website name ("salary", "tx:123", "editcard:miles", …): native, or the web page if it isn't. */
    fun openSheet(name: String, from: String = "today") {
        val n = if (name == "balance") "balances" else name
        val kind = n.substringBefore(':')
        if (kind in NATIVE_SHEETS) sheet = n else host.openWeb("$from?sheet=$name")
    }
    /** A web route ("plan?sheet=salary"): its sheet natively when there's one. */
    fun web(r: String) {
        if (r.contains("?sheet=")) openSheet(r.substringAfter("?sheet="), r.substringBefore('?')) else host.openWeb(r)
    }

    /** Where a link inside a screen goes: "cards:miles", "sheet:net", "activity", "activity?q=netflix", … */
    fun go(to: String) {
        val head = to.substringBefore(':').substringBefore('?')
        when {
            head == "activity" && to.contains('?') -> {
                // filters from elsewhere: "activity?q=netflix&card=hdfc"
                val a = JSONObject()
                to.substringAfter('?').split('&').filter { it.contains('=') }.forEach {
                    a.put(it.substringBefore('='), java.net.URLDecoder.decode(it.substringAfter('='), "UTF-8"))
                }
                m.activity(a, fromElsewhere = true); sheet = null; place = Place.Activity
            }
            head == "activity" -> { m.activity(JSONObject(), fromElsewhere = true); place = Place.Activity }
            to == "sheet:add" -> sheet = "add"
            head == "sheet" -> openSheet(to.substringAfter(':'))
            head == "today" || to.isEmpty() -> place = Place.Today
            head == "cards" && to.contains(':') -> { place = Place.Cards; sheet = "card:" + to.substringAfter(':') }
            else -> {
                val pl = Place.entries.firstOrNull { it.route == head }
                when {
                    pl == null -> host.openWeb(head)
                    pl.native -> place = pl
                    else -> host.openWeb(pl.route)
                }
            }
        }
    }
    // a route from the widget, a notification or a shortcut
    LaunchedEffect(host.pending, m.phase) {
        val r = host.pending ?: return@LaunchedEffect
        if (m.phase != Phase.Ready) return@LaunchedEffect
        host.pending = null
        when {
            r == "today" -> {}
            r == "today?sheet=add" -> sheet = "add"
            r.startsWith("activity?") -> go(r)
            r.contains("?sheet=") -> { r.substringBefore('?').let { pl -> Place.entries.firstOrNull { it.route == pl && it.native }?.let { place = it } }; web(r) }
            else -> go(r.substringBefore('?'))
        }
    }
    // a page is worked out when it's first opened (and kept up to date after that)
    LaunchedEffect(place, m.phase) { if (m.phase == Phase.Ready && place in MORE + Place.Plan) m.open(place.route) }
    SideEffect {
        host.backInApp = {
            when {
                sheet != null -> { sheet = null; true }
                place != Place.Today -> { place = Place.Today; true }
                else -> false
            }
        }
    }

    Box(Modifier.fillMaxSize().background(p.page)) {
        when (m.phase) {
            Phase.Starting -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = p.accent, strokeWidth = 2.dp) }
            Phase.SignedOut -> SignInScreen(m)
            Phase.Ready -> Column(Modifier.fillMaxSize()) {
                // below the status bar, so scrolled content never slides under the clock
                // each place opens at its top (not where the last one was scrolled to)
                val scroll = rememberScrollState()
                LaunchedEffect(place) { scroll.scrollTo(0) }
                PullToRefreshBox(isRefreshing = m.refreshing, onRefresh = { m.refresh() }, modifier = Modifier.weight(1f).windowInsetsPadding(WindowInsets.statusBars)) {
                    Column(Modifier.fillMaxSize().verticalScroll(scroll)) {
                        Header(m, place) { sheet = "more" }
                        AnimatedContent(place, transitionSpec = { fadeIn(Springs.move()) togetherWith fadeOut(Springs.move()) }, label = "place") { pl ->
                            when (pl) {
                                Place.Today -> {
                                    val t = m.today
                                    if (t != null) TodayScreen(t, ::go) { sheet = "explain" }
                                    else Problem(m.problem ?: "Loading your figures…")
                                }
                                Place.Spend -> {
                                    val sp = m.spend
                                    if (sp != null) SpendScreen(sp, { ym -> m.pickMonth(ym) }) { id -> sheet = "tx:$id" }
                                    else Problem(m.problem ?: "Loading your figures…")
                                }
                                Place.Cards -> {
                                    val cv = m.cards
                                    if (cv != null) CardsScreen(cv, open = { sheet = it }, addCard = { sheet = "addcard" }) { n, a -> m.change(n, a) }
                                    else Problem(m.problem ?: "Loading your figures…")
                                }
                                Place.Plan -> Page(m, "plan") { d ->
                                    PlanScreen(d, PlanActions(drag = m::planDrag, set = m::planSet, view = m::setPlanView,
                                        change = { n, a -> m.change(n, a.put("view", m.planView)) }, open = { sheet = it }, web = ::web))
                                }
                                Place.Activity -> Page(m, "activity") { d ->
                                    ActivityScreen(d, m.actArgs, { a -> m.activity(a) }) { id, sms -> if (sms) host.openWeb("today?sheet=sms:$id") else sheet = "tx:$id" }
                                }
                                Place.Rewards -> Page(m, "rewards") { d ->
                                    RewardsScreen(d, m.rewSearch, { a -> m.rewAsk(a) }, open = { sheet = it }) { n, a -> m.change(n, a) }
                                }
                                Place.Trips -> Page(m, "trips") { d ->
                                    TripsScreen(d, { k, v -> m.change("setTrip", JSONObject().put("k", k).put("v", v ?: JSONObject.NULL)) }, open = { sheet = it }) { n, a -> m.change(n, a) }
                                }
                                Place.Settings -> Page(m, "settings") { d ->
                                    SettingsScreen(d, host, m.email, com.yashdobal.money.core.Store.isDemo, open = { sheet = it }, web = ::web,
                                        csv = { scope.launch { m.csv()?.let { (n, t) -> host.share(n, t) } ?: m.say("Couldn't make the file", "alert") } },
                                        readEmails = { m.readEmails() }, signOut = { m.signOut() }, say = { t, tone -> m.say(t, tone) })
                                }
                                Place.Add -> {}
                            }
                        }
                    }
                }
                BottomBar(place) { pl -> if (pl == Place.Add) sheet = "add" else if (pl == Place.Activity) go("activity") else if (pl.native) place = pl else host.openWeb(pl.route) }
            }
        }

        if (sheet != null) {
            ModalBottomSheet(onDismissRequest = { sheet = null }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = sheet != "explain"),
                containerColor = p.sheet, scrimColor = p.ink.copy(alpha = 0.32f)) {
                when (sheet) {
                    "more" -> MoreSheet { pl -> sheet = null; go(pl.route) }
                    "explain" -> m.today?.let { ExplainSheet(it.hero) }
                    "add" -> {
                        var form by remember { mutableStateOf<AddForm?>(null) }
                        LaunchedEffect(Unit) { form = m.addForm() }
                        form?.let { f -> AddSheet(f) { a, done -> m.add(a) { r -> if (r.error == null) sheet = null; done(r) } } }
                            ?: Box(Modifier.fillMaxWidth().height(320.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = p.accent, strokeWidth = 2.dp) }
                    }
                    else -> {
                        val sh = sheet!!
                        val kind = sh.substringBefore(':'); val key = sh.substringAfter(':', "")
                        // a form that worked closes its sheet (or goes back to the card)
                        val save: Save = { n, a, done -> m.change(n, a) { r ->
                            if (r.error == null) sheet = when (kind) { "pay", "limit", "stmt" -> "card:$key"; "fixed" -> "salary"; else -> null }
                            done(r)
                        } }
                        val act: (String, JSONObject) -> Unit = { n, a -> m.change(n, a) { r -> r.error?.let { m.say(it, "alert") } } }
                        // a change that's the sheet's last word (deleting, marking reversed) closes it
                        val actClose: (String, JSONObject) -> Unit = { n, a -> m.change(n, a) { r -> if (r.error == null) sheet = null else m.say(r.error, "alert") } }
                        val screen = when (kind) {
                            "card" -> "card"; "payments" -> "payments"; "pay", "limit", "stmt" -> "cardForms"
                            "move" -> "goalMove"; "sub" -> "sub"; "subform" -> "subForm"; "rewcard" -> "rewCard"; "pts" -> "pts"
                            "tripcard" -> "tripCard"; "tripincome", "tripspend" -> "tripForms"; "rules" -> "rules"; "balances" -> "balances"
                            "tx" -> "tx"; "addcard" -> "addCardForm"; "editcard" -> "editCard"; "salary" -> "salary"; "setup" -> "setup"; "net" -> "net"; "bank" -> "bank"
                            else -> null
                        }
                        // the sheets read their figures again after each change (m.version)
                        var d by remember(sh) { mutableStateOf<JSONObject?>(null) }
                        LaunchedEffect(sh, m.version) {
                            if (screen == "setup") d = m.screen("setup", JSONObject().put("text", key))?.put("text", key)
                            else if (screen != null) d = m.sheet(screen, key)
                        }
                        val dd = d
                        when {
                            kind == "goal" -> GoalSheet(save)
                            kind == "fixed" -> FixedSheet(save)
                            dd == null -> Loading()
                            dd.optBoolean("gone") -> SheetBody("Not there any more") { Note("This was changed or removed.") }
                            kind == "card" -> CardSheet(dd, open = { sheet = it }) { r -> if (r.startsWith("activity")) go(r) else web(r) }
                            kind == "payments" -> PaymentsSheet(dd) { n, a -> m.change(n, a) }
                            kind in listOf("pay", "limit", "stmt") -> CardForm(kind, key, dd, save)
                            kind == "move" -> MoveSheet(dd, save)
                            kind == "sub" -> SubSheet(dd, open = { r -> if (r.startsWith("activity")) go(r) else sheet = r }, web = { r -> web(r) }, act = act)
                            kind == "subform" -> SubFormSheet(dd, save) { id -> m.change("delSub", JSONObject().put("id", id)) { r -> if (r.error == null) sheet = null } }
                            kind == "rewcard" -> RewCardSheet(dd) { id -> sheet = "tx:$id" }
                            kind == "pts" -> PtsSheet(dd, save)
                            kind == "tripcard" -> TripCardSheet(dd, save)
                            kind == "tripincome" -> TripIncomeSheet(dd, save)
                            kind == "tripspend" -> TripSpendSheet(dd, save)
                            kind == "rules" -> RulesSheet(dd, act)
                            kind == "balances" -> BalancesSheet(dd, save)
                            kind == "tx" -> TxSheet(dd, save, actClose) { url -> host.openUrl(url) }
                            kind == "addcard" -> AddCardSheet(dd, save)
                            kind == "editcard" -> EditCardSheet(dd, save) { st, du -> m.screen("nextBill", JSONObject().put("stmt", st).put("due", du)) }
                            kind == "salary" -> SalarySheet(dd, { k, v -> act("setSalary", JSONObject().put("k", k).put("v", v)) }, act) { sheet = it }
                            kind == "setup" -> SetupSheet(dd, open = { sheet = it }, query = { t -> m.screen("setup", JSONObject().put("text", t)) }, save = save)
                            kind == "net" -> NetSheet(dd) { sheet = it }
                            kind == "bank" -> BankSheet(dd)
                        }
                    }
                }
            }
        }

        // a short note after a change ("Added ₹250"), above the bottom bar
        val note = m.toast
        AnimatedVisibility(note != null, modifier = Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.navigationBars).padding(bottom = 84.dp, start = S.page, end = S.page),
            enter = slideInVertically(Springs.move()) { it } + fadeIn(), exit = slideOutVertically(Springs.move()) { it } + fadeOut()) {
            var last by remember { mutableStateOf(note ?: ("" to "")) }
            if (note != null) last = note
            Row(Modifier.clip(RoundedCornerShape(50)).background(p.ink).padding(horizontal = S.l, vertical = S.m), verticalAlignment = Alignment.CenterVertically) {
                // the note is ink on the page, so its icon takes the other theme's colours to stand out
                val o = if (p.dark) Light else Dark
                val (icon, tint) = when (last.second) { "alert" -> "alert" to o.alert; "warn" -> "info" to o.warn; else -> "tick" to o.accent }
                Icon(icon, size = 18.dp, color = tint)
                Spacer(Modifier.width(S.s))
                Text(last.first, style = Type.small.copy(fontWeight = Type.bodyStrong.fontWeight), color = p.page)
            }
        }

        AnimatedVisibility(locked, enter = fadeIn(), exit = fadeOut()) { LockScreen(lockText, unlock) }
    }
}

@Composable
private fun Header(m: MoneyModel, place: Place, more: () -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth().padding(start = S.page, end = S.s, top = S.l, bottom = S.l),
        verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f)) {
            Text(m.today?.date?.uppercase() ?: "", style = Type.eyebrow, color = p.ink3)
            Text(place.label, style = Type.title, color = p.ink)
            if (m.feed.isNotEmpty()) Text(m.feed, style = Type.small, color = toneColor(p, m.feedTone).let { if (m.feedTone.isEmpty()) p.ink3 else it })
        }
        Box(Modifier.size(48.dp).pressable(onClick = more), contentAlignment = Alignment.Center) { Icon("grid", size = 22.dp, color = p.ink) }
    }
}

/** One of the pages the engine works out when it's opened: a gentle wait until it's there. */
@Composable
private fun Page(m: MoneyModel, name: String, content: @Composable (JSONObject) -> Unit) {
    val d = m.pages[name]
    if (d != null) content(d) else if (m.problem != null) Problem(m.problem!!) else Loading()
}

@Composable
private fun Problem(text: String) {
    Text(text, style = Type.body, color = P.ink2, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(S.xxl))
}

/** The bottom bar: Today, Spending, Add (the round one in the middle), Cards, Plan. In thumb reach. */
@Composable
private fun BottomBar(place: Place, pick: (Place) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth().background(p.page)) {
        HorizontalDivider(thickness = 1.dp, color = p.line)
        Row(Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.navigationBars).height(68.dp).padding(horizontal = S.s),
            verticalAlignment = Alignment.CenterVertically) {
            BAR.forEach { pl ->
                Box(Modifier.weight(1f).fillMaxSize().pressable { pick(pl) }, contentAlignment = Alignment.Center) {
                    if (pl == Place.Add) {
                        Box(Modifier.size(48.dp).clip(CircleShape).background(p.ink), contentAlignment = Alignment.Center) {
                            Icon("plus", size = 22.dp, color = p.page, stroke = 2.2f)
                        }
                    } else {
                        val on = pl == place
                        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Icon(pl.icon, size = 23.dp, color = if (on) p.accent else p.ink2, stroke = if (on) 2f else 1.75f)
                            Text(pl.label, style = Type.small.copy(fontSize = Type.eyebrow.fontSize), color = if (on) p.accent else p.ink3)
                        }
                    }
                }
            }
        }
    }
}

/** More: the other pages. */
@Composable
private fun MoreSheet(pick: (Place) -> Unit) {
    val p = P
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl)) {
        Text("More", style = Type.title, color = p.ink)
        Spacer(Modifier.height(S.l))
        Panel(null) {
            MORE.forEachIndexed { i, pl ->
                if (i > 0) Divider()
                ListRow(pl.label, lead = { ToneIcon(pl.icon, "") }, chevron = true, onClick = { pick(pl) })
            }
        }
    }
}

/** The lock screen over everything (the fingerprint lock, LockGate). */
@Composable
private fun LockScreen(text: CharSequence, unlock: () -> Unit) {
    val p = P
    Column(Modifier.fillMaxSize().background(p.page).clickable(MutableInteractionSource(), null) {}.padding(S.xxl),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        // the badge drawn here (the lock_badge layer-list can't be drawn by Compose)
        Box(Modifier.size(84.dp).clip(CircleShape).background(p.ink), contentAlignment = Alignment.Center) {
            Icon("lock", size = 36.dp, color = p.page, stroke = 2f)
        }
        Spacer(Modifier.height(S.xl))
        Text(stringResource(R.string.lock_title), style = Type.title, color = p.ink, textAlign = TextAlign.Center)
        Spacer(Modifier.height(S.s))
        Text(text.toString(), style = Type.body, color = p.ink2, textAlign = TextAlign.Center)
        Spacer(Modifier.height(S.xl))
        Box(Modifier.width(220.dp)) { Primary(stringResource(R.string.lock_button)) { unlock() } }
    }
}
