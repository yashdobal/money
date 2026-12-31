package com.yashdobal.money.ui

import android.app.Application
import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.yashdobal.money.Account
import com.yashdobal.money.Alerts
import com.yashdobal.money.Prefs
import com.yashdobal.money.WidgetStore
import com.yashdobal.money.core.Engine
import com.yashdobal.money.core.Net
import com.yashdobal.money.core.Offline
import com.yashdobal.money.core.Refused
import com.yashdobal.money.core.Store
import com.yashdobal.money.core.Supabase
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONObject

enum class Phase { Starting, SignedOut, Ready }

/**
 * The app's state: signed in or not, Today's figures, and a line on how fresh they are.
 *
 * It opens on the copy kept on the phone at once (no spinner), then loads the latest in the background. Every
 * figure comes from the engine (core.Engine); this only fetches rows and hands them over.
 */
class MoneyModel(app: Application) : AndroidViewModel(app) {
    private val c get() = getApplication<Application>()
    /** Held while a change is made and sent, and while a reload runs: they take turns. */
    private val gate = Mutex()

    var phase by mutableStateOf(Phase.Starting); private set
    var today by mutableStateOf<Today?>(null); private set
    var refreshing by mutableStateOf(false); private set
    /** A short line under the title: "Emails checked 2 min ago", "No internet · showing your last figures", … */
    var feed by mutableStateOf(""); private set
    var feedTone by mutableStateOf(""); private set
    var problem by mutableStateOf<String?>(null); private set
    /** Spending, for the month picked ("" = the latest). */
    var spend by mutableStateOf<Spend?>(null); private set
    var cards by mutableStateOf<CardsView?>(null); private set
    /** The other pages (plan, activity, rewards, trips, settings), worked out once opened and again after each change. */
    var pages by mutableStateOf<Map<String, JSONObject>>(emptyMap()); private set
    private val opened = java.util.Collections.synchronizedSet(mutableSetOf<String>())
    /** Which salary Plan shows ("" lets it choose), and what Activity is filtered by. */
    var planView = ""; private set
    var actArgs by mutableStateOf(JSONObject()); private set
    /** The Rewards search and its answer (null: nothing asked). */
    var rewSearch by mutableStateOf<JSONObject?>(null); private set
    /** Goes up each time the figures are worked out again, so open sheets read theirs again. */
    var version by mutableStateOf(0); private set
    private var spendYm = ""
    /** A short note at the bottom ("Added ₹250"), with its tone; it goes by itself. */
    var toast by mutableStateOf<Pair<String, String>?>(null); private set
    private var toastSeq = 0
    private var loadedAt = 0L
    /** A change made here that your account doesn't have yet (you were offline): sent before anything is reloaded. */
    private var unsent = false
    private var loading = false
    /** When the collector last read your emails, and the payments loaded so far. */
    private var checkedAt: Long? = null
    private var seen: Set<String> = emptySet()
    /** Loads that failed in a row; the next try is already planned (retry). */
    private var misses = 0
    private var retry: Job? = null
    private var visible = false
    private var clock: Job? = null

    private fun start() = viewModelScope.launch {
        if (Store.isDemo) {
            work { Engine.loadDemo(Store.demo(c), Store.DEMO_AT) }
            screens()
            feed = "Made-up data · the demo"; phase = Phase.Ready
            return@launch
        }
        if (Supabase.stored(c) == null) { phase = Phase.SignedOut; return@launch }
        val cached = withContext(Dispatchers.IO) { Store.cached(c) }
        if (cached != null) {
            runCatching { work { Engine.load(cached) }; screens() }
            if (today != null) {
                phase = Phase.Ready
                withContext(Dispatchers.IO) { runCatching { Store.facts(cached) }.getOrNull() }?.let { checkedAt = it.first; seen = it.second }
                feedNow()
            }
        }
        refresh()
    }

    private suspend fun work(block: () -> Unit) = withContext(Dispatchers.Default) { block() }

    /** Works out the screens from what the engine holds (on a background thread), then shows them. */
    private suspend fun screens() {
        val (t, sp, cd) = withContext(Dispatchers.Default) {
            Triple(parseToday(Engine.get("today")),
                runCatching { parseSpend(Engine.get("spend", JSONObject().put("ym", spendYm))) }.getOrNull(),
                runCatching { parseCards(Engine.get("cards")) }.getOrNull())
        }
        today = t
        spend = sp
        cards = cd
        val more = withContext(Dispatchers.Default) { opened.toList().associateWith { page(it) }.filterValues { it != null }.mapValues { it.value!! } }
        pages = more
        rewSearch?.optJSONObject("args")?.let { a -> runCatching { withContext(Dispatchers.Default) { searchOf(a) } }.onSuccess { rewSearch = it } }
        version++
    }

