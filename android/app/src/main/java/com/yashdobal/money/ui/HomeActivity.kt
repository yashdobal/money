package com.yashdobal.money.ui

import android.Manifest
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.OnBackPressedCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.SideEffect
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import androidx.fragment.app.FragmentActivity
import com.yashdobal.money.BuildConfig
import com.yashdobal.money.LockGate
import com.yashdobal.money.LockUi
import com.yashdobal.money.MainActivity
import com.yashdobal.money.Notifier
import com.yashdobal.money.Prefs
import com.yashdobal.money.R
import com.yashdobal.money.Site
import java.io.File

/**
 * The app as you open it: native screens (Jetpack Compose) on Money's own engine. Pages not rebuilt natively yet
 * open as the web pages (MainActivity), signed in with the same sign-in; Back from one comes back here.
 * (FragmentActivity, because the fingerprint prompt needs one.)
 */
class HomeActivity : FragmentActivity(), SettingsHost {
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
        themeNow = Prefs.theme(this)
        accentNow = Prefs.accent(this)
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
            val dark = when (themeNow) { "light" -> false; "dark" -> true; else -> isSystemInDarkTheme() }
            // the clock and battery icons follow the look too
            SideEffect {
                WindowCompat.getInsetsController(window, window.decorView).apply { isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark }
            }
            MoneyTheme(dark = dark, accent = accentNow) {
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

    /** A link out of the app (a bank email in Gmail). */
    fun openUrl(url: String) {
        LockGate.handOff()
        runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }.onFailure { model.say("No app here can open that", "warn") }
    }

    override fun onStart() { super.onStart(); lock.onStart() }
    /** Back from a web page, which may have changed something: the latest from your account. */
    private var wentToWeb = false
    override fun onResume() { super.onResume(); lock.onResume(); model.resumed(changed = wentToWeb); wentToWeb = false }
    override fun onPause() { super.onPause(); model.paused() }
    override fun onStop() { super.onStop(); lock.onStop(isChangingConfigurations) }
    override fun onSaveInstanceState(out: Bundle) { super.onSaveInstanceState(out); out.putBoolean("locked", lock.locked) }

    /* ---- what Settings needs from the phone (SettingsHost) ---- */
    private var themeNow by mutableStateOf("auto")
    override val look: String get() = themeNow
    override fun setLook(t: String) { Prefs.setTheme(this, t); themeNow = t }
    private var accentNow by mutableStateOf("moss")
    override val accent: String get() = accentNow
    override fun setAccent(a: String) { Prefs.setAccent(this, a); accentNow = a }
    override fun lockAvailable() = lock.available()
    override fun lockOn() = lock.enabled()
    override fun setLock(on: Boolean, done: (Boolean, String?) -> Unit) = lock.requestToggle(on, done)
    override fun lockAfter() = Prefs.lockAfter(this)
    override fun setLockAfter(seconds: Int) { if (seconds in setOf(0, 60, 300)) Prefs.setLockAfter(this, seconds) }
    override fun hideRecents() = Prefs.hideRecents(this)
    override fun setHideRecents(on: Boolean) {
        Prefs.setHideRecents(this, on)
        if (on) window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }
    private val askNotif = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) Notifier.showTest(this) else model.say("Alerts are off. Turn them on in the phone's settings.", "warn")
    }
    override fun testAlert(): String = Notifier.test(this) { if (Build.VERSION.SDK_INT >= 33) askNotif.launch(Manifest.permission.POST_NOTIFICATIONS) }
    override fun openNotificationSettings() = Notifier.openAppSettings(this)
    /** A file (the CSV) to save or send, through Android's share sheet. */
    override fun share(name: String, text: String) {
        val safe = name.replace(Regex("[^A-Za-z0-9._-]"), "_").take(80).ifEmpty { "money.csv" }
        val dir = File(cacheDir, "share").apply { mkdirs() }
        dir.listFiles()?.forEach { it.delete() }
        val f = File(dir, safe)
        f.writeText(text, Charsets.UTF_8)
        val uri = FileProvider.getUriForFile(this, "$packageName.files", f)
        val send = Intent(Intent.ACTION_SEND).setType("text/csv").putExtra(Intent.EXTRA_STREAM, uri)
            .putExtra(Intent.EXTRA_SUBJECT, safe).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        send.clipData = ClipData.newRawUri(safe, uri)
        LockGate.handOff()
        runCatching { startActivity(Intent.createChooser(send, safe)) }.onFailure { model.say("No app here can take the file", "warn") }
    }
    override fun version(): String = BuildConfig.VERSION_NAME

    companion object { @Volatile private var alive = false }
}
