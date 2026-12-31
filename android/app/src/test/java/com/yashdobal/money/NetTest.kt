package com.yashdobal.money

import com.yashdobal.money.core.Net
import com.yashdobal.money.core.Store
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.IOException
import java.net.UnknownHostException

/** When the app tries again, what it says meanwhile, and how old the email check may get. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class NetTest {
    private fun tries(again: Boolean, e: IOException, failFirst: Int): Pair<Int, Boolean> {
        var n = 0
        val ok = runCatching { Net.attempts(again, now = { 0L }, sleep = {}) { n++; if (n <= failFirst) throw e; "ok" } }.isSuccess
        return n to ok
    }

    @Test fun aDroppedRequestIsTriedAgain() {
        assertEquals(3 to true, tries(true, IOException("unexpected end of stream"), 2))
        assertEquals("three tries, then it gives up", 3 to false, tries(true, IOException("x"), 9))
    }

    @Test fun aSaveThatMayHaveArrivedIsNeverSentTwice() {
        assertEquals(1 to false, tries(false, IOException("unexpected end of stream"), 1))
        assertEquals("never left the phone: safe", 2 to true, tries(false, UnknownHostException("x"), 1))
    }

    @Test fun aLongWaitIsNotRepeated() {
        var t = 0L; var n = 0
        runCatching { Net.attempts(true, now = { t }, sleep = {}) { n++; t += 15_000; throw IOException("timeout") } }
        assertEquals(1, n)
    }

    @Test fun saysWhatIsWrong() {
        assertEquals("No internet · showing your last figures", Net.trouble(false, 1, true))
        assertEquals("Reconnecting…", Net.trouble(true, 1, true))
        assertEquals("Couldn't reach your account · trying again", Net.trouble(true, 2, true))
        assertTrue((1..5).map { Net.retryAfter(it) }.zipWithNext().all { (a, b) -> a < b })
    }

    @Test fun howOldTheEmailCheckIs() {
        val m = 60_000L
        assertEquals("Emails checked just now" to "", Net.checkedLine(0, m))
        assertEquals("Emails checked 59 min ago" to "", Net.checkedLine(0, 59 * m))
        assertEquals("Emails checked 1 hour ago" to "", Net.checkedLine(0, 61 * m))
        assertEquals("Emails checked 5 hours ago" to "warn", Net.checkedLine(0, 301 * m))
        assertTrue(!Net.checkIsLate(0, 70 * m) && Net.checkIsLate(0, 80 * m))
    }

    @Test fun readsTheRows() {
        val (at, ids) = Store.facts("""{"tx":[{"source_ref":"a","deleted_at":null},{"source_ref":"b","deleted_at":"2026-12-01"}],"lastSync":"2026-12-31T08:00:00.5+00:00"}""")
        assertEquals(setOf("a"), ids)
        assertEquals(java.time.Instant.parse("2026-12-31T08:00:00.500Z").toEpochMilli(), at)
        assertEquals(null, Store.facts("""{"tx":[],"lastSync":null}""").first)
    }
}
