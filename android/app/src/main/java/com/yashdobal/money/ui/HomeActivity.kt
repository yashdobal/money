package com.yashdobal.money.ui

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.OnBackPressedCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.fragment.app.FragmentActivity
import com.yashdobal.money.LockGate
import com.yashdobal.money.LockUi
import com.yashdobal.money.MainActivity
import com.yashdobal.money.Prefs
import com.yashdobal.money.R
import com.yashdobal.money.Site

/**
 * The app as you open it: native screens (Jetpack Compose) on Money's own engine. Pages not rebuilt natively yet
 * open as the web pages (MainActivity), signed in with the same sign-in; Back from one comes back here.
 * (FragmentActivity, because the fingerprint prompt needs one.)
 */
class HomeActivity : FragmentActivity() {
    private val model: MoneyModel by viewModels()
    lateinit var lock: LockGate
        private set

    /** The lock screen, drawn by Compose (see App). */
    inner class ComposeLock : LockUi {
        var shown by mutableStateOf(false)
        var message by mutableStateOf<CharSequence>("")
        override var onUnlock: () -> Unit = {}
        override fun show() { shown = true }
        override fun hide() { shown = false }
        override fun setText(t: CharSequence) { message = t }
        override fun post(r: Runnable) { window.decorView.post(r) }
    }
    private val lockUi = ComposeLock()
    /** A route asked for from outside (the widget, a notification, a shortcut), handled by App. */
    var pending by mutableStateOf<String?>(null)

    override fun onCreate(saved: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(saved)
        if (Prefs.hideRecents(this)) window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        lock = LockGate(this, lockUi) {}
        val restored = saved != null && alive
        lock.onCreate(coldStart = !restored || saved!!.getBoolean("locked"))
        alive = true
        pending = routeOf(intent)
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() { if (!backInApp()) moveTaskToBack(true) }
        })
        com.yashdobal.money.Crash.showIfAny(this)
        setContent {
            MoneyTheme {
                App(model, lockUi.shown, lockUi.message, lockUi.onUnlock, this)
            }
        }
    }

    /** Back inside the app (closes a sheet, goes to Today); App sets it. */
    var backInApp: () -> Boolean = { false }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        routeOf(intent)?.let { pending = it }
    }

    private fun routeOf(i: Intent?): String? {
        val d = i?.data ?: return null
        if (!Site.isOurs(d)) return null
        return d.fragment?.trimStart('/')?.ifEmpty { null }
    }

    /** One of the web pages ("cards", "today?sheet=add", …), over this screen. */
    fun openWeb(route: String) {
        wentToWeb = true
        LockGate.handOff()
        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(Site.at("#/$route")), this, MainActivity::class.java)
            .putExtra(MainActivity.EXTRA_INSIDE, true)
            .addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT))
        overridePendingTransition(R.anim.page_in, R.anim.page_hold)
    }

    override fun onStart() { super.onStart(); lock.onStart() }
    /** Back from a web page, which may have changed something: the latest from your account. */
    private var wentToWeb = false
    override fun onResume() { super.onResume(); lock.onResume(); model.resumed(changed = wentToWeb); wentToWeb = false }
    override fun onStop() { super.onStop(); lock.onStop(isChangingConfigurations) }
    override fun onSaveInstanceState(out: Bundle) { super.onSaveInstanceState(out); out.putBoolean("locked", lock.locked) }

    companion object { @Volatile private var alive = false }
}
