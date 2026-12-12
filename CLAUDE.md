# Money — notes for Claude

Yash's personal money app. One Rust codebase (`rust/`) builds three things:
- the website, https://yash-money.pages.dev (Dioxus → wasm, `rust/app`, styles in `rust/web/style.css`)
- the Android app `com.yashdobal.money` (a shell around the site, `android/`), released by CI as `app-NN` with `money-NN.apk`
- the server engine (wasm inside the Supabase functions, `supabase/functions`, built by `rust/server/build.sh`)

The money logic lives in `rust/core` (`engine/*`: cards, bills, spending, plan and goals, rewards, subscriptions).
Data: an Apps Script collector (`collector/money-collector.gs`) reads bank and card alert emails from Gmail into a
Google Sheet and syncs to Supabase.

## Rules from Yash
- Explain things in plain words. He's not a developer.
- Never ask him to paste passwords or keys into the chat; say exactly where they go (GitHub secrets, Supabase settings).
- Never put his real data in the repo. The demo (`tools/demo/make_demo.py` → `demo-fixture.json`) is made up.
- Signing key: the GitHub secret `ANDROID_KEYSTORE_B64`. Never commit a keystore.
- GitHub builds everything; don't rely on Android tools being installed locally.
- Ask before anything that depends on his own accounts.
- Build only the plain APK (no SMS-reading build).
- Follow `DESIGN.md` for screen work.
- Push to `main` when a change is done and tested; no force-push.

## Checking a change
- Core tests: `cd rust && cargo test -p money-core -p money-server`. Golden files: re-record with `UPDATE_GOLDEN=1` only after checking the diff is expected.
- Screen tests: build the site into `rust/dist`, then `node tools/ui/app.test.mjs <folder for pictures>` (Playwright).
- Server tests: `cd rust/server && deno test --allow-read --no-check deno.test.ts` after building the server engine.
- After pushing: CI runs Checks, Website, Android app and Server functions; confirm all pass and the new `app-NN` release has `money-NN.apk`.
