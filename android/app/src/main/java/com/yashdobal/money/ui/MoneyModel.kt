package com.yashdobal.money.ui

import android.app.Application
import android.text.format.DateUtils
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
import com.yashdobal.money.core.Offline
import com.yashdobal.money.core.Refused
import com.yashdobal.money.core.Store
import com.yashdobal.money.core.Supabase
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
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

    var phase by mutableStateOf(Phase.Starting); private set
    var today by mutableStateOf<Today?>(null); private set
    var refreshing by mutableStateOf(false); private set
    /** A short line under the title: "Updated 2 min ago", "Offline · your last figures", … */
    var feed by mutableStateOf(""); private set
    var feedTone by mutableStateOf(""); private set
    var problem by mutableStateOf<String?>(null); private set
    /** Spending, for the month picked ("" = the latest). */
    var spend by mutableStateOf<Spend?>(null); private set
    var cards by mutableStateOf<CardsView?>(null); private set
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
            if (today != null) { phase = Phase.Ready; feed = "Your last figures" }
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
        version++
    }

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
        val r = runCatching { withContext(Dispatchers.Default) { Engine.change(name, a) } }
            .getOrElse { done(AddResult(it.message ?: "That couldn't be done", "")); return@launch }
        if (r.has("error")) { done(AddResult(r.optString("error"), r.optString("field"))); return@launch }
        done(AddResult(null, ""))
        screens()
        withContext(Dispatchers.Default) { pushWidget() }
        say(r.optString("toast"))
        send(r)
    }

    /** Sends a change to your account: the notes and payee rules it wrote, then your saved settings. */
    private suspend fun send(r: JSONObject, reload: Boolean = true) {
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
                res.status == 409 -> {
                    unsent = false
                    say("Changed on another device, so this shows the latest.", "warn")
                    refresh(quiet = true)
                }
                else -> { say("Couldn't save that: ${res.error()}", "alert") }
            }
        } catch (e: Offline) {
            unsent = true
            say("You're offline, so that isn't saved yet. It's sent when you're back online.", "warn")
        } catch (e: Exception) {
            say("Couldn't save that: ${e.message}", "alert")
        }
    }

    /** The latest from your account. */
    fun refresh(quiet: Boolean = false) = viewModelScope.launch {
        if (Store.isDemo || loading) return@launch
        loading = true
        try {
            // a change still to send goes first: reloading would lose it
            if (unsent) {
                val pending = runCatching { withContext(Dispatchers.Default) { Engine.change("pending") } }.getOrNull()
                if (pending != null) send(pending, reload = false)
                if (unsent) { feed = "Offline · a change isn't saved yet"; feedTone = "warn"; return@launch }
            }
            refreshing = !quiet
            val s = withContext(Dispatchers.IO) { Supabase.fresh(c) } ?: run { signedOut(null); return@launch }
            val rows = withContext(Dispatchers.IO) { Store.load(c, s) }
            work { Engine.load(rows) }
            screens()
            loadedAt = System.currentTimeMillis()
            phase = Phase.Ready
            problem = null
            feedNow()
            withContext(Dispatchers.Default) { pushWidget() }
            withContext(Dispatchers.IO) { registerDevice() }
        } catch (e: Offline) {
            feed = if (today != null) "Offline · showing your last figures" else "You're offline"; feedTone = "warn"
            if (today == null) { problem = "Couldn't reach your account. Check the connection and pull to try again."; phase = Phase.Ready }
        } catch (e: Refused) {
            signedOut("Your sign-in ran out. Sign in again with a code.")
        } catch (e: Exception) {
            feed = "Couldn't work out the figures"; feedTone = "alert"
            if (today == null) { problem = e.message ?: "Something went wrong"; phase = Phase.Ready }
        } finally { refreshing = false; loading = false }
    }

    /**
     * Back in the app: a new day means new figures; after a while, the latest from your account. Back from a web page
     * (`changed`: it may have changed something), the latest at once.
     */
    fun resumed(changed: Boolean = false) {
        if (phase != Phase.Ready) return
        feedNow()
        if (Store.isDemo) return
        if (changed || unsent || System.currentTimeMillis() - loadedAt > 5 * 60_000) refresh(quiet = changed)
        else viewModelScope.launch { runCatching { screens() } }
    }

    private fun feedNow() {
        if (loadedAt == 0L) return
        feedTone = ""
        feed = if (System.currentTimeMillis() - loadedAt < 60_000) "Updated just now"
            else "Updated " + DateUtils.getRelativeTimeSpanString(loadedAt, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS)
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
    init { start() }

    private suspend fun signedOut(why: String?) {
        withContext(Dispatchers.IO) { Account.signedOut(c); Store.forget(c) }
        today = null; spend = null; cards = null; phase = Phase.SignedOut; signInError = why; feed = ""
    }
}
