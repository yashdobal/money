package com.yashdobal.money.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yashdobal.money.R

/*
 * Money's look on Android: "Warm paper" (DESIGN.md).
 *
 *  Palette   Paper #F5F1EA (page) · Sheet #FBF8F3 (panels) · Stone #E6DFD3 (1px lines, fills) · Ink #1C1A17 (text)
 *            · Moss #2F6B4F (the one accent: safe, paid, chosen) · Clay #C2502E (overdue, short) · Amber #9A6400 (soon)
 *            Dark: Night #15130F · Sheet #1E1B17 · Line #2F2B25 · Ink #F2EDE4 · Moss #86C4A0 · Clay #EE8C70 · Amber #E5B45F
 *  Type      Instrument Serif for the big figures and page titles; Plus Jakarta Sans for everything else (tabular
 *            figures for amounts). Instrument Serif has no ₹, so a big amount is a small Jakarta ₹ then serif digits.
 *  Layout    Editorial: the figure that matters sits on the page itself, not in a box; panels are 1px outlines with
 *            no drop shadows; 4/8 dp spacing; generous breathing room; primary actions in the bottom bar (thumb reach).
 *  Motion    Springs everywhere (no linear snaps): presses sink to 98 % and spring back with a tick of haptics; tabs
 *            slide towards the one you chose; a page's sections rise in once, staggered, on first open; figures roll.
 */

@Immutable
data class Palette(
    val page: Color, val sheet: Color, val fill: Color, val line: Color, val line2: Color,
    val ink: Color, val ink2: Color, val ink3: Color,
    val accent: Color, val accentInk: Color, val accentSoft: Color,
    val alert: Color, val alertSoft: Color, val warn: Color, val warnSoft: Color, val info: Color, val infoSoft: Color,
    val dark: Boolean,
)

val Light = Palette(
    page = Color(0xFFF5F1EA), sheet = Color(0xFFFBF8F3), fill = Color(0xFFEFE9DF), line = Color(0xFFE6DFD3), line2 = Color(0xFFD5CBBB),
    ink = Color(0xFF1C1A17), ink2 = Color(0xFF5F5950), ink3 = Color(0xFF908878),
    accent = Color(0xFF2F6B4F), accentInk = Color(0xFFFBF8F3), accentSoft = Color(0xFFDDE8DF),
    alert = Color(0xFFC2502E), alertSoft = Color(0xFFF6E2D9), warn = Color(0xFF9A6400), warnSoft = Color(0xFFF3E7CC),
    info = Color(0xFF55616B), infoSoft = Color(0xFFE6E6E0), dark = false,
)
val Dark = Palette(
    page = Color(0xFF15130F), sheet = Color(0xFF1E1B17), fill = Color(0xFF26231E), line = Color(0xFF2F2B25), line2 = Color(0xFF433E36),
    ink = Color(0xFFF2EDE4), ink2 = Color(0xFFB5AD9F), ink3 = Color(0xFF7F786C),
    accent = Color(0xFF86C4A0), accentInk = Color(0xFF10140F), accentSoft = Color(0xFF1C2B22),
    alert = Color(0xFFEE8C70), alertSoft = Color(0xFF3A221B), warn = Color(0xFFE5B45F), warnSoft = Color(0xFF332914),
    info = Color(0xFFAEB6BC), infoSoft = Color(0xFF24272A), dark = true,
)

/**
 * Colour themes (Settings → Appearance → Colour): the accent only, so the warm paper, the ink and the red and amber
 * warnings stay as they are. Each has a light and a dark tone (accent, what's written on it, its soft fill). "phone"
 * is Android's Material You colour, from the wallpaper (Android 12 and up; Moss before that).
 */
data class Tone(val accent: Color, val ink: Color, val soft: Color)
data class Accent(val key: String, val label: String, val light: Tone, val dark: Tone)
val Accents = listOf(
    Accent("moss", "Moss", Tone(Color(0xFF2F6B4F), Color(0xFFFBF8F3), Color(0xFFDDE8DF)), Tone(Color(0xFF86C4A0), Color(0xFF10140F), Color(0xFF1C2B22))),
    Accent("ink", "Ink", Tone(Color(0xFF1C1A17), Color(0xFFFBF8F3), Color(0xFFE6DFD3)), Tone(Color(0xFFF2EDE4), Color(0xFF15130F), Color(0xFF2F2B25))),
    Accent("indigo", "Indigo", Tone(Color(0xFF4B44C8), Color(0xFFFBF8F3), Color(0xFFE3E1F6)), Tone(Color(0xFFAAA5F2), Color(0xFF12112A), Color(0xFF25233F))),
    Accent("ocean", "Ocean", Tone(Color(0xFF1F5F8B), Color(0xFFFBF8F3), Color(0xFFDCE8F1)), Tone(Color(0xFF86BCE0), Color(0xFF0E1A24), Color(0xFF1A2833))),
    Accent("rose", "Rose", Tone(Color(0xFFA23E62), Color(0xFFFBF8F3), Color(0xFFF4DFE6)), Tone(Color(0xFFEE9BB8), Color(0xFF2A0F19), Color(0xFF36202A))),
    Accent("sand", "Sand", Tone(Color(0xFF8A5A2B), Color(0xFFFBF8F3), Color(0xFFEFE2D2)), Tone(Color(0xFFDDB088), Color(0xFF24180B), Color(0xFF33271B))),
)
/** Material You is there (Android 12+). */
@get:androidx.annotation.ChecksSdkIntAtLeast(api = 31)
val phoneColours: Boolean get() = android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S

