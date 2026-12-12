package com.yashdobal.money.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/* ---------------- categories: a colour and an icon each ---------------- */

/**
 * Each category's colour, warmed to sit on paper (earthy rather than neon). On the dark page they're lifted a little
 * so they still read. Money in is the accent green.
 */
fun catHue(p: Palette, c: String): Color {
    val base = when (c) {
        "Food & dining" -> 0xFFD98B3A; "Groceries" -> 0xFF5E8C4A; "Travel" -> 0xFF4A78A8; "Shopping" -> 0xFFC0607A
        "Bills & subscriptions" -> 0xFFB5523B; "Entertainment" -> 0xFF7D62A8; "Health" -> 0xFF3E9A85
        "Transfers to people" -> 0xFFD0703C; "Investments" -> 0xFF3C8AA0; "Cash & transfers" -> 0xFF8C8579
        "Card payment" -> 0xFF5A6FB8; "Moved to goals" -> 0xFF6A6AB0; "Planned payment" -> 0xFFB98A2E
        "Money in", "Refunds", "Paid back", "Salary", "Other income" -> return p.accent
        else -> 0xFFA39C8E
    }
    val col = Color(base)
    return if (p.dark) lerp(col, Color.White, 0.18f) else col
}
/** The icon a category is drawn with (the website's, IconPaths.kt). */
fun catIcon(c: String): String = when (c) { "Salary" -> "salary"; "Other income" -> "Money in"; else -> if (ICON_PATHS.containsKey(c)) c else "Other" }

/** A category's round icon: its colour on a soft wash of it. */
@Composable
fun CatIcon(cat: String, size: Dp = 36.dp) {
    val p = P
    val hue = catHue(p, cat)
    Box(Modifier.size(size).clip(CircleShape).background(hue.copy(alpha = if (p.dark) 0.22f else 0.14f)), contentAlignment = Alignment.Center) {
        Icon(catIcon(cat), size = size * 0.53f, color = hue)
    }
}

/* ---------------- choices ---------------- */

data class Opt(val key: String, val label: String, val cat: String? = null)

/** A chip: a pill you tap. Ink when chosen, paper with a 1px line when not; the colour eases between. */
@Composable
fun Chip(label: String, on: Boolean, cat: String? = null, small: Boolean = false, onClick: () -> Unit) {
    val p = P
    val bg by animateColorAsState(if (on) p.ink else p.sheet, Springs.move(), label = "chip")
    val fg by animateColorAsState(if (on) p.page else p.ink, Springs.move(), label = "chipInk")
    val shape = RoundedCornerShape(50)
    Row(
        Modifier.height(if (small) 36.dp else 40.dp).clip(shape).background(bg).border(1.dp, if (on) p.ink else p.line2, shape)
            .pressable(role = Role.RadioButton, onClick = onClick).padding(start = if (cat != null) 6.dp else 14.dp, end = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (cat != null) {
            val hue = catHue(p, cat)
            Box(Modifier.size(28.dp).clip(CircleShape).background(if (on) p.page.copy(alpha = 0.16f) else hue.copy(alpha = 0.14f)), contentAlignment = Alignment.Center) {
                Icon(catIcon(cat), size = 16.dp, color = if (on) p.page else hue)
            }
            Spacer(Modifier.width(6.dp))
        }
        Text(label, style = if (small) Type.small.copy(fontWeight = Type.bodyStrong.fontWeight) else Type.body, color = fg, maxLines = 1)
    }
}

/** Chips that wrap onto more lines. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Chips(options: List<Opt>, value: String, onPick: (String) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(S.s), verticalArrangement = Arrangement.spacedBy(S.s)) {
        options.forEach { o -> Chip(o.label, o.key == value, o.cat) { onPick(o.key) } }
    }
}

/** Chips in one line that scrolls sideways (the months). */
@Composable
fun ChipLine(options: List<Opt>, value: String, modifier: Modifier = Modifier, onPick: (String) -> Unit) {
    Row(modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = S.page), horizontalArrangement = Arrangement.spacedBy(S.s)) {
        options.forEach { o -> Chip(o.label, o.key == value, small = true) { onPick(o.key) } }
    }
}

/** Two or three choices side by side; the highlight slides to the one you pick. */
@Composable
fun Seg(options: List<Opt>, value: String, onPick: (String) -> Unit) {
    val p = P
    val shape = RoundedCornerShape(14.dp)
    val i = options.indexOfFirst { it.key == value }.coerceAtLeast(0)
    BoxWithConstraints(Modifier.fillMaxWidth().height(48.dp).clip(shape).background(p.fill).padding(4.dp)) {
        val w = maxWidth / options.size
        val x by animateDpAsState(w * i, Springs.move(), label = "seg")
        Box(Modifier.offset(x = x).width(w).fillMaxHeight().clip(RoundedCornerShape(11.dp)).background(p.sheet).border(1.dp, p.line, RoundedCornerShape(11.dp)))
        Row(Modifier.fillMaxWidth().fillMaxHeight()) {
            options.forEach { o ->
                Box(Modifier.weight(1f).fillMaxHeight().pressable(role = Role.Tab) { onPick(o.key) }, contentAlignment = Alignment.Center) {
                    Text(o.label, style = Type.bodyStrong, color = if (o.key == value) p.ink else p.ink2)
                }
            }
        }
    }
}