    private fun argsOf(name: String): JSONObject = when (name) {
        "plan" -> JSONObject().put("view", planView)
        "activity" -> actArgs
        else -> JSONObject()
    }
    private fun page(name: String): JSONObject? = runCatching { Engine.get(name, argsOf(name)) }.getOrNull()
    private fun searchOf(a: JSONObject): JSONObject = Engine.get("rewSearch", a).put("q", a.optString("q")).put("args", a)

    /** A page opened (plan, activity, rewards, trips, settings): worked out now if it isn't yet. */
    fun open(name: String) = viewModelScope.launch {
        opened.add(name)
        if (pages[name] == null) refreshPage(name)
    }
    private suspend fun refreshPage(name: String) {
        val v = withContext(Dispatchers.Default) { page(name) } ?: return
        pages = pages + (name to v)
    }

    /** Any screen's figures by name and args (the sheets); null if it can't be worked out. */
    suspend fun screen(name: String, args: JSONObject = JSONObject()): JSONObject? =
        runCatching { withContext(Dispatchers.Default) { Engine.get(name, args) } }.getOrNull()

    /** Plan: the other salary; a slider moving (shown at once, saved when you let go); and let go. */
    fun setPlanView(v: String) = viewModelScope.launch { planView = v; refreshPage("plan") }
    fun planDrag(k: String, v: Double) = viewModelScope.launch {
        withContext(Dispatchers.Default) { runCatching { Engine.change("plan", JSONObject().put("k", k).put("v", v).put("view", planView)) } }
        refreshPage("plan")
    }
    fun planSet(k: String, v: Double) = change("plan", JSONObject().put("k", k).put("v", v).put("view", planView))

    /** Activity with these filters ("seq" set: from elsewhere, so the search box takes the new words). */
    fun activity(a: JSONObject, fromElsewhere: Boolean = false) = viewModelScope.launch {
        actArgs = if (fromElsewhere) JSONObject(a.toString()).put("seq", System.nanoTime()) else a
        opened.add("activity")
        refreshPage("activity")
    }

    /** "Which card for…?" (null clears it). */
    fun rewAsk(a: JSONObject?) = viewModelScope.launch {
        rewSearch = if (a == null) null else runCatching { withContext(Dispatchers.Default) { searchOf(a) } }.getOrNull()
    }

    /** Every transaction as CSV: the file's name and its text. */
    suspend fun csv(): Pair<String, String>? = screen("csv")?.let { it.optString("name") to it.optString("text") }

    /** The reload button: emails are being checked now. */
    var checking by mutableStateOf(false); private set
    private var askedAt = 0L

    /**
     * Asks the collector to read Gmail now, waits for it (up to about 2½ minutes: it looks for a request once a
     * minute), then loads what came in. `auto`: the app asked by itself because the hourly check is late, so it says
     * nothing unless something new came.
     */
    fun readEmails(auto: Boolean = false): Job = viewModelScope.launch {
        if (Store.isDemo) { say("The demo doesn't check email"); return@launch }
        if (checking) return@launch
        checking = true
        askedAt = System.currentTimeMillis()
        val had = seen
        var note: Pair<String, String>? = null
        try {
            feedNow()
            val s = withContext(Dispatchers.IO) { Supabase.fresh(c) } ?: run { signedOut(null); return@launch }
            val before = withContext(Dispatchers.IO) { Store.lastSync(s) } ?: 0
            val r = withContext(Dispatchers.IO) { Supabase.call("POST", "/functions/v1/app", JSONObject().put("action", "refresh").toString(), token = s.accessToken, again = true) }
            if (!r.ok) { note = "Couldn't ask for an email check: ${r.error()}" to "alert"; return@launch }
            val requested = r.obj().optLong("requestedAt")
            var done = false; var pickedUp = false
            for (i in 1..38) {
                kotlinx.coroutines.delay(4_000)
                // a dropped request while waiting doesn't end the wait
                try {
                    withContext(Dispatchers.IO) {
                        val now = Supabase.fresh(c) ?: return@withContext
                        done = (Store.lastSync(now) ?: 0) > before
                        if (!done && !pickedUp) pickedUp = Store.pickedUp(now) >= requested
                    }
                } catch (e: Offline) {}
                if (done) break
            }
            refresh(quiet = true).join()
            val new = (seen - had).size
            note = when {
                done && new > 0 && had.isNotEmpty() -> (if (new == 1) "1 new transaction" else "$new new transactions") to ""
                done -> "Emails checked. Nothing new." to ""
                pickedUp -> "Still reading your emails. New ones will show here by themselves." to "info"
                else -> "The email reader in your Google Sheet didn't answer" to "warn"
            }
            if (auto && !(done && new > 0)) note = null
        } catch (e: Offline) { note = (if (Net.phoneOnline(c)) "Couldn't reach your account. Try again in a moment." else "No internet. Try again when you're connected.") to "warn" }
        catch (e: Refused) { signedOut("Your sign-in ran out. Sign in again with a code.") }
        catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (e: Exception) { note = "Couldn't check your emails: ${e.message}" to "alert" }
        finally {
            checking = false
            feedNow()
            if (!auto || note?.second == "") note?.let { say(it.first, it.second) }
        }
    }

