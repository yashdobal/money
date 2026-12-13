package com.yashdobal.money.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.json.JSONArray
import org.json.JSONObject

/* ---------------- reading the engine's JSON ---------------- */

/** A string field; "" when it's missing or null. */
fun JSONObject.str(k: String): String = if (!has(k) || isNull(k)) "" else optString(k)
/** A string field, or null when it's missing or null. */
fun JSONObject.strOrNull(k: String): String? = if (!has(k) || isNull(k)) null else optString(k)
/** The objects in an array (none when it's missing). */
fun JSONObject.objs(k: String): List<JSONObject> = optJSONArray(k).let { a -> if (a == null) emptyList() else (0 until a.length()).mapNotNull { a.optJSONObject(it) } }
fun JSONObject.strs(k: String): List<String> = optJSONArray(k).let { a -> if (a == null) emptyList() else (0 until a.length()).map { a.optString(it) } }
/** The engine's [{value, label}] choices. */
fun JSONObject.opts(k: String): List<Opt> = objs(k).map { Opt(it.str("value"), it.str("label")) }
fun JSONArray.objList(): List<JSONObject> = (0 until length()).mapNotNull { optJSONObject(it) }

/* ---------------- small pieces ---------------- */

/** A short line of explanation in the soft ink; "warn" and "alert" get a tinted box. */
@Composable
fun Note(text: String, tone: String = "", modifier: Modifier = Modifier) {
    val p = P
    if (text.isEmpty()) return
    if (tone == "warn" || tone == "alert") {
        Text(text, style = Type.small, color = toneColor(p, tone),
            modifier = modifier.fillMaxWidth().padding(vertical = S.xs).clip(RoundedCornerShape(12.dp)).background(toneSoft(p, tone)).padding(S.m))
    } else Text(text, style = Type.small, color = p.ink3, modifier = modifier.padding(vertical = S.xs, horizontal = 2.dp))
}

/** A small pill of text (a badge). */
@Composable
fun Tag(text: String, tone: String = "") {
    val p = P
    if (text.isEmpty()) return
    Box(Modifier.clip(RoundedCornerShape(50)).background(toneSoft(p, tone)).padding(horizontal = 8.dp, vertical = 2.dp)) {
        Text(text, style = Type.small.copy(fontWeight = FontWeight(650), fontSize = Type.eyebrow.fontSize), color = if (tone.isEmpty()) p.ink2 else toneColor(p, tone), maxLines = 1)
    }
}

/** A bar that grows to `frac` once, in `color`, on a soft track. */
@Composable
fun Bar(frac: Float, color: Color, key: String, height: Dp = 8.dp) {
    val p = P
    val a = remember { Animatable(0f) }
    LaunchedEffect(key, frac) { a.animateTo(frac.coerceIn(0f, 1f), Springs.move()) }
    Box(Modifier.fillMaxWidth().height(height).clip(RoundedCornerShape(50)).background(p.fill)) {
        if (a.value > 0.001f) Box(Modifier.fillMaxWidth(a.value).fillMaxHeight().clip(RoundedCornerShape(50)).background(color))
    }
}

/** A key and its value on one line, with an optional line under it (the card sheets' facts). */
@Composable
fun KeyValue(k: String, v: String, d: String = "") {
    val p = P
    Column(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = S.m)) {
        Row(verticalAlignment = Alignment.Top) {
            Text(k, style = Type.small, color = p.ink2, modifier = Modifier.weight(0.42f))
            Spacer(Modifier.width(S.m))
            Text(v, style = Type.small.copy(fontWeight = FontWeight(650)), color = p.ink, modifier = Modifier.weight(0.58f))
        }
        if (d.isNotEmpty()) Text(d, style = Type.small, color = p.ink3, modifier = Modifier.padding(start = 0.dp, top = 2.dp))
    }
}
@Composable
fun KeyValues(list: List<JSONObject>) {
    if (list.isEmpty()) return
    Panel(null) { list.forEachIndexed { i, x -> if (i > 0) Divider(); KeyValue(x.str("k"), x.str("v"), x.str("d")) } }
}

