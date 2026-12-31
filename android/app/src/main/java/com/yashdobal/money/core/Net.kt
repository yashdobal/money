package com.yashdobal.money.core

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import java.io.IOException
import java.net.ConnectException
import java.net.NoRouteToHostException
import java.net.UnknownHostException

/**
 * One dropped request isn't "offline": a phone just unlocked, or changing from Wi-Fi to mobile data, loses its first
 * request or two. So a request is tried up to three times before the app says anything.
 */
object Net {
    private val WAITS = longArrayOf(700, 2_000)
    /** Past this, trying again only keeps you waiting (each try can already take 15 seconds to give up). */
    private const val ENOUGH_MS = 12_000L

    /** It never reached the server, so sending it again can't do anything twice. */
    fun neverSent(e: IOException) = e is UnknownHostException || e is ConnectException || e is NoRouteToHostException

    /**
     * Runs `block`, trying again when the connection drops. `again`: the request is safe to repeat even if the server
     * may have had it (reading, not saving: a payment sent twice would be added twice).
     */
    fun <T> attempts(again: Boolean, now: () -> Long = System::currentTimeMillis, sleep: (Long) -> Unit = { Thread.sleep(it) }, block: () -> T): T {
        val start = now()
        var n = 0
        while (true) {
            try { return block() }
            catch (e: IOException) {
                if (n >= WAITS.size || !(again || neverSent(e)) || now() - start > ENOUGH_MS) throw e
                sleep(WAITS[n++])
            }
        }
    }

    /** Whether the phone itself has a connection. */
    fun phoneOnline(c: Context): Boolean = runCatching {
        val cm = c.getSystemService(ConnectivityManager::class.java)
        cm.getNetworkCapabilities(cm.activeNetwork)?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
    }.getOrDefault(true)

    /** The line under the title when your account couldn't be reached: whose fault it is, and what happens next. */
    fun trouble(phoneOnline: Boolean, misses: Int, haveFigures: Boolean): String = when {
        !phoneOnline -> if (haveFigures) "No internet · showing your last figures" else "No internet"
        misses <= 1 -> "Reconnecting…"
        else -> "Couldn't reach your account · trying again"
    }

    /** How long to wait before the next try by itself: quickly at first, then every minute. */
    fun retryAfter(misses: Int): Long = longArrayOf(3_000, 8_000, 20_000, 45_000).getOrElse(misses - 1) { 60_000 }

    /** "Emails checked 12 min ago", and its tone: a warning once two hourly checks have been missed. */
    fun checkedLine(checkedAt: Long, now: Long): Pair<String, String> {
        val min = ((now - checkedAt) / 60_000).coerceAtLeast(0)
        val ago = when {
            min < 2 -> "just now"
            min < 60 -> "$min min ago"
            min < 48 * 60 -> (min / 60).let { if (it == 1L) "1 hour ago" else "$it hours ago" }
            else -> "${min / (24 * 60)} days ago"
        }
        return "Emails checked $ago" to if (min >= 130) "warn" else ""
    }
    /** The hourly check is late: the app asks for one itself. */
    fun checkIsLate(checkedAt: Long, now: Long) = now - checkedAt > 75 * 60_000
}
