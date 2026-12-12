package com.yashdobal.money

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.os.Build
import java.io.File

/**
 * If the app crashes, what went wrong is written to a file on the phone (no amounts or account details: only where in
 * the code it failed). The next time the app opens, it shows it with a Share button, so it can be sent to be fixed.
 */
object Crash {
    private fun file(c: Context) = File(c.filesDir, "last-crash.txt")

    fun install(c: Context) {
        val app = c.applicationContext
        val before = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            runCatching {
                file(app).writeText(buildString {
                    append("Money ${BuildConfig.VERSION_NAME} · Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}) · ${Build.MANUFACTURER} ${Build.MODEL} · ")
                    append("${Build.SUPPORTED_ABIS.joinToString()}\nThread: ${t.name}\n\n")
                    append(e.stackTraceToString().take(12_000))
                })
            }
            before?.uncaughtException(t, e)
        }
    }

    /** Shows the last crash once (then forgets it). */
    fun showIfAny(a: Activity) {
        val f = file(a)
        val text = f.takeIf { it.exists() }?.readText() ?: return
        f.delete()
        AlertDialog.Builder(a)
            .setTitle("Money closed unexpectedly last time")
            .setMessage("Share this note so it can be fixed. It says only where in the app it went wrong, nothing about your money.\n\n" + text.take(1500))
            .setPositiveButton("Share") { _, _ ->
                a.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain")
                    .putExtra(Intent.EXTRA_SUBJECT, "Money app crash").putExtra(Intent.EXTRA_TEXT, text), "Share the crash note"))
            }
            .setNegativeButton("Close", null)
            .show()
    }
}