/** A switch in the app's colours. */
@Composable
fun Toggle(on: Boolean, label: String, onChange: (Boolean) -> Unit) {
    val p = P
    Switch(on, onChange, modifier = Modifier.semantics { contentDescription = label },
        colors = SwitchDefaults.colors(checkedThumbColor = p.accentInk, checkedTrackColor = p.accent, uncheckedThumbColor = p.ink3,
            uncheckedTrackColor = p.fill, uncheckedBorderColor = p.line2, checkedBorderColor = p.accent))
}

/** A setting's line with a switch: a tap anywhere on the line flips it, not only on the switch. */
@Composable
fun ToggleRow(icon: String, title: String, detail: String = "", on: Boolean, label: String = title, onChange: (Boolean) -> Unit) {
    SetRow(icon, title, detail, right = { Toggle(on, label, onChange) }, onClick = { onChange(!on) })
}

/** A setting's line: an icon, its title and a line under it, then a switch or a chevron. */
@Composable
fun SetRow(icon: String, title: String, detail: String = "", danger: Boolean = false, right: (@Composable () -> Unit)? = null,
           below: (@Composable () -> Unit)? = null, onClick: (() -> Unit)? = null) {
    val p = P
    Column((if (onClick != null) Modifier.pressable(onClick = onClick) else Modifier).fillMaxWidth().padding(horizontal = S.l, vertical = 14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, size = 21.dp, color = if (danger) p.alert else p.ink2)
            Spacer(Modifier.width(S.m))
            Column(Modifier.weight(1f)) {
                Text(title, style = Type.body, color = if (danger) p.alert else p.ink)
                if (detail.isNotEmpty()) Text(detail, style = Type.small, color = p.ink3)
            }
            if (right != null) { Spacer(Modifier.width(S.s)); right() }
            else if (onClick != null) { Spacer(Modifier.width(S.s)); Icon("chev", size = 16.dp, color = p.ink3) }
        }
        if (below != null) { Spacer(Modifier.height(S.m)); below() }
    }
}

/** − value + for a small whole number. */
@Composable
fun Stepper(label: String, value: Int, min: Int, max: Int, onChange: (Int) -> Unit) {
    val p = P
    Row(Modifier.fillMaxWidth().padding(horizontal = S.l, vertical = S.s), verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = Type.body, color = p.ink, modifier = Modifier.weight(1f))
        StepButton("−", "Fewer ${label.lowercase()}", value > min) { onChange(value - 1) }
        Text("$value", style = Type.amount, color = p.ink, modifier = Modifier.width(40.dp).semantics { contentDescription = "$label: $value" },
            textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        StepButton("+", "More ${label.lowercase()}", value < max) { onChange(value + 1) }
    }
}
@Composable
private fun StepButton(t: String, desc: String, enabled: Boolean, onClick: () -> Unit) {
    val p = P
    Box(Modifier.size(40.dp).clip(CircleShape).border(1.dp, p.line2, CircleShape).pressable(enabled = enabled, onClick = onClick).semantics { contentDescription = desc },
        contentAlignment = Alignment.Center) { Text(t, style = Type.heading, color = if (enabled) p.ink else p.line2) }
}

/** A labelled box to type into: a number (`numeric`) or words. */
@Composable
fun InputField(label: String, value: String, hint: String = "", numeric: Boolean = false, bad: Boolean = false, onChange: (String) -> Unit) {
    val p = P
    val shape = RoundedCornerShape(14.dp)
    Column(Modifier.fillMaxWidth().padding(top = S.m)) {
        Label(label)
        Box(Modifier.fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, if (bad) p.alert else p.line2, shape).padding(horizontal = S.l, vertical = 14.dp)) {
            if (value.isEmpty() && hint.isNotEmpty()) Text(hint, style = Type.input, color = p.ink3, maxLines = 1, overflow = TextOverflow.Ellipsis)
            BasicTextField(value, { onChange(if (numeric) it.filter { c -> c.isDigit() || c == '.' }.take(12) else it.take(80)) }, singleLine = true,
                textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
                keyboardOptions = KeyboardOptions(keyboardType = if (numeric) KeyboardType.Decimal else KeyboardType.Text),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = label })
        }
    }
}

