package com.yashdobal.money.core

import android.content.Context
import com.yashdobal.money.BuildConfig
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URLEncoder

/**
 * Your rows: read from Supabase (the same tables and columns as rust/app/src/api.rs load()), and kept in a file on the
 * phone so the app opens on your last figures at once, even offline, while the latest loads. The file is the app's
 * own (no other app can read it) and is never backed up (xml/data_rules.xml, allowBackup=false).
 */
object Store {
    private fun file(c: Context) = File(c.filesDir, "rows.json")

    /** The rows kept from last time, or null. */
    fun cached(c: Context): String? = file(c).takeIf { it.exists() }?.readText()
    fun forget(c: Context) { file(c).delete() }

    private fun table(s: Session, name: String, select: String, order: String?): JSONArray {
        val out = JSONArray()
        var from = 0
        while (true) {
            var q = "/rest/v1/$name?select=${URLEncoder.encode(select, "UTF-8")}&limit=1000&offset=$from"
            if (order != null) q += "&order=$order.asc.nullslast"
            val r = Supabase.call("GET", q, token = s.accessToken)
            if (r.status == 401) throw TokenSpent()
            if (!r.ok) throw Offline("$name: ${r.error()}")
            val rows = JSONArray(r.body)
            for (i in 0 until rows.length()) out.put(rows.get(i))
            if (rows.length() < 1000) return out
            from += 1000
        }
    }
    private fun maybe(s: Session, path: String): JSONArray? {
        val r = Supabase.call("GET", "/rest/v1/$path", token = s.accessToken)
        return if (r.ok) JSONArray(r.body) else null
    }

    /** When the collector last read your emails and saved them (epoch ms), or null. */
    fun lastSync(s: Session): Long? = maybe(s, LAST_SYNC)?.optJSONObject(0)?.optString("received_at")?.let(::ms)
    /** When the collector last picked up a "check now" from the app (epoch ms), or 0. */
    fun pickedUp(s: Session): Long = maybe(s, "settings?select=value&key=eq.refresh")?.optJSONObject(0)?.optJSONObject("value")?.optLong("handledAt") ?: 0
    private const val LAST_SYNC = "ingest_log?select=received_at&kind=eq.sync&result=eq.saved&order=received_at.desc&limit=1"
    private fun ms(t: String): Long? = runCatching { java.time.OffsetDateTime.parse(t).toInstant().toEpochMilli() }.getOrNull()

    /** From loaded rows: when emails were last checked, and which payments are there (to count the new ones). */
    fun facts(rows: String): Pair<Long?, Set<String>> {
        val o = JSONObject(rows)
        val tx = o.optJSONArray("tx") ?: JSONArray()
        val ids = (0 until tx.length()).mapNotNull { i -> tx.optJSONObject(i)?.takeIf { it.isNull("deleted_at") }?.optString("source_ref") }.toSet()
        return (if (o.isNull("lastSync")) null else ms(o.optString("lastSync"))) to ids
    }

    /** Everything the app shows, from your account; kept on the phone for next time. */
    fun load(c: Context, s: Session): String =
        try { loadWith(c, s) }
        catch (e: TokenSpent) {
            val n = Supabase.fresh(c, spent = s.accessToken) ?: throw Refused("signed out")
            try { loadWith(c, n) } catch (e: TokenSpent) { throw Offline("the sign-in wasn't accepted yet") }
        }

    private fun loadWith(c: Context, s: Session): String {
        val rows = JSONObject()
            .put("tx", table(s, "transactions", "source_ref,occurred_at,amount,direction,description,counted,snippet,sheet_row,deleted_at,accounts(kind,aliases),categories(name)", "sheet_row"))
            .put("emails", table(s, "card_emails", "message_id,received_at,kind,amount,minimum_due,due_date,statement_date,sender,sheet_row,deleted_at,accounts(last4,issuer)", "sheet_row"))
            .put("pays", table(s, "card_payments", "source_ref,account_label,paid_on,amount,matched_by,sheet_row,deleted_at", "sheet_row"))
            .put("goals", table(s, "goals", "id,name,target,start_amount,target_date,priority,deleted_at", "created_at"))
            .put("contribs", table(s, "goal_contributions", "id,goal_id,amount,on_date,deleted_at", "on_date"))
            .put("rules", table(s, "rules", "pattern,deleted_at,categories(name)", "priority"))
            .put("settings", table(s, "settings", "key,value", null))
        val log = maybe(s, LAST_SYNC)
        rows.put("lastSync", log?.optJSONObject(0)?.optString("received_at")?.ifEmpty { null } ?: JSONObject.NULL)
        // your notes and payee rules (their own tables; until they exist, the saved settings hold them)
        val rules = maybe(s, "payee_rules?select=pattern,category")
        val notes = maybe(s, "txn_notes?select=txn_ref,category,for_someone_else,paid_back,note")
        rows.put("editRows", if (rules != null && notes != null) JSONObject().put("rules", rules).put("notes", notes) else JSONObject.NULL)
        val text = rows.toString()
        val tmp = File(c.filesDir, "rows.json.tmp")
        tmp.writeText(text)
        tmp.renameTo(file(c))
        return text
    }

    /** The demo build: the made-up data the web build carries (dist/demo.json), as if it were 8 Dec 2026. */
    const val DEMO_AT = 1796704200000L      // 2026-12-08 10:00 India time
    fun demo(c: Context): String = c.assets.open("web/demo.json").bufferedReader().use { it.readText() }
    val isDemo get() = BuildConfig.DEMO
}
