package com.yashdobal.money.core

import android.content.Context
import com.yashdobal.money.BuildConfig
import com.yashdobal.money.Prefs
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** Your sign-in: {access_token, refresh_token, expires_at (seconds), email}, as the web app keeps it. */
data class Session(val accessToken: String, val refreshToken: String, val expiresAt: Long, val email: String) {
    fun json(): String = JSONObject().put("access_token", accessToken).put("refresh_token", refreshToken)
        .put("expires_at", expiresAt).put("email", email).toString()

    companion object {
        fun parse(s: String?): Session? = try {
            val o = JSONObject(s ?: return null)
            Session(o.getString("access_token"), o.optString("refresh_token"), o.optLong("expires_at"), o.optString("email"))
                .takeIf { it.refreshToken.isNotEmpty() }
        } catch (e: Exception) { null }
    }
}

/** Offline or the server didn't answer: keep what we have and try later. */
class Offline(msg: String) : IOException(msg)
/** The server said no (a wrong code, a sign-in that ran out). */
class Refused(msg: String) : Exception(msg)
/** The server didn't take this sign-in token (it ran out early, or the phone's clock is off): renew it and ask again. */
class TokenSpent : Exception("sign-in token not accepted")

/**
 * Supabase: email-code sign-in and reading your rows (the same calls as rust/app/src/api.rs). The keys are the
 * public ones every visitor's browser gets; row-level security keeps each row to your login.
 *
 * The sign-in is kept in Prefs "session" under the web app's own name, so the web pages inside the app use the
 * same one, and whichever renews it saves it for the other.
 */
object Supabase {
    const val SESSION_KEY = "money-rs-session"
    private val url get() = BuildConfig.SUPABASE_URL
    private val key get() = BuildConfig.SUPABASE_KEY

    fun stored(c: Context): Session? = Session.parse(Prefs.session(c).getString(SESSION_KEY, null))
    fun keep(c: Context, s: Session) { Prefs.session(c).edit().putString(SESSION_KEY, s.json()).putString("money-rs-email", s.email).apply() }
    fun lastEmail(c: Context): String = Prefs.session(c).getString("money-rs-email", null) ?: ""

    class Reply(val status: Int, val body: String) {
        val ok get() = status in 200..299
        fun obj(): JSONObject = try { JSONObject(body) } catch (e: Exception) { JSONObject() }
        fun error(): String {
            val o = obj()
            for (k in listOf("msg", "message", "error_description", "error")) if (o.optString(k).isNotEmpty()) return o.getString(k)
            return "The server said no ($status)"
        }
    }

    /** `again`: safe to send again if the connection drops half way (reading is; saving isn't). */
    fun call(method: String, path: String, body: String? = null, token: String? = null, headers: Map<String, String> = emptyMap(), again: Boolean = method == "GET"): Reply =
        try { Net.attempts(again) {
            val r = once(method, path, body, token, headers)
            // the server restarting or busy for a moment, on something safe to ask again
            if (again && r.status in 502..504) throw IOException(r.error())
            r
        } } catch (e: IOException) { throw Offline(e.message ?: "no connection") }

    private fun once(method: String, path: String, body: String?, token: String?, headers: Map<String, String>): Reply {
        val conn = URL("$url$path").openConnection() as HttpURLConnection
        try {
            conn.requestMethod = method
            conn.connectTimeout = 15_000
            conn.readTimeout = 30_000
            conn.setRequestProperty("apikey", key)
            conn.setRequestProperty("authorization", "Bearer ${token ?: key}")
            headers.forEach { (k, v) -> conn.setRequestProperty(k, v) }
            if (body != null) {
                conn.doOutput = true
                conn.setRequestProperty("content-type", "application/json")
                conn.outputStream.use { it.write(body.toByteArray()) }
            }
            val status = conn.responseCode
            val text = (if (status >= 400) conn.errorStream else conn.inputStream)?.bufferedReader()?.use { it.readText() } ?: ""
            return Reply(status, text)
        } finally { conn.disconnect() }
    }

    /** Emails you a 6-digit code (only for an account that exists). */
    fun sendCode(email: String) {
        val r = call("POST", "/auth/v1/otp", JSONObject().put("email", email).put("create_user", false).toString())
        if (!r.ok) throw Refused(if (r.status == 422 || r.error().lowercase().contains("signups not allowed")) "That email isn't set up for this app." else r.error())
    }

    private fun sessionOf(o: JSONObject, email: String): Session {
        val at = o.optString("access_token").ifEmpty { throw Refused("No sign-in came back") }
        val exp = o.optLong("expires_at").takeIf { it > 0 } ?: (System.currentTimeMillis() / 1000 + o.optLong("expires_in", 3600))
        val em = o.optJSONObject("user")?.optString("email")?.ifEmpty { null } ?: email
        return Session(at, o.optString("refresh_token"), exp, em)
    }

    /** Checks the code from the email and keeps the sign-in. */
    fun verify(c: Context, email: String, code: String): Session {
        val r = call("POST", "/auth/v1/verify", JSONObject().put("type", "email").put("email", email).put("token", code).toString())
        if (!r.ok) throw Refused(if (r.status == 401 || r.status == 403) "That code didn't work. Check it, or ask for a new one." else r.error())
        return sessionOf(r.obj(), email).also { keep(c, it) }
    }

    /** Your sign-in, renewed if it runs out within a minute (or if it's the one the server just turned down, `spent`). Null when you're signed out. */
    @Synchronized fun fresh(c: Context, spent: String? = null): Session? {
        val s = stored(c) ?: return null      // always the newest: the web pages may have renewed it
        if (s.accessToken != spent && s.expiresAt - System.currentTimeMillis() / 1000 > 60) return s
        val r = call("POST", "/auth/v1/token?grant_type=refresh_token", JSONObject().put("refresh_token", s.refreshToken).toString(), again = true)
        // a server hiccup isn't a refusal: only the sign-in service saying no ends the sign-in
        if (r.status >= 500 || r.status == 429) throw Offline(r.error())
        if (!r.ok) throw Refused(r.error())
        return sessionOf(r.obj(), s.email).also { keep(c, it) }
    }
}
