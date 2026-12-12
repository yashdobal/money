package com.yashdobal.money.core

import org.json.JSONObject

/**
 * Money's engine (rust/mobile, built into the APK as libmoney.so): the same Rust engine as the website and the
 * server. The app gives it your rows and asks for a screen; every figure and sentence comes back as JSON, so the
 * phone shows exactly what the website shows. Calls are quick (a few milliseconds) but run them off the main thread.
 */
object Engine {
    /** Whether the engine could be loaded (it can't in the build machine's JVM tests). */
    val ready: Boolean by lazy {
        try {
            // the tests on the build machine load the engine built for that computer (-Dmoney.engine=…)
            val host = System.getProperty("money.engine")?.takeIf { java.io.File(it).exists() }
            if (host != null) System.load(host) else System.loadLibrary("money")
            true
        } catch (e: Throwable) { false }
    }

    @JvmStatic private external fun loadRows(rows: String, now: Long): String
    @JvmStatic private external fun loadFixture(fixture: String, now: Long): String
    @JvmStatic private external fun screen(name: String, args: String): String
    @JvmStatic private external fun act(name: String, args: String): String

    private fun checked(s: String): JSONObject {
        val o = JSONObject(s)
        if (o.has("error")) throw EngineError(o.getString("error"))
        return o
    }
    private fun need() { if (!ready) throw EngineError("The engine isn't in this build") }

    /** Your rows from Supabase ({tx, emails, pays, …}, see Store); now 0 means the phone's clock. */
    @Synchronized fun load(rows: String, now: Long = 0) { need(); checked(loadRows(rows, now)) }
    /** The made-up demo data, as if it were `now`. */
    @Synchronized fun loadDemo(fixture: String, now: Long) { need(); checked(loadFixture(fixture, now)) }
    /** A screen's JSON: "today", "widget", … */
    @Synchronized fun get(name: String, args: JSONObject = JSONObject()): JSONObject { need(); return checked(screen(name, args.toString())) }
    /**
     * A change: "add" (a payment), "saved" ({version}: the save went through), "pending" (what's still to save).
     * Comes back as {toast} or {error, field}, with save: {settings, baseVersion} | null and writes: [{method, path,
     * body, prefer}] for the app to send to your account. An {error} here is for you to read, so it isn't thrown.
     */
    @Synchronized fun change(name: String, args: JSONObject = JSONObject()): JSONObject { need(); return JSONObject(act(name, args.toString())) }
}

class EngineError(msg: String) : Exception(msg)