    fun signOut() = viewModelScope.launch { signedOut(null) }

    /** A sheet's figures from the engine ("card", "payments", "cardForms" with {key}); null if it can't be worked out. */
    suspend fun sheet(name: String, key: String): JSONObject? =
        runCatching { withContext(Dispatchers.Default) { Engine.get(name, JSONObject().put("key", key)) } }.getOrNull()

    /** Spending for another month. */
    fun pickMonth(ym: String) = viewModelScope.launch {
        spendYm = ym
        runCatching { withContext(Dispatchers.Default) { parseSpend(Engine.get("spend", JSONObject().put("ym", ym))) } }.onSuccess { spend = it }
    }

    /** The add sheet's choices. */
    suspend fun addForm(): AddForm? = runCatching { withContext(Dispatchers.Default) { parseAddForm(Engine.get("addForm")) } }.getOrNull()

    fun say(text: String, tone: String = "") {
        val n = ++toastSeq
        toast = text to tone
        viewModelScope.launch { kotlinx.coroutines.delay(2800); if (toastSeq == n) toast = null }
    }

    /**
     * Adds a payment (the engine's "add"): the screens show it at once, then it's saved to your account in the
     * background. `done` gets the engine's answer: an error for the sheet to show, or none (the sheet closes).
     */
    fun add(a: JSONObject, done: (AddResult) -> Unit) = change("add", a, done)

    /** Any change through the engine ("add", "pay", "limit", "assign", …): shown at once, then saved to your account. */
    fun change(name: String, a: JSONObject, done: (AddResult) -> Unit = {}) = viewModelScope.launch {
        // one change at a time, each sent before the next is made: two quick ones (a sheet that saves as you tap)
        // can't race each other to your account, and a reload can't land between a change and its sending
        gate.withLock {
            val r = runCatching { withContext(Dispatchers.Default) { Engine.change(name, a) } }
                .getOrElse { done(AddResult(it.message ?: "That couldn't be done", "")); return@withLock }
            if (r.has("error")) { done(AddResult(r.optString("error"), r.optString("field"))); return@withLock }
            done(AddResult(null, ""))
            screens()
            withContext(Dispatchers.Default) { pushWidget() }
            r.optString("toast").let { if (it.isNotEmpty()) say(it) }
            send(r) {
                // saved from somewhere else a moment before (the website, another phone): take that copy and make this
                // change again on it, rather than dropping it (a goal you removed would come back)
                val s = withContext(Dispatchers.IO) { Supabase.fresh(c) } ?: return@send
                val rows = withContext(Dispatchers.IO) { Store.load(c, s) }
                work { Engine.load(rows) }
                val again = runCatching { withContext(Dispatchers.Default) { Engine.change(name, a) } }.getOrNull()
                screens()
                if (again == null || again.has("error")) { say("Changed on another device, so this shows the latest.", "warn"); return@send }
                send(again)
            }
        }
    }

