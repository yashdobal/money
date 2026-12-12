package com.yashdobal.money

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import com.yashdobal.money.ui.HomeActivity
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileOutputStream
import android.os.Looper

/** Opening the app as the launcher does (HomeActivity, signed out): it must start, show sign-in, and not crash. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], qualifiers = "w411dp-h891dp-xxhdpi", application = Application::class)
class HomeStartTest {
    @Test fun opensSignedOutWithoutCrashing() = open("native-home-start", locked = false)

    /** A phone with a screen lock: the app opens on the lock screen (this crashed in build 147). */
    @Test fun opensLockedWithoutCrashing() = open("native-home-locked", locked = true)

    private fun open(name: String, locked: Boolean) {
        val c = androidx.test.core.app.ApplicationProvider.getApplicationContext<Application>()
        Prefs.clearSignedIn(c)
        Prefs.setLockOn(c, true)
        shadowOf(c.getSystemService(android.app.KeyguardManager::class.java)).setIsDeviceSecure(locked)
        val ctl = Robolectric.buildActivity(HomeActivity::class.java).setup()
        repeat(5) { shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(400)) }
        val a = ctl.get()
        assertFalse("the home screen closed itself", a.isFinishing)
        org.junit.Assert.assertEquals("locked on opening", locked, a.lock.locked)
        val v = a.window.decorView
        val bmp = Bitmap.createBitmap(v.width.coerceAtLeast(1), v.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
        v.draw(Canvas(bmp))
        File("build/shots").mkdirs()
        FileOutputStream(File("build/shots/$name.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        ctl.pause().stop().destroy()
    }
}
