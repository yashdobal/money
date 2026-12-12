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
    private var loadedAt = 0L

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
        val t = withContext(Dispatchers.Default) { parseToday(Engine.get("today")) }
        today = t
    }

    /** The latest from your account. */
    fun refresh() = viewModelScope.launch {
        if (Store.isDemo || refreshing) return@launch
        refreshing = true
        try {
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
        } finally { refreshing = false }
    }

    /** Back in the app: a new day means new figures; after a while, the latest from your account. */
    fun resumed() {
        if (phase != Phase.Ready) return
        feedNow()
        if (Store.isDemo) return
        if (System.currentTimeMillis() - loadedAt > 5 * 60_000) refresh()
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
        today = null; phase = Phase.SignedOut; signInError = why; feed = ""
    }
}
