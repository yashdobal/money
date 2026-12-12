package com.yashdobal.money.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

/** Signing in with a 6-digit code sent to your email (the same accounts as the website). */
@Composable
fun SignInScreen(m: MoneyModel) {
    val p = P
    Column(Modifier.fillMaxSize().background(p.page).safeDrawingPadding().imePadding().padding(horizontal = S.page), verticalArrangement = Arrangement.Bottom) {
        Text("Money", style = Type.display, color = p.ink)
        Spacer(Modifier.height(S.s))
        Text("What's safe to spend, your card bills and your plan, in one place.", style = Type.body, color = p.ink2)
        Spacer(Modifier.height(S.xxl))
        AnimatedContent(m.codeSent, transitionSpec = {
            (slideInHorizontally(Springs.move()) { if (targetState) it / 3 else -it / 3 } + fadeIn()) togetherWith
                (slideOutHorizontally(Springs.move()) { if (targetState) -it / 3 else it / 3 } + fadeOut())
        }, label = "signin") { sent ->
            Column {
                if (!sent) {
                    Field(m.email, m::editEmail, "Your email", KeyboardType.Email, ImeAction.Send) { m.sendCode() }
                    Spacer(Modifier.height(S.m))
                    Primary("Email me a code", m.busy) { m.sendCode() }
                } else {
                    var code by rememberSaveable { mutableStateOf("") }
                    Text("We sent a 6-digit code to ${m.email}.", style = Type.body, color = p.ink2)
                    Spacer(Modifier.height(S.m))
                    Field(code, { v -> code = v.filter { it.isDigit() }.take(6); if (code.length == 6) m.verify(code) }, "6-digit code", KeyboardType.NumberPassword, ImeAction.Done) { m.verify(code) }
                    Spacer(Modifier.height(S.m))
                    Primary("Sign in", m.busy, enabled = code.length == 6) { m.verify(code) }
                    Spacer(Modifier.height(S.s))
                    Text("Use a different email", style = Type.bodyStrong, color = p.accent, modifier = Modifier.pressable { m.changeEmail() }.padding(vertical = S.m))
                }
            }
        }
        m.signInError?.let { Spacer(Modifier.height(S.s)); Text(it, style = Type.small, color = p.alert) }
        Spacer(Modifier.height(S.xl))
    }
}

@Composable
private fun Field(value: String, onChange: (String) -> Unit, hint: String, type: KeyboardType, ime: ImeAction, onGo: () -> Unit) {
    val p = P
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    val shape = RoundedCornerShape(14.dp)
    Box(Modifier.fillMaxWidth().clip(shape).background(p.sheet).border(1.dp, p.line2, shape).padding(horizontal = S.l, vertical = 14.dp)) {
        if (value.isEmpty()) Text(hint, style = Type.input, color = p.ink3)
        BasicTextField(value, onChange, singleLine = true, textStyle = Type.input.copy(color = p.ink), cursorBrush = SolidColor(p.accent),
            keyboardOptions = KeyboardOptions(keyboardType = type, imeAction = ime), keyboardActions = KeyboardActions { onGo() },
            modifier = Modifier.fillMaxWidth().focusRequester(focus))
    }
}

/** The main button: moss, full width, sinks when pressed. */
@Composable
fun Primary(label: String, busy: Boolean = false, enabled: Boolean = true, onClick: () -> Unit) {
    val p = P
    val shape = RoundedCornerShape(14.dp)
    Box(Modifier.fillMaxWidth().height(54.dp).clip(shape).background(if (enabled) p.accent else p.line2)
        .pressable(enabled = enabled && !busy, onClick = onClick), contentAlignment = Alignment.Center) {
        if (busy) CircularProgressIndicator(color = p.accentInk, strokeWidth = 2.dp, modifier = Modifier.height(22.dp))
        else Text(label, style = Type.bodyStrong, color = p.accentInk)
    }
}