/** A date (any day, future ones too): tap to pick from a calendar. `day` is yyyy-mm-dd or "". */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateField(label: String, day: String, hint: String = "Pick a date", onDay: (String) -> Unit) {
    val p = P
    var picking by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(14.dp)
    Column(Modifier.fillMaxWidth().padding(top = S.m)) {
        Label(label)
        Row(Modifier.fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, p.line2, shape).pressable { picking = true }.padding(horizontal = S.l, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Text(if (day.isEmpty()) hint else niceDay(day), style = Type.input, color = if (day.isEmpty()) p.ink3 else p.ink, modifier = Modifier.weight(1f))
            Icon("calendar", size = 20.dp, color = p.ink2)
        }
    }
    if (picking) {
        val state = rememberDatePickerState(initialSelectedDateMillis = if (day.isEmpty()) System.currentTimeMillis() else utc(day))
        DatePickerDialog(onDismissRequest = { picking = false },
            confirmButton = { TextButton({ state.selectedDateMillis?.let { onDay(iso(it)) }; picking = false }) { Text("Use this day", style = Type.bodyStrong, color = p.accent) } },
            dismissButton = { TextButton({ picking = false }) { Text("Cancel", style = Type.bodyStrong, color = p.ink2) } }) {
            DatePicker(state, showModeToggle = false)
        }
    }
}

/** A button that reads as a link (quiet, accent ink). */
@Composable
fun LinkButton(label: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(modifier.height(44.dp).clip(RoundedCornerShape(12.dp)).pressable(onClick = onClick).padding(horizontal = S.s), contentAlignment = Alignment.CenterStart) {
        Text(label, style = Type.bodyStrong, color = P.accent)
    }
}

/** A sheet's body: a big title, then what's in it, scrolling, clear of the keyboard. */
@Composable
fun SheetBody(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = S.page).padding(bottom = S.xxl),
        verticalArrangement = Arrangement.spacedBy(0.dp)) {
        Text(title, style = Type.title, color = P.ink)
        Spacer(Modifier.height(S.s))
        content()
    }
}

/** A sheet's sub-heading. */
@Composable
fun SubHead(text: String) { Text(text, style = Type.heading, color = P.ink, modifier = Modifier.padding(top = S.xl, bottom = S.s, start = 2.dp)) }

/** A letter in a colour of its own (a subscription's payee). */
private val HUES = listOf(0xFFC2502E, 0xFF4A78A8, 0xFF5E8C4A, 0xFF7D62A8, 0xFFB98A2E, 0xFF3C8AA0, 0xFFC0607A, 0xFF5A6FB8)
@Composable
fun LetterIcon(letter: String, hue: Int, size: Dp = 36.dp) {
    val p = P
    val c = Color(HUES[hue.mod(HUES.size)]).let { if (p.dark) androidx.compose.ui.graphics.lerp(it, Color.White, 0.18f) else it }
    Box(Modifier.size(size).clip(CircleShape).background(c.copy(alpha = if (p.dark) 0.24f else 0.15f)), contentAlignment = Alignment.Center) {
        Text(letter, style = Type.bodyStrong.copy(fontSize = (size.value * 0.42f).let { androidx.compose.ui.unit.TextUnit(it, androidx.compose.ui.unit.TextUnitType.Sp) }), color = c)
    }
}

/** A busy spinner where a sheet's figures will be. */
@Composable
fun Loading() {
    Box(Modifier.fillMaxWidth().height(320.dp), contentAlignment = Alignment.Center) {
        androidx.compose.material3.CircularProgressIndicator(color = P.accent, strokeWidth = 2.dp)
    }
}