    /** Sends a change to your account: the notes and payee rules it wrote, then your saved settings. */
    private suspend fun send(r: JSONObject, reload: Boolean = true, conflict: (suspend () -> Unit)? = null) {
        if (Store.isDemo) { Engine.change("saved"); say("The demo doesn't save changes"); return }
        try {
            val s = withContext(Dispatchers.IO) { Supabase.fresh(c) } ?: run { signedOut("Your sign-in ran out. Sign in again with a code."); return }
            withContext(Dispatchers.IO) {
                val w = r.optJSONArray("writes") ?: org.json.JSONArray()
                for (i in 0 until w.length()) {
                    val x = w.getJSONObject(i)
                    val body = x.optString("body").ifEmpty { null }
                    val prefer = x.optString("prefer")
                    val res = Supabase.call(x.getString("method"), x.getString("path"), body, token = s.accessToken,
                        headers = if (prefer.isNotEmpty()) mapOf("prefer" to prefer) else emptyMap())
                    if (!res.ok) throw Exception(res.error())
                }
            }
            val save = r.optJSONObject("save") ?: run { unsent = false; return }
            val res = withContext(Dispatchers.IO) {
                Supabase.call("POST", "/functions/v1/app", JSONObject().put("action", "save").put("settings", save.get("settings"))
                    .put("baseVersion", save.get("baseVersion")).toString(), token = s.accessToken)
            }
            when {
                res.ok -> {
                    val v = res.obj().optLong("version", save.optLong("baseVersion"))
                    withContext(Dispatchers.Default) { Engine.change("saved", JSONObject().put("version", v)) }
                    unsent = false
                    // keep the copy on the phone in step, so the app opens with this change next time
                    if (reload) refresh(quiet = true)
                }
                res.status == 409 && conflict != null -> { unsent = false; conflict() }
                res.status == 409 -> {
                    unsent = false
                    say("Changed on another device, so this shows the latest.", "warn")
                    refresh(quiet = true)
                }
                else -> { say("Couldn't save that: ${res.error()}", "alert") }
            }
        } catch (e: Offline) {
            unsent = true
            say("Not saved yet: no connection. It's sent by itself when it's back.", "warn")
            if (reload) missed("A change isn't saved yet · trying again")      // (a resend that fails is counted by refresh)
        } catch (e: Exception) {
            say("Couldn't save that: ${e.message}", "alert")
        }
    }

    /** The latest from your account. */
    fun refresh(quiet: Boolean = false): Job = viewModelScope.launch {
        if (Store.isDemo || loading) return@launch
        loading = true
        // after any change being sent (so the reload has it)
        gate.lock()
        try {
            // a change still to send goes first: reloading would lose it
            if (unsent) {
                val pending = runCatching { withContext(Dispatchers.Default) { Engine.change("pending") } }.getOrNull()
                if (pending != null) send(pending, reload = false)
                if (unsent) { missed("A change isn't saved yet · trying again"); return@launch }
            }
            refreshing = !quiet
            val s = withContext(Dispatchers.IO) { Supabase.fresh(c) } ?: run { signedOut(null); return@launch }
            val rows = withContext(Dispatchers.IO) { Store.load(c, s) }
            work { Engine.load(rows) }
            screens()
            withContext(Dispatchers.IO) { runCatching { Store.facts(rows) }.getOrNull() }?.let { checkedAt = it.first; seen = it.second }
            loadedAt = System.currentTimeMillis()
            misses = 0; retry?.cancel(); retry = null
            phase = Phase.Ready
            problem = null
            feedNow()
            withContext(Dispatchers.Default) { pushWidget() }
            withContext(Dispatchers.IO) { registerDevice() }
        } catch (e: Offline) {
            missed()
            if (today == null) { problem = "Couldn't reach your account. Trying again by itself; you can also pull down."; phase = Phase.Ready }
        } catch (e: Refused) {
            signedOut("Your sign-in ran out. Sign in again with a code.")
        } catch (e: Exception) {
            feed = "Couldn't work out the figures"; feedTone = "alert"
            if (today == null) { problem = e.message ?: "Something went wrong"; phase = Phase.Ready }
        } finally { refreshing = false; loading = false; gate.unlock() }
        // the hourly check is late: ask for one (at most every 15 minutes, and only with the app open)
        val late = checkedAt?.let { Net.checkIsLate(it, System.currentTimeMillis()) } == true
        if (late && misses == 0 && visible && phase == Phase.Ready && !checking && System.currentTimeMillis() - askedAt > 15 * 60_000) readEmails(auto = true)
    }

    /** Your account couldn't be reached: say so, and try again by itself (sooner if the connection comes back). */
    private fun missed(text: String? = null) {
        misses++
        feed = text ?: Net.trouble(Net.phoneOnline(c), misses, today != null); feedTone = "warn"
        retry?.cancel()
        if (visible) retry = viewModelScope.launch { kotlinx.coroutines.delay(Net.retryAfter(misses)); retry = null; refresh(quiet = true) }
    }

