package com.yashdobal.money.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** What Settings needs from the phone itself: the theme, the fingerprint lock, alerts, sharing a file, signing out. */
interface SettingsHost {
    val look: String
    fun setLook(t: String)
    /** The colour theme (Theme.kt Accents, or "phone"). */
    val accent: String get() = "moss"
    fun setAccent(a: String) {}
    fun lockAvailable(): Boolean
    fun lockOn(): Boolean
    fun setLock(on: Boolean, done: (Boolean, String?) -> Unit)
    fun lockAfter(): Int
    fun setLockAfter(seconds: Int)
    fun hideRecents(): Boolean
    fun setHideRecents(on: Boolean)
    /** "shown", "asking" or "settings:…" (Notifier.test). */
    fun testAlert(): String
    fun openNotificationSettings()
    fun share(name: String, text: String)
    fun version(): String
}

/**
 * Settings: appearance, the lock, alerts, your data, sync and the account. The figures are the engine's ("settings");
 * the phone's own switches are read from the phone.
 */
@Composable
fun SettingsScreen(d: JSONObject, h: SettingsHost, email: String, demo: Boolean, open: (String) -> Unit, web: (String) -> Unit,
                   csv: () -> Unit, readEmails: () -> Unit, signOut: () -> Unit, say: (String, String) -> Unit) {
    var tick by remember { mutableStateOf(0) }   // the phone's switches read again after a change
    Column(Modifier.fillMaxWidth().padding(horizontal = S.page).padding(bottom = S.xxl), verticalArrangement = Arrangement.spacedBy(S.xl)) {
        Rise(0, "set-look") {
            Panel("Appearance") {
                SetRow("palette", "Theme", below = { Seg(listOf(Opt("auto", "Auto"), Opt("light", "Light"), Opt("dark", "Dark")), h.look) { h.setLook(it) } })
                Divider()
                SetRow("palette", "Colour", if (h.accent == "phone") "your phone's colours, from the wallpaper" else "buttons, chosen things and the safe-to-spend figure",
                    below = { Swatches(h.accent) { h.setAccent(it) } })
            }
        }
        Rise(1, "set-lock") {
            key(tick) {
                Panel("Security") {
                    val avail = h.lockAvailable(); val on = h.lockOn()
                    ToggleRow("finger", "Fingerprint lock", if (avail) "asks for your fingerprint or phone PIN to open Money" else "set a screen lock on your phone first",
                        on = on, label = "Fingerprint lock") { v -> h.setLock(v) { ok, msg -> tick++; if (!ok && msg != null) say(msg, "warn") } }
                    if (on) {
                        Divider()
                        SetRow("refresh", "Lock after", "how long Money can sit in the background before it asks again",
                            below = { Seg(listOf(Opt("0", "Right away"), Opt("60", "1 min"), Opt("300", "5 min")), h.lockAfter().toString()) { h.setLockAfter(it.toInt()); tick++ } })
                    }
                    Divider()
                    ToggleRow("eyeOff", "Hide in recent apps", "also blocks screenshots of Money",
                        on = h.hideRecents(), label = "Hide in recent apps") { v -> h.setHideRecents(v); tick++; if (v) say("Hidden in recent apps. Screenshots of Money are blocked too.", "") }
                }
            }
        }
        Rise(2, "set-alerts") {
            Panel("Alerts") {
                SetRow("bell", "Send a test alert", "bills, EMIs, salary, a 9 PM summary") {
                    when (val r = h.testAlert()) {
                        "shown" -> say("Sent. It should be in your notifications.", "")
                        "asking" -> {}
                        else -> if (r.startsWith("settings")) say("Turn on Money's alerts in Android's settings, then try again.", "warn")
                    }
                }
                Divider()
                SetRow("phone", "Alert sound and vibration", "Android's settings for Money") { h.openNotificationSettings() }
            }
        }
        Rise(3, "set-data") {
            Panel("Your data") {
                SetRow("download", "Export to CSV", d.str("nTx")) { csv() }
                Divider()
                SetRow("mail", "Read emails now", "ask the collector to check Gmail") { readEmails() }
                Divider()
                SetRow("rule", "Saved payee rules", d.str("rules")) { open("rules") }
                Divider()
                SetRow("card", "Your banks and cards", d.str("banks")) { web("settings?sheet=setup") }
                Divider()
                SetRow("bank", "Bank balances", d.str("balances")) { if (d.optBoolean("hasBanks")) open("balances") else web("settings?sheet=setup") }
                Divider()
                SetRow("salary", "Salary & fixed payments", "offer letter, your split, EMIs") { web("plan?sheet=salary") }
            }
        }
        Rise(4, "set-sync") {
            Panel("Sync") {
                SetRow("cloud", "Emails last read", d.str("lastRead"))
                Divider()
                SetRow("db", "Database", if (demo) "the demo" else d.str("database"))
            }
        }
        Rise(5, "set-account") {
            Panel("Account") {
                SetRow("user", if (demo) "The demo (made-up data)" else email.ifEmpty { "Signed in" }, "Money · engine ${d.str("engine")} · Android app ${h.version()}")
                if (!demo) {
                    Divider()
                    var armed by remember { mutableStateOf(false) }
                    SetRow("out", if (armed) "Tap again to sign out" else "Sign out", danger = true) { if (armed) signOut() else armed = true }
                }
            }
        }
    }
}