val LocalPalette = staticCompositionLocalOf { Light }
val P: Palette @Composable get() = LocalPalette.current

val Serif = FontFamily(Font(R.font.instrument_serif, FontWeight.Normal))
@OptIn(androidx.compose.ui.text.ExperimentalTextApi::class)
private fun jakarta(w: Int) = Font(R.font.jakarta, FontWeight(w), variationSettings = FontVariation.Settings(FontVariation.weight(w)))
val Sans = FontFamily(jakarta(400), jakarta(500), jakarta(600), jakarta(700), jakarta(800))

/** The type scale. Amounts use tabular figures so they don't jiggle as they roll. */
object Type {
    val display = TextStyle(fontFamily = Serif, fontSize = 64.sp, lineHeight = 64.sp, letterSpacing = (-1.2).sp)
    val title = TextStyle(fontFamily = Serif, fontSize = 34.sp, lineHeight = 38.sp, letterSpacing = (-0.4).sp)
    val figure = TextStyle(fontFamily = Serif, fontSize = 28.sp, lineHeight = 32.sp)
    val heading = TextStyle(fontFamily = Sans, fontWeight = FontWeight(650), fontSize = 17.sp, lineHeight = 22.sp, letterSpacing = (-0.2).sp)
    val body = TextStyle(fontFamily = Sans, fontWeight = FontWeight(500), fontSize = 15.sp, lineHeight = 21.sp, letterSpacing = (-0.1).sp)
    val bodyStrong = body.copy(fontWeight = FontWeight(650))
    val small = TextStyle(fontFamily = Sans, fontWeight = FontWeight(500), fontSize = 13.sp, lineHeight = 18.sp)
    val eyebrow = TextStyle(fontFamily = Sans, fontWeight = FontWeight(650), fontSize = 12.sp, lineHeight = 16.sp, letterSpacing = 0.6.sp)
    val amount = TextStyle(fontFamily = Sans, fontWeight = FontWeight(650), fontSize = 15.sp, lineHeight = 21.sp, fontFeatureSettings = "tnum")
    val input = TextStyle(fontFamily = Sans, fontWeight = FontWeight(550), fontSize = 18.sp, lineHeight = 24.sp)   // ≥16sp: no zoom
}

/** Spacing in 4 dp steps. */
object S { val xs = 4.dp; val s = 8.dp; val m = 12.dp; val l = 16.dp; val xl = 24.dp; val xxl = 32.dp; val page = 20.dp }

/** The springs: a press, a move (tabs, sheets) and a number rolling. */
object Springs {
    fun <T> press() = spring<T>(dampingRatio = 0.6f, stiffness = 900f)
    fun <T> move() = spring<T>(dampingRatio = 0.86f, stiffness = Spring.StiffnessMediumLow)
    fun <T> roll() = spring<T>(dampingRatio = 1f, stiffness = 120f)
}

/** The wallpaper's colour as a tone (ask phoneColours first). */
@androidx.annotation.RequiresApi(31)
@Composable
fun phoneTone(dark: Boolean): Tone {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val m = if (dark) androidx.compose.material3.dynamicDarkColorScheme(ctx) else androidx.compose.material3.dynamicLightColorScheme(ctx)
    return Tone(m.primary, m.onPrimary, m.primaryContainer.copy(alpha = if (dark) 0.55f else 0.7f))
}

@Composable
fun MoneyTheme(dark: Boolean = isSystemInDarkTheme(), accent: String = "moss", content: @Composable () -> Unit) {
    val base = if (dark) Dark else Light
    val tone = if (accent == "phone" && phoneColours) phoneTone(dark)
        else (Accents.firstOrNull { it.key == accent } ?: Accents[0]).let { if (dark) it.dark else it.light }
    val p = base.copy(accent = tone.accent, accentInk = tone.ink, accentSoft = tone.soft)
    val scheme = if (dark) darkColorScheme(primary = p.accent, onPrimary = p.accentInk, background = p.page, surface = p.sheet,
        onSurface = p.ink, onBackground = p.ink, outline = p.line, error = p.alert, surfaceContainerLow = p.sheet, surfaceContainer = p.sheet)
    else lightColorScheme(primary = p.accent, onPrimary = p.accentInk, background = p.page, surface = p.sheet,
        onSurface = p.ink, onBackground = p.ink, outline = p.line, error = p.alert, surfaceContainerLow = p.sheet, surfaceContainer = p.sheet)
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
