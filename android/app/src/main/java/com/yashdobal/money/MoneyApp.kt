package com.yashdobal.money

import android.app.Application

class MoneyApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Crash.install(this)           // first: a crash anywhere after this is kept for the next start (Crash.kt)
        Notifier.createChannels(this)
        Alerts.schedule(this)         // KEEP: runs on every start without disturbing a job that's already waiting
    }
}