    /** The phone got a connection (back in signal, Wi-Fi to mobile data): load at once if the last try failed. */
    private val network = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(n: Network) { viewModelScope.launch { if (misses > 0 && visible) { kotlinx.coroutines.delay(500); refresh(quiet = true) } } }
    }
    private fun watchNetwork() { runCatching { c.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(network) } }
    override fun onCleared() { runCatching { c.getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(network) } }

    /** Out of sight: no more tries or reloads until you're back. */
    fun paused() { visible = false; retry?.cancel(); retry = null; clock?.cancel(); clock = null }

    /**
     * Back in the app: a new day means new figures; after a while, the latest from your account. Back from a web page
     * (`changed`: it may have changed something), the latest at once.
     */
    fun resumed(changed: Boolean = false) {
        visible = true
        // while it's open: the "… min ago" stays true, and the latest loads every 10 minutes
        if (clock == null && !Store.isDemo) clock = viewModelScope.launch {
            while (true) {
                kotlinx.coroutines.delay(30_000)
                if (phase == Phase.Ready) { if (System.currentTimeMillis() - loadedAt > 10 * 60_000 && misses == 0) refresh(quiet = true) else feedNow() }
            }
        }
        if (phase != Phase.Ready) return
        feedNow()
        if (Store.isDemo) return
        if (changed || unsent || misses > 0 || System.currentTimeMillis() - loadedAt > 5 * 60_000) refresh(quiet = changed)
        else viewModelScope.launch { runCatching { screens() } }
    }

    private fun feedNow() {
        if (Store.isDemo || misses > 0) return          // what went wrong stays up until it's put right
        if (checking) { feed = "Checking your emails…"; feedTone = "warn"; return }
        val at = checkedAt ?: run { if (loadedAt > 0) { feed = "Emails not checked yet"; feedTone = "" }; return }
        Net.checkedLine(at, System.currentTimeMillis()).let { (t, tone) -> feed = t; feedTone = tone }
    }

    /** The home-screen widget gets the same numbers. */
    private fun pushWidget() { runCatching { WidgetStore.fromApp(c, Engine.get("widget").toString()) } }

    /** This phone's key for the hourly alerts and the widget's background numbers (once per sign-in). */
    private fun registerDevice() {
        if (Prefs.deviceKey(c) != null) return
        val s = Supabase.fresh(c) ?: return
        val r = Supabase.call("POST", "/functions/v1/app", JSONObject().put("action", "register-device").put("name", "Android app").toString(), token = s.accessToken)
        val key = if (r.ok) r.obj().optString("token") else ""
        if (Regex("^[A-Za-z0-9_-]{40,60}$").matches(key)) { Prefs.setDeviceKey(c, key); Alerts.refreshNow(c) }
    }

    /* ---------------- signing in and out ---------------- */

    var email by mutableStateOf(Supabase.lastEmail(app)); private set
    var codeSent by mutableStateOf(false); private set
    var busy by mutableStateOf(false); private set
    var signInError by mutableStateOf<String?>(null); private set

    fun editEmail(v: String) { email = v.trim(); signInError = null }
    fun changeEmail() { codeSent = false; signInError = null }

    fun sendCode() = viewModelScope.launch {
        if (!Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$").matches(email)) { signInError = "That doesn't look like an email address."; return@launch }
        busy = true; signInError = null
        try { withContext(Dispatchers.IO) { Supabase.sendCode(email) }; codeSent = true }
        catch (e: Offline) { signInError = "You're offline. Check the connection and try again." }
        catch (e: Exception) { signInError = e.message }
        finally { busy = false }
    }

    fun verify(code: String) = viewModelScope.launch {
        if (busy) return@launch
        busy = true; signInError = null
        try {
            withContext(Dispatchers.IO) { Supabase.verify(c, email, code.trim()) }
            codeSent = false
            phase = Phase.Starting
            refresh().join()
        } catch (e: Offline) { signInError = "You're offline. Check the connection and try again." }
        catch (e: Exception) { signInError = e.message }
        finally { busy = false }
    }

    // last: Kotlin sets up properties in order, and start() uses the sign-in ones above
    init { start(); if (!Store.isDemo) watchNetwork() }

    private suspend fun signedOut(why: String?) {
        withContext(Dispatchers.IO) { Account.signedOut(c); Store.forget(c) }
        today = null; spend = null; cards = null; pages = emptyMap(); opened.clear(); rewSearch = null; phase = Phase.SignedOut; signInError = why; feed = ""
        checkedAt = null; seen = emptySet(); misses = 0; loadedAt = 0L; retry?.cancel(); retry = null
    }
}
