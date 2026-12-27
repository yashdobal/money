#!/usr/bin/env bash
# Runs in the Android emulator in GitHub Actions (.github/workflows/android.yml), with the demo build of the app
# (made-up data, -Pmoney.demo=true). The screens, Back, dark mode and the lock run on the release build (shrunk by
# R8, as installed on the phone); the widget and alert pictures then use the debug build and its test. Saves
# screenshots; fails if the app crashes or Back leaves the app from a sheet.
#   bash tools/android/emulator-shots.sh <out folder>
set -u
OUT="${1:-shots}"; mkdir -p "$OUT"
exec > >(tee -a "$OUT/emulator.log") 2>&1
PKG=com.yashdobal.money
RELEASE_APK=android/app/build/outputs/apk/release/app-release.apk
APK=android/app/build/outputs/apk/debug/app-debug.apk
TEST_APK=android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
fail=0
shot() { sleep "${2:-2}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "shot $1"; }
open() { adb shell "am start -W -a android.intent.action.VIEW -d '$1' $PKG" >/dev/null; }
# a page of the native screens, as the widget or a notification opens it
native() { adb shell "am start -W -n $PKG/.ui.HomeActivity -a android.intent.action.VIEW -d 'https://yash-money.pages.dev/#/$1'" >/dev/null; }
front() { adb shell dumpsys activity activities | grep -E "mResumedActivity|topResumedActivity" | head -1; }
# the middle of something on screen, found by its words or its description in the accessibility tree ("x y"; empty if not there)
ui() { adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb shell cat /sdcard/ui.xml 2>/dev/null | tr '>' '\n'; }
at() { grep -E "(text|content-desc)=\"$1\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | grep -o '[0-9][0-9]*' | tr '\n' ' ' | { read -r a b c d; [ -n "${d:-}" ] && echo "$(( (a + c) / 2 )) $(( (b + d) / 2 ))"; }; }
# the emulator's own apps sometimes freeze ("Pixel Launcher isn't responding"); that box covers the app, so tap Wait
calm() {
  local X; X=$(ui)
  if echo "$X" | grep -q "isn't responding"; then
    echo "::warning::the emulator showed: $(echo "$X" | grep -o "text=\"[^\"]*isn't responding\"" | head -1)" >&2      # not into the numbers spot gives
    local XY; XY=$(echo "$X" | at "Wait"); [ -n "$XY" ] && adb shell input tap $XY || adb shell input keyevent KEYCODE_BACK; sleep 1
  fi
}
spot() { calm; ui | at "$1"; }

adb shell settings put system screen_off_timeout 1800000
adb shell svc power stayon true
# no "Pixel Launcher isn't responding" boxes over the app (a crash of the app is found in the log below)
adb shell settings put global hide_error_dialogs 1
adb shell input keyevent KEYCODE_WAKEUP
adb install -r -g "$RELEASE_APK" || exit 1
adb logcat -c

# the native screens, opened as the launcher does (a cold start of HomeActivity): Today on the demo data
adb shell "am start -W -n $PKG/.ui.HomeActivity" >/dev/null; shot phone-native-today 10
# the balance graph: slide a finger along it, and the day under it shows (not "In the bank now" any more)
XY=$(spot "Your bank balance, day by day"); D0=$(adb shell wm density | grep -o '[0-9]*' | tail -1)
if [ -n "$XY" ]; then
  read -r X Y <<<"$XY"
  adb shell input swipe 200 $Y $(( X + 60 )) $Y 700; shot phone-native-today-day 2
  if [ -n "$(spot "In the bank now")" ]; then echo "::error::FAIL sliding on the graph didn't pick a day"; fail=1; else echo "::notice::PASS the graph follows a finger"; fi
  adb shell input tap $(( 40 * D0 / 160 )) $Y; sleep 1
  if [ -n "$(spot "In the bank now")" ]; then echo "::notice::PASS a tap at the left edge goes back to now"; else echo "::error::FAIL a tap on the graph did nothing"; fail=1; fi
else echo "::error::FAIL no graph on Today"; fail=1; fi
adb shell input swipe 500 1800 500 400 300;   shot phone-native-today-more 2
# the bottom bar (Today, Plan, Cards in the middle, Activity, Spending), 70dp up from the bottom
read -r W H < <(adb shell wm size | grep -o '[0-9]*x[0-9]*' | tail -1 | tr x ' ')
D=$(adb shell wm density | grep -o '[0-9]*' | tail -1)
BAR_Y=$(( H - 84 * D / 160 ))
adb shell input tap $(( W * 9 / 10 )) $BAR_Y;  shot phone-native-spend 3
adb shell input swipe 500 1800 500 400 300;   shot phone-native-spend-more 2
# the round + at the bottom right, above the bar
XY=$(spot "Add a payment"); [ -n "$XY" ] || XY="$(( W - 48 * D / 160 )) $(( H - 145 * D / 160 ))"
echo "the + is at $XY"
adb shell input tap $XY;                      shot phone-native-add 3
# the keyboard waits until the amount is tapped
if adb shell dumpsys input_method | grep -q "mInputShown=true"; then echo "::error::FAIL the keyboard opened by itself in Add a payment"; fail=1; else echo "::notice::PASS no keyboard until it's asked for"; fi
adb shell input keyevent KEYCODE_BACK; sleep 1
adb shell input tap $(( W / 2 )) $BAR_Y;       shot phone-native-cards 3
adb shell input swipe 500 1800 500 400 300;   shot phone-native-cards-more 2
# the pocket of cards: swipe up to the second, tap the third while it's still in the pocket, and its page opens
XY=$(spot "Next card"); [ -n "$XY" ] || { adb shell input swipe 60 1500 60 900 300; sleep 1; XY=$(spot "Next card"); }
if [ -n "$XY" ]; then
  read -r X Y <<<"$XY"; FROM=$(( Y - 130 * D / 160 )); TO=$(( Y - 270 * D / 160 ))
  adb shell input swipe $(( W / 2 )) $FROM $(( W / 2 )) $TO 1500 & sleep 1.1; adb exec-out screencap -p > "$OUT/phone-native-cards-moving.png"; wait $!
  shot phone-native-cards-second 2
  if [ -n "$(spot "2 of 3")" ]; then echo "::notice::PASS a swipe up brings the next card out"; else echo "::error::FAIL the swipe didn't bring the next card out"; fail=1; fi
  adb shell input tap $(( W / 3 )) $(( Y - 47 * D / 160 )); shot phone-native-card-open 3
  if [ -n "$(spot "Tap the card to see its details")" ]; then echo "::notice::PASS a card in the pocket opens with one tap"; else echo "::error::FAIL the card in the pocket didn't open"; fail=1; fi
  adb shell input keyevent KEYCODE_BACK; sleep 1; shot phone-native-cards-back 1
else echo "::error::FAIL no pocket of cards"; fail=1; fi
calm; adb shell input tap $(( W * 3 / 10 )) $BAR_Y;  shot phone-native-plan 4
# the More menu: the pill at the top right drops down Rewards, Trips and Settings; Back closes it
XY=$(spot "More pages"); if [ -n "$XY" ]; then adb shell input tap $XY; shot phone-native-more 2; adb shell input keyevent KEYCODE_BACK; sleep 1
else echo "::warning::no More menu at the top right"; fi
adb shell input swipe 500 1800 500 400 300;   shot phone-native-plan-more 2
adb shell input swipe 500 1800 500 400 300;   shot phone-native-plan-more2 2
# a goal's amount for this month (Goals is folded to a line on Plan: tap it open): the sheet, then Back
for i in 1 2 3 4; do XY=$(spot 'Goals[^"]*'); [ -n "$XY" ] && break; adb shell input swipe 500 1800 500 900 300; sleep 1; done
[ -n "$XY" ] && adb shell input tap $XY; shot phone-native-plan-goals 2
for i in 1 2 3 4 5 6 7; do XY=$(spot "Set this month"); [ -n "$XY" ] && break; adb shell input swipe 500 1800 500 600 300; sleep 1; done
if [ -n "$XY" ]; then adb shell input tap $XY; shot phone-native-goal-month 3
  adb shell input keyevent KEYCODE_BACK; sleep 1
else echo "::warning::no Set this month on Plan's goals"; fi
# the slider: drag the first one a little (the plan works itself out again as it moves)
adb shell input swipe $(( W / 3 )) $(( H / 2 )) $(( W / 2 )) $(( H / 2 )) 600; sleep 1
# the More menu again (the page scrolled to its top first), then Rewards in it; the pill then says Rewards
adb shell input swipe 500 600 500 1800 200; adb shell input swipe 500 600 500 1800 200; sleep 1
XY=$(spot "More pages"); [ -n "$XY" ] && adb shell input tap $XY; sleep 2
XY=$(spot "Rewards"); if [ -n "$XY" ]; then adb shell input tap $XY; shot phone-native-more-rewards 4; else echo "::warning::the More menu didn't open"; fi
# Activity, fourth on the bar
calm; adb shell input tap $(( W * 7 / 10 )) $BAR_Y;  shot phone-native-activity-tab 4
# a payment, as in Yash's recording: pick another category, scroll the sheet down to Done, close it with Back; the
# list then shows the new category (the sheet saves as you tap, and on closing, not only on a button)
adb shell input tap $(( W / 2 )) $(( 324 * D / 160 )); shot phone-native-tx-open 3
XY=$(spot "Groceries"); if [ -n "$XY" ]; then adb shell input tap $XY; else echo "::warning::no Groceries chip on the payment sheet"; fi
sleep 1
# (the first swipe may only lift the sheet to full height; swipe again until Done shows, three times at most)
for i in 1 2 3; do adb shell input swipe $(( W / 2 )) $(( H * 3 / 4 )) $(( W / 2 )) $(( H / 4 )) 400; sleep 1; [ -n "$(spot "Done")" ] && break; done
shot phone-native-tx-scrolled 1
if [ -n "$(spot "Done")" ]; then echo "::notice::PASS the payment sheet scrolls down to Done"; else echo "::error::FAIL the payment sheet doesn't reach Done"; fail=1; fi
adb shell input keyevent KEYCODE_BACK;         shot phone-native-tx-after 3
for pg in activity rewards trips settings; do
  native $pg;                                 shot phone-native-$pg 4
  adb shell input swipe 500 1800 500 400 300; shot phone-native-$pg-more 2
done
# Trips: search another city from the ticket (type it, Go picks the first), and the page works itself out for it
adb shell am force-stop $PKG; native trips; sleep 5
XY=$(spot "To Goa. Change it"); if [ -n "$XY" ]; then adb shell input tap $XY; sleep 3; adb shell input text "bangkok"; shot phone-native-trips-search 3
  adb shell input keyevent KEYCODE_ENTER; shot phone-native-trips-bangkok 4
  if [ -n "$(spot "To Bangkok. Change it")" ]; then echo "::notice::PASS Trips finds a city and works it out"; else echo "::error::FAIL Trips didn't change to Bangkok"; fail=1; fi
else echo "::error::FAIL no city to tap on Trips"; fail=1; fi
# a colour theme: tap Indigo in Settings; it's chosen, and still is after the app is closed and opened again
# (a fresh start: the page would still be scrolled down from the pictures above, with the colours out of sight)
adb shell am force-stop $PKG; native settings; sleep 5
XY=$(spot "Indigo colour"); if [ -n "$XY" ]; then adb shell input tap $XY; else echo "::error::FAIL no Indigo colour in Settings"; fail=1; fi
shot phone-native-indigo 2
adb shell am force-stop $PKG; native settings; sleep 5
if [ -n "$(spot "Indigo colour, chosen")" ]; then echo "::notice::PASS a colour theme is kept after a restart"; else echo "::error::FAIL the colour theme wasn't kept"; fail=1; fi
shot phone-native-indigo-restart 1
XY=$(spot "Moss colour"); [ -n "$XY" ] && adb shell input tap $XY; sleep 1
# the forms, opened as links do: salary, banks and cards, adding a card, where you stand
for f in "plan?sheet=salary:salary" "settings?sheet=setup:setup" "cards?sheet=addcard:addcard" "today?sheet=net:net" "today?sheet=balance:balances"; do
  native "${f%:*}";                           shot phone-native-sheet-${f##*:} 4
  adb shell input keyevent KEYCODE_BACK; sleep 1
done
if adb logcat -d | grep -q "FATAL EXCEPTION"; then echo "::error::FAIL the native screen crashed: $(adb logcat -d | grep -A14 'FATAL EXCEPTION' | head -16 | tr '\n' ' ' | cut -c1-1200)"; fail=1; fi

# light
open "https://yash-money.pages.dev/#/today";  shot phone-light-today 12
open "https://yash-money.pages.dev/#/cards";  shot phone-light-cards 3
open "https://yash-money.pages.dev/#/settings"; shot phone-light-settings 3
adb shell input swipe 500 1600 500 500 300;   shot phone-light-settings-more 2
# the widget's + while the app is open: the add sheet on Today; Back closes it and stays in the app
open "https://yash-money.pages.dev/#/today?sheet=add"; shot phone-light-add-sheet 3
adb shell input keyevent KEYCODE_BACK;        shot phone-light-after-back 2
if front | grep -q "$PKG"; then echo "::notice::PASS Back from the add sheet stays in the app"; else echo "::error::FAIL Back from the add sheet left the app: $(front)"; fail=1; fi
# a cold start straight on the add sheet (the launcher shortcut / widget with the app closed), then Back
adb shell am force-stop $PKG
open "https://yash-money.pages.dev/#/today?sheet=add"; shot phone-light-cold-add 10
adb shell input keyevent KEYCODE_BACK;        shot phone-light-cold-after-back 2
if front | grep -q "$PKG"; then echo "::notice::PASS cold start on the add sheet, then Back, stays in the app"; else echo "::error::FAIL Back after a cold start on the sheet left the app: $(front)"; fail=1; fi

# dark (the app restarts its screen for the new theme)
adb shell cmd uimode night yes
sleep 6
open "https://yash-money.pages.dev/#/today";  shot phone-dark-today 6
open "https://yash-money.pages.dev/#/cards";  shot phone-dark-cards 3
open "https://yash-money.pages.dev/#/settings"; shot phone-dark-settings 3
adb shell cmd uimode night no
sleep 4

# the fingerprint lock: give the phone a PIN, start cold, cancel the prompt → the lock screen with its Unlock button
adb shell locksettings set-pin 1111
adb shell am force-stop $PKG
adb shell "am start -W -n $PKG/.ui.HomeActivity" >/dev/null; shot phone-lock-prompt 4
adb shell input keyevent KEYCODE_BACK;        shot phone-lock-screen 2
adb shell locksettings clear --old 1111

# the widget, drawn by the real code with the numbers the app just sent (they stay across the reinstall); alerts in
# the shade. The debug build has the test that draws them.
adb logcat -d > "$OUT/logcat-release.txt"
adb install -r -g "$APK" && adb install -r "$TEST_APK" || exit 1
adb shell am instrument -w -e class $PKG.Shots $PKG.test/androidx.test.runner.AndroidJUnitRunner | tee "$OUT/instrument.txt"
grep -q "OK (" "$OUT/instrument.txt" || { echo "::error::FAIL widget/notification test: $(tr '\n' ' ' < "$OUT/instrument.txt" | cut -c1-900)"; fail=1; }
adb shell input keyevent KEYCODE_HOME
adb shell cmd statusbar expand-notifications; shot phone-notifications 3
adb shell cmd statusbar collapse
adb pull "/sdcard/Android/data/$PKG/files/shots" "$OUT/widget" >/dev/null && echo "pulled widget shots"

adb logcat -d > "$OUT/logcat.txt"
cat "$OUT/logcat-release.txt" >> "$OUT/logcat.txt"
if grep -q "FATAL EXCEPTION" "$OUT/logcat.txt"; then echo "::error::FAIL the app crashed: $(grep -A12 'FATAL EXCEPTION' "$OUT/logcat.txt" | head -14 | tr '\n' ' ' | cut -c1-900)"; fail=1; fi
js=$(grep -E " Money *:" "$OUT/logcat.txt" | grep -iE "error|uncaught" | head -8 | tr '\n' ' ' | cut -c1-900)
[ -n "$js" ] && echo "::warning::page errors: $js"
echo "::notice::screenshots: $(ls "$OUT" | tr '\n' ' ')"
exit $fail