/* ---------------- the sheets ---------------- */

/** Your payee rules: each gives every payment to that payee its category. */
@Composable
fun RulesSheet(d: JSONObject, act: (String, JSONObject) -> Unit) {
    val p = P
    val rules = d.objs("rules")
    SheetBody("Saved payee rules") {
        if (rules.isEmpty()) Note("No rules yet. Open a transaction and turn on \"Always use this for …\" to add one.")
        else {
            Note("Each rule gives every payment to that payee its category, past and future. Remove one to go back to the category the alert came with.")
            Spacer(Modifier.height(S.m))
            Panel(null) {
                rules.forEachIndexed { i, r ->
                    if (i > 0) Divider()
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) { ListRow(r.str("pattern"), r.str("cat"), lead = { CatIcon(r.str("cat")) }) }
                        Box(Modifier.size(44.dp).pressable { act("delRule", JSONObject().put("pattern", r.str("pattern"))) }
                            .semantics { contentDescription = "Remove rule for ${r.str("pattern")}" }, contentAlignment = Alignment.Center) { Icon("close", size = 16.dp, color = p.ink3) }
                    }
                }
            }
        }
    }
}

/** Your bank balances: each bank's balance now (what you entered, plus the alerts since), "That's right" to say it
 *  matches the bank's app without typing it again, and a box for a new number when it doesn't. */
@Composable
fun BalancesSheet(d: JSONObject, save: Save, keep: Save) {
    val p = P
    val parts = d.objs("parts")
    val vals = remember { mutableStateOf(mapOf<String, String>()) }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    SheetBody("Your bank balances") {
        Note("Open each bank's app. If the balance here matches, tap That's right. If not, enter what the app shows.")
        parts.forEach { x ->
            val key = x.str("key")
            Spacer(Modifier.height(S.m))
            Column(Modifier.fillMaxWidth().clip(Round).background(p.sheet).border(1.dp, p.line, Round).padding(S.l)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(x.str("name"), style = Type.heading, color = p.ink, modifier = Modifier.weight(1f))
                    if (x.optBoolean("set")) {
                        if (x.optBoolean("checkedToday")) Text("Checked today", style = Type.small, color = p.accent)
                        else Chip("That's right", false, small = true) {
                            err = null
                            keep("confirmBalance", JSONObject().put("key", key)) { r -> err = r.error }
                        }
                    }
                }
                Text(x.str("now"), style = Type.figure, color = if (x.optBoolean("set")) p.ink else p.ink3, modifier = Modifier.padding(top = S.xs))
                Text(x.str("from"), style = Type.small, color = p.ink3, modifier = Modifier.padding(top = S.xs))
                if (x.str("moved").isNotEmpty()) Text(x.str("moved"), style = Type.small, color = p.ink3)
                if (x.str("warn").isNotEmpty()) Note(x.str("warn"), "warn", Modifier.padding(top = S.s))
                Spacer(Modifier.height(S.s))
                InputField(x.str("label"), vals.value[key].orEmpty(), x.str("hint"), numeric = true) { vals.value = vals.value + (key to it); err = null }
            }
        }
        err?.let { FieldError(it) }
        Spacer(Modifier.height(S.xl))
        Primary(if (parts.size > 1) "Save new balances" else "Save new balance", busy) {
            busy = true
            save("setBalances", JSONObject().put("values", JSONObject(vals.value as Map<*, *>))) { busy = false; err = it.error }
        }
    }
}

/** The colour themes as round swatches, each with its name; the chosen one has a ring and a tick. */
@Composable
private fun Swatches(value: String, onPick: (String) -> Unit) {
    val p = P
    val dynamic = if (phoneColours) {
        val ctx = androidx.compose.ui.platform.LocalContext.current
        (if (p.dark) androidx.compose.material3.dynamicDarkColorScheme(ctx) else androidx.compose.material3.dynamicLightColorScheme(ctx)).primary
    } else null
    val all = Accents.map { Triple(it.key, it.label, if (p.dark) it.dark.accent else it.light.accent) } +
        (if (dynamic != null) listOf(Triple("phone", "Phone", dynamic)) else emptyList())
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(top = S.m), horizontalArrangement = Arrangement.spacedBy(S.m)) {
        all.forEach { (k, label, c) ->
            val on = value == k || (k == "moss" && all.none { it.first == value })
            Column(Modifier.width(52.dp).pressable { if (!on) onPick(k) }.semantics { contentDescription = "$label colour" + if (on) ", chosen" else "" },
                horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.size(40.dp).border(if (on) 2.dp else 1.dp, if (on) p.ink else p.line, CircleShape).padding(if (on) 4.dp else 0.dp)
                    .clip(CircleShape).background(c), contentAlignment = Alignment.Center) {
                    if (on) Icon("tick", size = 16.dp, color = if (k == "ink" && !p.dark) p.sheet else if (k == "ink") p.page else Color.White)
                }
                Text(label, style = Type.small, color = if (on) p.ink else p.ink3, modifier = Modifier.padding(top = S.xs))
            }
        }
    }
}
