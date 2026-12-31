package com.yashdobal.money

import android.app.Application
import android.graphics.Bitmap
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.height
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.yashdobal.money.core.Engine
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.yashdobal.money.ui.AddSheet
import com.yashdobal.money.ui.CardForm
import com.yashdobal.money.ui.CardSheet
import com.yashdobal.money.ui.CardsScreen
import com.yashdobal.money.ui.parseCards
import com.yashdobal.money.ui.ActivityScreen
import com.yashdobal.money.ui.AddCardSheet
import com.yashdobal.money.ui.BankSheet
import com.yashdobal.money.ui.EditCardSheet
import com.yashdobal.money.ui.NetSheet
import com.yashdobal.money.ui.SalarySheet
import com.yashdobal.money.ui.SetupSheet
import com.yashdobal.money.ui.BalancesSheet
import com.yashdobal.money.ui.TxSheet
import com.yashdobal.money.ui.GoalMonthSheet
import com.yashdobal.money.ui.MoveSheet
import com.yashdobal.money.ui.PlanActions
import com.yashdobal.money.ui.PlanScreen
import com.yashdobal.money.ui.RewardsScreen
import com.yashdobal.money.ui.SettingsHost
import com.yashdobal.money.ui.SettingsScreen
import com.yashdobal.money.ui.SubSheet
import com.yashdobal.money.ui.PlaceSheet
import com.yashdobal.money.ui.TripWaySheet
import com.yashdobal.money.ui.TripsScreen
import androidx.compose.runtime.Composable
import com.yashdobal.money.ui.MoneyModel
import com.yashdobal.money.ui.SpendScreen
import com.yashdobal.money.ui.parseAddForm
import com.yashdobal.money.ui.parseSpend
import org.json.JSONObject
import com.yashdobal.money.ui.MoneyTheme
import com.yashdobal.money.ui.P
import com.yashdobal.money.ui.SignInScreen
import com.yashdobal.money.ui.TodayScreen
import com.yashdobal.money.ui.parseToday
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileOutputStream

/**
 * The native screens on the build machine: the real engine (built for this computer by buildHostEngine) on the
 * made-up demo data, drawn by Compose. Pictures go to android/app/build/shots (native-*.png).
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], qualifiers = "w411dp-h891dp-xxhdpi", application = Application::class)
class NativeScreensTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()
    private val out = File("build/shots").apply { mkdirs() }
    private val demoAt = com.yashdobal.money.core.Store.DEMO_AT

    private fun demo(): String = File("../../rust/dist/demo.json").takeIf { it.exists() }?.readText()
        ?: File("../../tools/demo/demo-fixture.json").readText()

    /** The screen drawn into a picture by Android's own drawing code (PixelCopy waits forever on the build machine). */
    private fun shot(name: String) {
        val v = rule.activity.window.decorView
        val bmp = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
        v.draw(Canvas(bmp))
        FileOutputStream(File(out, "$name.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun engineGivesTodayOnTheDemo() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val t = parseToday(Engine.get("today"))
        assertTrue(t.hero.ok)
        assertTrue(t.hero.text.startsWith("₹"))
        assertEquals(t.hero.value, Engine.get("widget").getDouble("left"), 0.5)
        assertTrue(t.comingUp.isNotEmpty())
    }

    private fun today(dark: Boolean, name: String) {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val t = parseToday(Engine.get("today"))
        rule.mainClock.autoAdvance = false      // the clock moves only when told: animations settle, then the picture
        rule.setContent {
            MoneyTheme(dark = dark) {
                Box(Modifier.fillMaxSize().background(P.page).padding(top = 16.dp)) { TodayScreen(t, go = {}, explain = {}) }
            }
        }
        rule.mainClock.advanceTimeBy(2_000)
        shot(name)
    }

    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun todayLight() = today(false, "native-today")

    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun todayDark() = today(true, "native-today-dark")

    /** The balance graph: the arrows step through the days money moves, a tap picks a day, and a card's bill opens the card. */
    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun todayGraph() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val t = parseToday(Engine.get("today"))
        val c = t.hero.chart!!
        var went = ""
        rule.mainClock.autoAdvance = false
        rule.setContent { MoneyTheme(dark = false) { Box(Modifier.fillMaxSize().background(P.page).padding(top = 16.dp)) { TodayScreen(t, go = { went = it }, explain = { went = "explain" }) } } }
        rule.mainClock.advanceTimeBy(2_000)
        rule.onNodeWithText("In the bank now").assertExists()
        rule.onAllNodesWithText("How?").assertCountEquals(0)
        rule.onNodeWithText("How it's worked out").performClick(); rule.mainClock.advanceTimeBy(300)
        assertEquals("explain", went)
        val graph = rule.onNodeWithContentDescription("Your bank balance, day by day")
        fun on(what: String, d: com.yashdobal.money.ui.ChartDay) {
            val at = graph.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.StateDescription]
            if (at != "${d.name}, ${d.text}") { println("GRAPH $what: on '$at', not '${d.name}, ${d.text}'"); shot("native-today-wrong") }
            assertEquals(what, "${d.name}, ${d.text}", at)
        }
        val stops = c.days.indices.filter { c.days[it].items.isNotEmpty() }
        val payday = c.paydays.first().first
        repeat(stops.indexOf(payday) + 1) { rule.onNodeWithContentDescription("Next day money moves").performClick(); rule.mainClock.advanceTimeBy(400) }
        on("the arrows to payday", c.days[payday])
        assertTrue(c.days[payday].name.endsWith("payday") && c.days[payday].items.first().into)
        rule.onAllNodesWithText(c.days[payday].items.first().text)[0].assertExists()
        shot("native-today-payday")
        // sliding to the end shows the last day; a tap at the left edge goes back to now
        graph.performTouchInput { down(center); moveTo(androidx.compose.ui.geometry.Offset(width * 0.7f, centerY)); moveTo(androidx.compose.ui.geometry.Offset(width - 1f, centerY)); up() }
        rule.mainClock.advanceTimeBy(1_000)
        on("a slide to the end", c.days.last())
        graph.performTouchInput { click(androidx.compose.ui.geometry.Offset(2f, centerY)) }
        rule.waitForIdle()      // the clock is ours: let the tap reach the screen before moving it on
        rule.mainClock.advanceTimeBy(1_000)
        on("a tap at the left edge", c.now)
        // a card's bill on its day opens the card
        val bill = c.days.first { d -> d.items.any { it.card != null } }
        repeat(stops.indexOf(c.days.indexOf(bill)) + 1) { rule.onNodeWithContentDescription("Next day money moves").performClick(); rule.mainClock.advanceTimeBy(400) }
        val m = bill.items.first { it.card != null }
        rule.onAllNodesWithText(m.title)[0].performClick(); rule.mainClock.advanceTimeBy(300)
        assertEquals("cards:${m.card}", went)
    }

    /** The header: reload asks once, and while emails are being checked it turns and can't be pressed again. */
    @Test fun headerReload() {
        var asked = 0
        var busy by androidx.compose.runtime.mutableStateOf(false)
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = false) {
                androidx.compose.foundation.layout.Column(Modifier.fillMaxSize().background(P.page)) {
                    com.yashdobal.money.ui.HeaderRow("Thu 31 Dec", com.yashdobal.money.ui.Place.Today, if (busy) "Checking your emails…" else "Emails checked 12 min ago", if (busy) "warn" else "", busy, { asked++; busy = true }) {}
                    com.yashdobal.money.ui.HeaderRow("Thu 31 Dec", com.yashdobal.money.ui.Place.Spend, "Couldn't reach your account · trying again", "warn", false, {}) {}
                }
            }
        }
        rule.mainClock.advanceTimeBy(500)
        shot("native-header")
        rule.onAllNodesWithContentDescription("Check emails now")[0].performClick(); rule.mainClock.advanceTimeBy(400)
        assertEquals(1, asked)
        rule.onNodeWithContentDescription("Checking your emails").performClick(); rule.mainClock.advanceTimeBy(300)
        assertEquals("no second ask while one runs", 1, asked)
        shot("native-header-checking")
    }

    @Test fun signIn() {
        val m = MoneyModel(ApplicationProvider.getApplicationContext())
        rule.mainClock.autoAdvance = false      // the blinking cursor never stops, so the clock moves only when told
        rule.setContent { MoneyTheme(dark = false) { SignInScreen(m) } }
        rule.mainClock.advanceTimeBy(1_000)
        shot("native-signin")
    }

    private fun spend(dark: Boolean, name: String, ym: String = "", open: String? = null) {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val sp = parseSpend(Engine.get("spend", JSONObject().put("ym", ym)))
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = dark) {
                Box(Modifier.fillMaxSize().background(P.page).padding(top = 16.dp)) { SpendScreen(sp, pick = {}, openPay = {}) }
            }
        }
        rule.mainClock.advanceTimeBy(2_500)
        if (open != null) { rule.onAllNodesWithText(open).onLast().performClick(); rule.mainClock.advanceTimeBy(1_500) }
        shot(name)
    }

    @Test fun engineGivesSpendingOnTheDemo() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val sp = parseSpend(Engine.get("spend"))
        assertTrue(sp.ring.isNotEmpty())
        assertEquals(1.0, sp.ring.sumOf { it.share }, 1e-6)
        assertEquals(6, sp.bars.size)
        assertTrue(sp.bars.last().cur)
    }

    @Config(qualifiers = "w411dp-h2200dp-xxhdpi")
    @Test fun spendLight() = spend(false, "native-spend")

    @Config(qualifiers = "w411dp-h2200dp-xxhdpi")
    @Test fun spendDark() = spend(true, "native-spend-dark")

    /** An earlier month with a category opened to its payments. */
    @Config(qualifiers = "w411dp-h2600dp-xxhdpi")
    @Test fun spendNovemberOpen() = spend(false, "native-spend-nov", ym = "2026-11", open = "Shopping")

    private fun add(name: String, tap: String? = null) {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val f = parseAddForm(Engine.get("addForm"))
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = false) {
                Box(Modifier.fillMaxSize().background(P.sheet).padding(top = 24.dp)) { AddSheet(f) { _, _ -> } }
            }
        }
        rule.mainClock.advanceTimeBy(1_000)
        if (tap != null) { rule.onNodeWithText(tap).performClick(); rule.mainClock.advanceTimeBy(1_000) }
        shot(name)
    }

    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun addOut() = add("native-add")

    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun addIn() = add("native-add-in", tap = "Money in")

    /** The keyboard waits until you tap a box: nothing is focused when these open. */
    @Test fun addWaitsForATap() { add("native-add-short"); rule.onAllNodes(androidx.compose.ui.test.isFocused()).assertCountEquals(0) }
    @Test fun placesWaitForATap() {
        page("native-trips-places-short", sheet = true, figures = { Engine.get("places", JSONObject().put("q", "")) }) { d -> PlaceSheet("to", { d }) {} }
        rule.onAllNodes(androidx.compose.ui.test.isFocused()).assertCountEquals(0)
    }

    /** Adding through the engine: Spending shows it at once, and the settings to save come back. */
    @Test fun addingAPayment() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val f = parseAddForm(Engine.get("addForm"))
        val before = parseSpend(Engine.get("spend")).total
        val r = Engine.change("add", JSONObject().put("dir", "out").put("amount", "250").put("desc", "Chai").put("cat", "Food & dining")
            .put("acct", f.banks.first().key).put("date", f.today))
        assertEquals("Added ₹250", r.optString("toast"))
        assertTrue(r.getJSONObject("save").getJSONObject("settings").getJSONArray("manual").length() > 0)
        assertEquals(before + 250, parseSpend(Engine.get("spend")).total, 0.5)
        assertTrue(Engine.change("add", JSONObject().put("dir", "out").put("amount", "")).optString("field") == "amount")
    }

    private fun cards(dark: Boolean, name: String) {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val cv = parseCards(Engine.get("cards"))
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = dark) {
                Box(Modifier.fillMaxSize().background(P.page).padding(top = 16.dp)) { CardsScreen(cv, open = {}, addCard = {}) { _, _ -> } }
            }
        }
        rule.mainClock.advanceTimeBy(2_500)
        shot(name)
    }

    @Test fun engineGivesCardsOnTheDemo() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val cv = parseCards(Engine.get("cards"))
        assertTrue(cv.cards.size >= 3)
        cv.cards.forEach { f ->
            val one = Engine.get("card", JSONObject().put("key", f.key))
            assertEquals(4, one.getJSONObject("timeline").getJSONArray("marks").length())
        }
    }

    @Config(qualifiers = "w411dp-h2000dp-xxhdpi")
    @Test fun cardsLight() = cards(false, "native-cards")

    @Config(qualifiers = "w411dp-h2000dp-xxhdpi")
    @Test fun cardsDark() = cards(true, "native-cards-dark")

    /** The pocket of cards: swiping up brings the next one out, a tap opens any card, and past the last one the page scrolls. */
    @Config(qualifiers = "w411dp-h1100dp-xxhdpi")
    @Test fun cardsPocket() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val cv = parseCards(Engine.get("cards"))
        val n = cv.cards.size
        var opened = ""
        val scroll = androidx.compose.foundation.ScrollState(0)
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = false) { Box(Modifier.fillMaxSize().background(P.page).padding(top = 16.dp)) {
                androidx.compose.foundation.layout.Column(Modifier.fillMaxSize().verticalScroll(scroll)) {
                    CardsScreen(cv.copy(unmatched = emptyList(), due = emptyList(), idle = emptyList(), best = null), open = { opened = it }, addCard = {}) { _, _ -> }
                    androidx.compose.foundation.layout.Spacer(Modifier.height(900.dp))
                }
            } }
        }
        fun settle() { rule.waitForIdle(); repeat(20) { rule.mainClock.advanceTimeBy(100); rule.waitForIdle() } }
        fun card(i: Int) = rule.onNodeWithContentDescription("${cv.cards[i].short}, ${cv.cards[i].badge}", substring = true)
        fun drag(dp: Float) = card(0).performTouchInput { val by = dp * density / 10; repeat(10) { moveBy(androidx.compose.ui.geometry.Offset(0f, by)) } }
        settle()
        rule.onNodeWithText("1 of $n").assertExists()
        card(0).performTouchInput { down(center) }; drag(-100f); rule.waitForIdle(); rule.mainClock.advanceTimeBy(100); shot("native-cards-swipe")
        drag(-40f); card(0).performTouchInput { up() }; settle()
        rule.onNodeWithText("2 of $n").assertExists()
        assertEquals("", opened); assertEquals("the page stays put", 0, scroll.value)
        shot("native-cards-second")
        // one still in the pocket: it comes out and opens
        card(2).performTouchInput { click(androidx.compose.ui.geometry.Offset(60f, 40f)) }; settle()
        rule.onNodeWithText("3 of $n").assertExists()
        assertEquals("card:${cv.cards[2].key}", opened)
        // the arrows, and the one in front
        rule.onNodeWithContentDescription("Card before").performClick(); settle()
        rule.onNodeWithText("2 of $n").assertExists()
        opened = ""; card(1).performTouchInput { click(center) }; rule.waitForIdle(); rule.mainClock.advanceTimeBy(120); shot("native-cards-lift"); settle()
        assertEquals("card:${cv.cards[1].key}", opened)
        // past the last card the swipe is the page's
        repeat(n - 2) { rule.onNodeWithContentDescription("Next card").performClick(); settle() }
        rule.onNodeWithText("$n of $n").assertExists()
        card(n - 1).performTouchInput { down(center); repeat(10) { moveBy(androidx.compose.ui.geometry.Offset(0f, -30f)) }; up() }; settle()
        rule.onNodeWithText("$n of $n").assertExists()
        assertTrue("the page scrolls on: ${scroll.value}", scroll.value > 100)
    }

    private fun cardSheet(key: String, name: String, dark: Boolean = false, flip: Boolean = false) {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val d = Engine.get("card", JSONObject().put("key", key))
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = dark) {
                Box(Modifier.fillMaxSize().background(P.sheet).padding(top = 24.dp)) { CardSheet(d, open = {}) {} }
            }
        }
        rule.mainClock.advanceTimeBy(2_000)
        if (flip) { rule.onNodeWithContentDescription("on the card", substring = true).performClick(); rule.mainClock.advanceTimeBy(1_500) }
        shot(name)
    }

    /** The overdue Harbour Miles card: the red line, the late-fee note, the timeline. */
    @Config(qualifiers = "w411dp-h2200dp-xxhdpi")
    @Test fun cardOverdue() = cardSheet("miles", "native-card-miles")

    @Config(qualifiers = "w411dp-h2200dp-xxhdpi")
    @Test fun cardDark() = cardSheet("orbit", "native-card-orbit-dark", dark = true)

    @Config(qualifiers = "w411dp-h2200dp-xxhdpi")
    @Test fun cardBack() = cardSheet("shopper", "native-card-back", flip = true)

    @Config(qualifiers = "w411dp-h1100dp-xxhdpi")
    @Test fun recordPayment() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val d = Engine.get("cardForms", JSONObject().put("key", "miles"))
        rule.mainClock.autoAdvance = false
        rule.setContent { MoneyTheme(dark = false) { Box(Modifier.fillMaxSize().background(P.sheet).padding(top = 24.dp)) { CardForm("pay", "miles", d) { _, _, _ -> } } } }
        rule.mainClock.advanceTimeBy(1_000)
        shot("native-card-pay")
    }

    /** Recording the overdue bill's payment through the engine clears it. */
    @Test fun payingABill() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val d = Engine.get("cardForms", JSONObject().put("key", "miles"))
        assertTrue(Engine.get("card", JSONObject().put("key", "miles")).optBoolean("overdue"))
        val r = Engine.change("pay", JSONObject().put("card", "miles").put("amount", d.getJSONObject("pay").getString("amount")).put("date", d.getString("today")))
        assertTrue(r.optString("toast"), r.optString("toast").contains("paid in full"))
        assertTrue(!Engine.get("card", JSONObject().put("key", "miles")).optBoolean("overdue"))
    }

    /* ---------------- Plan, Activity, Rewards, Trips, Settings ---------------- */

    /** A page drawn on the demo after its figures are worked out (`figures`), on the page colour. */
    private fun page(name: String, dark: Boolean = false, sheet: Boolean = false, wait: Long = 2_500, accent: String = "moss", figures: () -> JSONObject, draw: @Composable (JSONObject) -> Unit) {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val d = figures()
        assertTrue(d.toString().take(300), !d.has("error"))
        rule.mainClock.autoAdvance = false
        rule.setContent {
            MoneyTheme(dark = dark, accent = accent) {
                Box(Modifier.fillMaxSize().background(if (sheet) P.sheet else P.page).padding(top = if (sheet) 24.dp else 16.dp)) { draw(d) }
            }
        }
        rule.mainClock.advanceTimeBy(wait)
        shot(name)
    }
    private val noPlan = PlanActions({ _, _ -> }, { _, _ -> }, {}, { _, _ -> }, {}, {})

    /** Every folded section open (they keep how you left them while the app is open, so each test sets its own). */
    private fun folds(vararg open: String) { com.yashdobal.money.ui.Folds.open.clear(); open.forEach { com.yashdobal.money.ui.Folds.open[it] = true } }
    @org.junit.Before fun folded() = folds()

    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun planFolded() = page("native-plan-folded", figures = { Engine.get("plan") }) { PlanScreen(it, noPlan) }

    /** A tap opens a section, and another folds it again. */
    @Config(qualifiers = "w411dp-h1800dp-xxhdpi")
    @Test fun planUnfold() {
        page("native-plan-unfold", figures = { Engine.get("plan") }) { PlanScreen(it, noPlan) }
        rule.onAllNodesWithText("Add a goal").assertCountEquals(0)
        rule.onAllNodesWithText("Goals").onLast().performClick(); rule.mainClock.advanceTimeBy(1_500)
        rule.onAllNodesWithText("Add a goal").assertCountEquals(1)
        shot("native-plan-unfold")
        rule.onAllNodesWithText("Goals").onLast().performClick(); rule.mainClock.advanceTimeBy(1_500)
        rule.onAllNodesWithText("Add a goal").assertCountEquals(0)
    }

    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun rewardsFolded() = page("native-rewards-folded", dark = true, figures = { Engine.get("rewards") }) { RewardsScreen(it, null, {}, {}) { _, _ -> } }

    @Config(qualifiers = "w411dp-h1500dp-xxhdpi")
    @Test fun limitsSheet() = page("native-limits", sheet = true, figures = {
        Engine.change("setLimits", JSONObject().put("all", JSONObject().put("Food & dining", "10000")))
        Engine.get("limits")
    }) { com.yashdobal.money.ui.LimitsSheet(it) { _, _, _ -> } }

    /** Categories against their limits: one over, one with room. */
    @Config(qualifiers = "w411dp-h1800dp-xxhdpi")
    @Test fun spendLimits() = page("native-spend-limits", figures = {
        Engine.change("setLimits", JSONObject().put("all", JSONObject().put("Food & dining", "100").put("Shopping", "900000")))
        Engine.get("spend", JSONObject().put("ym", ""))
    }) { SpendScreen(parseSpend(it), pick = {}, openPay = {}) }

    @Config(qualifiers = "w411dp-h3600dp-xxhdpi")
    @Test fun planLight() = page("native-plan", figures = { folds("flow", "cal", "goals", "emis", "subs"); Engine.get("plan") }) { PlanScreen(it, noPlan) }

    @Config(qualifiers = "w411dp-h3600dp-xxhdpi")
    @Test fun planDark() = page("native-plan-dark", dark = true, figures = { folds("flow", "cal", "goals", "emis", "subs"); Engine.get("plan") }) { PlanScreen(it, noPlan) }

    /** Plan days before payday: the old salary is gone, the coming one has every card and the bank balance, the one after none. */
    @Config(qualifiers = "w411dp-h1800dp-xxhdpi")
    @Test fun planNextTwo() {
        val late = demoAt + 19 * 86_400_000L      // 27 December
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), late)
        val next = Engine.get("plan", JSONObject().put("view", "next")).getJSONObject("planner")
        assertEquals("Money in bank", next.getJSONArray("bank").getJSONObject(0).getString("title"))
        assertEquals(3, next.getJSONArray("cards").length())
        page("native-plan-after", figures = { Engine.loadDemo(demo(), late); Engine.get("plan", JSONObject().put("view", "after")) }) { PlanScreen(it, noPlan) }
        rule.onNodeWithText("Next · 31 Dec").assertExists()
        rule.onNodeWithText("Then · 29 Jan").assertExists()
        rule.onAllNodesWithText("This month", substring = true).assertCountEquals(0)
    }

    @Config(qualifiers = "w411dp-h2400dp-xxhdpi")
    @Test fun planComing() {
        page("native-plan-coming", figures = { Engine.loadDemo(demo(), demoAt + 19 * 86_400_000L); Engine.get("plan", JSONObject().put("view", "next")) }) { PlanScreen(it, noPlan) }
        rule.onNodeWithText("Money in bank").assertExists()
        rule.onNodeWithText("Everything on your cards today, whatever its due date.").assertExists()
    }

    /** A slider moved through the engine changes what's left for you, and Reset puts it back. */
    @Test fun planSliders() {
        assumeTrue("the engine for this computer wasn't built", Engine.ready)
        Engine.loadDemo(demo(), demoAt)
        val before = Engine.get("plan").getJSONObject("planner")
        val k = before.getJSONArray("sliders").getJSONObject(0).getString("k")
        Engine.change("plan", JSONObject().put("k", k).put("v", 0))
        val after = Engine.get("plan").getJSONObject("planner")
        assertTrue(after.optBoolean("edited"))
        assertTrue(after.getJSONObject("yours").getString("text") != before.getJSONObject("yours").getString("text"))
    }

    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun subSheet() = page("native-plan-sub", sheet = true, figures = {
        val key = Engine.get("plan").getJSONObject("subs").getJSONArray("list").getJSONObject(0).getString("key")
        Engine.get("sub", JSONObject().put("key", key))
    }) { SubSheet(it, {}, {}) { _, _ -> } }

    @Config(qualifiers = "w411dp-h1100dp-xxhdpi")
    @Test fun moveSheet() = page("native-plan-move", sheet = true, figures = {
        val goals = Engine.get("plan").getJSONObject("goals").getJSONArray("list")
        assumeTrue("the demo has no goals", goals.length() > 0)
        Engine.get("goalMove", JSONObject().put("key", goals.getJSONObject(0).getString("id")))
    }) { MoveSheet(it) { _, _, _ -> } }

    /** A goal's amount for this month: the plan's, your own, and what the months after then ask for. */
    @Config(qualifiers = "w411dp-h1100dp-xxhdpi")
    @Test fun goalMonthSheet() = page("native-plan-goal-month", sheet = true, figures = {
        val goals = Engine.get("plan").getJSONObject("goals").getJSONArray("list")
        val g = (0 until goals.length()).map { goals.getJSONObject(it) }.firstOrNull { it.optBoolean("canSet") }
        assumeTrue("the demo has no goal with a date", g != null)
        Engine.get("goalMonth", JSONObject().put("key", g!!.getString("id")))
    }) { GoalMonthSheet(it) { _, _, _ -> } }

    @Config(qualifiers = "w411dp-h2600dp-xxhdpi")
    @Test fun activity() = page("native-activity", figures = { Engine.get("activity") }) { ActivityScreen(it, JSONObject(), {}) { _, _ -> } }

    /** Under Cards: a second line of chips, one card picked, and only its payments; leaving Cards drops the card. */
    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun activityOneCard() {
        val args = JSONObject().put("f", "cards").put("card", "orbit")
        var asked: JSONObject? = null
        page("native-activity-card", figures = { Engine.get("activity", args) }) { ActivityScreen(it, args, { a -> asked = a }) { _, _ -> } }
        rule.onNodeWithText("All cards").performClick(); rule.mainClock.advanceTimeBy(500)
        assertEquals("cards|", asked!!.getString("f") + "|" + asked!!.getString("card"))
        rule.onNodeWithText("Money out").performClick(); rule.mainClock.advanceTimeBy(500)
        assertEquals("out|", asked!!.getString("f") + "|" + asked!!.getString("card"))
    }

    @Config(qualifiers = "w411dp-h1800dp-xxhdpi")
    @Test fun activityFiltered() = page("native-activity-food", dark = true, figures = { Engine.get("activity", JSONObject().put("f", "out").put("q", "swiggy")) }) {
        ActivityScreen(it, JSONObject().put("f", "out").put("q", "swiggy"), {}) { _, _ -> }
    }

    @Config(qualifiers = "w411dp-h3400dp-xxhdpi")
    @Test fun rewards() {
        var search: JSONObject? = null
        page("native-rewards", figures = {
            val a = JSONObject().put("q", "Swiggy order 600")
            search = Engine.get("rewSearch", a).put("q", "Swiggy order 600").put("args", a)
            folds("month", "wallet", "missed", "next", "milestones", "prefs")
            Engine.get("rewards")
        }) { RewardsScreen(it, search, {}, {}) { _, _ -> } }
    }

    @Config(qualifiers = "w411dp-h3400dp-xxhdpi")
    @Test fun trips() = page("native-trips", figures = { Engine.get("trips") }) { TripsScreen(it, { _, _ -> }, {}) { _, _ -> } }

    /** Abroad, at night, with an HSBC TravelOne and its points: the answer, both airlines, and the points programmes. */
    @Config(qualifiers = "w411dp-h3800dp-xxhdpi")
    @Test fun tripsAbroad() = page("native-trips-abroad", dark = true, figures = { tripAbroad(); Engine.get("trips") }) { TripsScreen(it, { _, _ -> }, {}) { _, _ -> } }

    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun tripWay() = page("native-trips-way", sheet = true, figures = {
        tripAbroad()
        val b = Engine.get("trips").getJSONArray("book").getJSONObject(0)
        Engine.get("tripWay", JSONObject().put("key", "flight|" + b.getJSONObject("best").getString("id")))
    }) { TripWaySheet(it) }

    private fun tripAbroad() {
        Engine.change("setTrip", JSONObject().put("k", "to").put("v", "singapore-sg"))
        Engine.change("tripCard", JSONObject().put("id", "hsbc-travelone").put("mine", true).put("have", "30000"))
    }

    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun tripPlaces() = page("native-trips-places", sheet = true, figures = { Engine.get("places", JSONObject().put("q", "kerala")) }) { d -> PlaceSheet("to", { d }) {} }

    @Config(qualifiers = "w411dp-h2600dp-xxhdpi")
    @Test fun settings() = page("native-settings", figures = { Engine.get("settings") }) {
        SettingsScreen(it, FakeHost, "you@example.com", true, {}, {}, {}, {}, {}) { _, _ -> }
    }

    @Config(qualifiers = "w411dp-h2600dp-xxhdpi")
    @Test fun settingsDark() = page("native-settings-dark", dark = true, figures = { Engine.get("settings") }) {
        SettingsScreen(it, FakeHost, "you@example.com", false, {}, {}, {}, {}, {}) { _, _ -> }
    }

    // the colour themes: Settings in Indigo (its swatch chosen), and in dark with Rose
    @Config(qualifiers = "w411dp-h1200dp-xxhdpi")
    @Test fun settingsIndigo() = page("native-settings-indigo", accent = "indigo", figures = { Engine.get("settings") }) {
        SettingsScreen(it, IndigoHost, "you@example.com", true, {}, {}, {}, {}, {}) { _, _ -> }
    }
    @Config(qualifiers = "w411dp-h1200dp-xxhdpi")
    @Test fun plansRose() = page("native-plan-rose-dark", dark = true, accent = "rose", figures = { Engine.get("plan") }) { PlanScreen(it, noPlan) }
    private object IndigoHost : SettingsHost by FakeHost { override val accent = "indigo" }

    private object FakeHost : SettingsHost {
        override val look = "auto"
        override fun setLook(t: String) {}
        override fun lockAvailable() = true
        override fun lockOn() = true
        override fun setLock(on: Boolean, done: (Boolean, String?) -> Unit) {}
        override fun lockAfter() = 60
        override fun setLockAfter(seconds: Int) {}
        override fun hideRecents() = false
        override fun setHideRecents(on: Boolean) {}
        override fun testAlert() = "shown"
        override fun openNotificationSettings() {}
        override fun share(name: String, text: String) {}
        override fun version() = "test"
    }

    /* ---------------- the last forms ---------------- */

    private fun firstTx(f: String): String = Engine.get("activity", JSONObject().put("f", f).put("limit", 1000))
        .getJSONArray("days").getJSONObject(0).getJSONArray("rows").getJSONObject(0).getString("id")

    /** Money a friend paid back: it's yours, unless you say it was for a card's bill. */
    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun txPaidBack() {
        page("native-tx-payback", sheet = true, figures = { Engine.get("tx", JSONObject().put("key", "demo-payback-rohan")) }) { TxSheet(it, { _, _, _ -> }, { _, _ -> }, {}) {} }
        rule.onNodeWithText("What was it for?").assertExists()
        rule.onNodeWithText("It's yours to spend. Pick a card only if it was for something on its bill.").assertExists()
        rule.onNodeWithText("Lotus Orbit").performClick(); rule.waitForIdle(); rule.mainClock.advanceTimeBy(1_000)
        rule.onNodeWithText("Kept for that card's bill, so it isn't counted as yours to spend.").assertExists()
    }

    @Config(qualifiers = "w411dp-h2000dp-xxhdpi")
    @Test fun txCard() = page("native-tx", sheet = true, figures = { Engine.get("tx", JSONObject().put("key", firstTx("cards"))) }) { TxSheet(it, { _, _, _ -> }, { _, _ -> }, {}) {} }

    @Config(qualifiers = "w411dp-h2000dp-xxhdpi")
    @Test fun txBank() = page("native-tx-bank", sheet = true, dark = true, figures = { Engine.get("tx", JSONObject().put("key", firstTx("bank"))) }) { TxSheet(it, { _, _, _ -> }, { _, _ -> }, {}) {} }

    @Config(qualifiers = "w411dp-h2000dp-xxhdpi")
    @Test fun addCard() = page("native-addcard", sheet = true, figures = { Engine.get("addCardForm") }) { AddCardSheet(it) { _, _, _ -> } }

    @Config(qualifiers = "w411dp-h2400dp-xxhdpi")
    @Test fun editCard() = page("native-editcard", sheet = true, figures = { Engine.get("editCard", JSONObject().put("key", "orbit")) }) { EditCardSheet(it, { _, _, _ -> }) { _, _ -> null } }

    @Config(qualifiers = "w411dp-h3600dp-xxhdpi")
    @Test fun salary() = page("native-salary", sheet = true, figures = { Engine.get("salary") }) { SalarySheet(it, { _, _ -> }, { _, _ -> }) {} }

    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun setup() = page("native-setup", sheet = true, figures = { Engine.get("setup") }) { SetupSheet(it, {}, { null }) { _, _, _ -> } }

    @Config(qualifiers = "w411dp-h1600dp-xxhdpi")
    @Test fun net() = page("native-net", sheet = true, figures = { Engine.get("net") }) { NetSheet(it) {} }

    @Config(qualifiers = "w411dp-h1800dp-xxhdpi")
    @Test fun bank() = page("native-bank", sheet = true, dark = true, figures = { Engine.get("bank") }) { BankSheet(it) }

    // the demo has its first bank set and its second not: one with "That's right", one waiting for a number
    @Config(qualifiers = "w411dp-h1400dp-xxhdpi")
    @Test fun balances() = page("native-balances", sheet = true, figures = { Engine.get("balances") }) { BalancesSheet(it, { _, _, _ -> }) { _, _, _ -> } }
}
