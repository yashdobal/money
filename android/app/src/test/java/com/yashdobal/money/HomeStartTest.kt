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
    @Test fun opensSignedOutWithoutCrashing() {
        val c = androidx.test.core.app.ApplicationProvider.getApplicationContext<Application>()
        Prefs.clearSignedIn(c)
        val ctl = Robolectric.buildActivity(HomeActivity::class.java).setup()
        repeat(5) { shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(400)) }
        val a = ctl.get()
        assertFalse("the home screen closed itself", a.isFinishing)
        val v = a.window.decorView
        val bmp = Bitmap.createBitmap(v.width.coerceAtLeast(1), v.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
        v.draw(Canvas(bmp))
        File("build/shots").mkdirs()
        FileOutputStream(File("build/shots/native-home-start.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        ctl.pause().stop().destroy()
    }
}
