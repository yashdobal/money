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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.yashdobal.money.R

/** A place in the app: native screens are drawn here; the rest open as the web pages until they're rebuilt. */
enum class Place(val label: String, val icon: String, val route: String, val native: Boolean) {
    Today("Today", "today", "today", true),
    Spend("Spending", "spend", "spend", true),
    Add("Add", "plus", "today?sheet=add", true),
    Cards("Cards", "cards", "cards", true),
    Plan("Plan", "plan", "plan", false),
    Activity("Activity", "activity", "activity", false),
    Rewards("Rewards", "rewards", "rewards", false),
    Trips("Trips", "trips", "trips", false),
    Settings("Settings", "settings", "settings", false),
}
private val BAR = listOf(Place.Today, Place.Spend, Place.Add, Place.Cards, Place.Plan)
private val MORE = listOf(Place.Activity, Place.Rewards, Place.Trips, Place.Settings)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun App(m: MoneyModel, locked: Boolean, lockText: CharSequence, unlock: () -> Unit, host: HomeActivity) {
    val p = P
    var place by rememberSaveable { mutableStateOf(Place.Today) }
    var sheet by rememberSaveable { mutableStateOf<String?>(null) }

    /** Where a link inside a screen goes: "cards:miles", "sheet:net", "activity", … */
    fun go(to: String) {
        val head = to.substringBefore(':')
        when {
            to == "sheet:add" -> sheet = "add"
            head == "sheet" -> host.openWeb("today?sheet=" + to.substringAfter(':'))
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
            r.startsWith("today?") -> host.openWeb(r)
            else -> go(r.substringBefore('?'))
        }
    }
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
                                    if (sp != null) SpendScreen(sp, { ym -> m.pickMonth(ym) }) { id -> host.openWeb("today?sheet=tx:$id") }
                                    else Problem(m.problem ?: "Loading your figures…")
                                }
                                Place.Cards -> {
                                    val cv = m.cards
                                    if (cv != null) CardsScreen(cv, open = { sheet = it }, addCard = { host.openWeb("cards?sheet=addcard") }) { n, a -> m.change(n, a) }
                                    else Problem(m.problem ?: "Loading your figures…")
                                }
                                else -> Problem("${pl.label} opens as a page.")
                            }
                        }
                    }
                }
                BottomBar(place) { pl -> if (pl == Place.Add) sheet = "add" else if (pl.native) place = pl else host.openWeb(pl.route) }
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
                    else -> if (sheet!!.contains(':')) {
                        val kind = sheet!!.substringBefore(':'); val key = sheet!!.substringAfter(':')
                        // the card's sheets read their figures again after each change (m.version)
                        var d by remember(sheet) { mutableStateOf<org.json.JSONObject?>(null) }
                        LaunchedEffect(sheet, m.version) { d = m.sheet(when (kind) { "card" -> "card"; "payments" -> "payments"; else -> "cardForms" }, key) }
                        val dd = d
                        when {
                            dd == null -> Box(Modifier.fillMaxWidth().height(320.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = p.accent, strokeWidth = 2.dp) }
                            kind == "card" -> CardSheet(dd, open = { sheet = it }) { r -> sheet = null; host.openWeb(r) }
                            kind == "payments" -> PaymentsSheet(dd) { n, a -> m.change(n, a) }
                            kind in listOf("pay", "limit", "stmt") -> CardForm(kind, key, dd) { n, a, done -> m.change(n, a) { r -> if (r.error == null) sheet = "card:$key"; done(r) } }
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
