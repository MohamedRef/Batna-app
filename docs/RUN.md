# Run Batna

[Current beta downloads for Android and Mac](https://github.com/MohamedRef/Batna-app/releases/tag/batna-beta). For a development build, follow the steps below.

## Mac (desktop)
1. Install Rust (`curl https://sh.rustup.rs -sSf | sh`) and `just` (`brew install just`).
2. Clone the repo: `git clone https://github.com/MohamedRef/Batna-app && cd Batna-app` (Batna's code is on `main`).
3. `just run` opens the app. `BATNA_WINDOW_SIZE=412x900 just run` previews the phone layout. `BATNA_OPEN_SCREEN=study just run` opens a screen directly. `BATNA_OPEN_LECTURE=hb.L01 just run` opens that lecture's page over the first screen. `BATNA_OPEN_LECTURE=references` opens the References list instead. `BATNA_OPEN_SCREEN=cases BATNA_OPEN_CALC=child_pugh just run` opens a calculator (any id from `docs/CALCULATORS.md`; `list` opens the calculators list). `BATNA_COURSE=git just run` puts one course in view on Lessons, Review and Questions (`all` for every course), and `BATNA_COURSE_SHEET=1` opens the course sheet at launch. `BATNA_OPEN_SETTINGS=look just run` opens Settings on a section (`study`, `reminders`, `sync`, `look`, `tablet`, `mac`, `data`, `updates`, `about`; empty for the list). Theme and interface size (`text_size`) are kept per device in `device-prefs.txt` in the data folder (Settings › Your data shows where).
   - Progress screen previews: `BATNA_OPEN_SCREEN=stats BATNA_STATS_TAB=plan BATNA_PLAN_EXAM=2027-01-20 BATNA_STATS_DEMO=1 just run` opens the exam planner with a preset exam day and demo numbers (labelled as demo on screen). `BATNA_STATS_TAB` is `progress`, `mistakes` or `plan`.

## S24 Ultra and Tab S11 (Android)
1. One-time setup: install the Dioxus CLI 0.7.10 (`cargo install dioxus-cli --version 0.7.10 --locked`), Java 17, and Android Studio's SDK plus NDK r27c. Then run `rustup target add aarch64-linux-android`.
2. Turn on USB debugging on the phone or tablet (Settings › About phone › Software information › tap Build number 7 times, then Developer options › USB debugging), and connect it with a cable.
3. `just android` builds and installs a debug build. The app id is `app.batna`, so it sits next to Kabar without touching it.

### Kotlin glue (`android/`)
`android/` at the repo root is a small Gradle library module with the Kotlin that Rust calls through JNI (screen-off oral mode, vibration and study reminders; export and updates later). Nothing to configure: the `#[manganis::ffi("../../android")]` marker in `crates/app/src/platform/background.rs` makes `dx` 0.7.10 copy the folder into its generated Gradle project, add it as an app dependency, and merge `android/src/main/AndroidManifest.xml` (permissions and receivers the glue needs) into the app's manifest.

Study reminders on the Mac come from UNUserNotificationCenter and only work from the bundled Batna.app (`cargo run` / `just run` has no bundle, so Settings › Reminders says reminders need the installed app). macOS asks for permission the first time the Mac is chosen as the device that rings.

`scripts/android-check-apk.sh <apk>` fails if the Kotlin classes or their permissions are missing from an APK; CI runs it on every change to `android/`. When you add a Kotlin class that Rust looks up by name, add it to `CLASSES` in that script. `adb logcat` shows Kotlin errors on the device.

The Mac build (clippy, tests and `dx bundle`) runs in `.github/workflows/mac.yml` nightly (with a second try in the afternoon, on `macos-14`, only when no Mac run passed that day) and by hand (Actions › Mac › Run workflow; pick `macos-14` when `macos-15` gets no runner), never on pull requests or merges (Mohamed, 2026-10-29): hosted Mac runners are slow and sometimes unavailable for most of an hour. No PR waits for it. Running `just check` plus `just bundle-mac` on the Mac checks the same things.

Line coverage: `just coverage` (needs `cargo install cargo-llvm-cov --locked` and `rustup component add llvm-tools-preview`) prints coverage per file and fails below `scripts/coverage-floor`, like the scheduled `Coverage` workflow (docs/TESTING.md).

Release builds (`just apk`, `just install-android`, `just bundle-mac`), their one-time keys, the CI preview APK and updates over the air are described in [RELEASE.md](RELEASE.md). The alpha is out: install `Batna-<version>-android-arm64.apk` and `Batna-<version>-macos-arm64.zip` from the `v<version>` release (its download table links each) on GitHub (RELEASE.md §4; the Mac app needs `xattr -dr com.apple.quarantine /Applications/Batna.app` once), and it updates itself from the `batna-alpha` feed. The CI preview APK on the `batna-preview` prerelease follows `main`: built by hand only since 2026-12-07 (Actions › Android preview APK › Run workflow). Each update says what changed (from `changes/*.yaml`, RELEASE.md §5): before installing, once after, and in Settings › التحديثات › سجل التغييرات.

## Web (any browser)
The same app, compiled to WebAssembly (the Crafting Apps way: one Rust codebase for every platform). It is deployed by `.github/workflows/web-deploy.yml` on every merge to `main` that touches the app or the content, at `https://batna-web.hamorefaat85.workers.dev` (open it, then “Add to Home Screen” or “Install app” if you like). After the first visit it opens from the device, and a new version downloads in the background and shows from the next open. Your progress is kept in that browser (IndexedDB), so take a backup (Settings › بياناتك) now and then. Sync with Batna Cloud works in the browser too (Settings › المزامنة) once the Google Web client is set up ([WEB.md](WEB.md) § Sync). Locally: `cargo install wasm-bindgen-cli@<the version in Cargo.lock> --locked` once, then `just web` and open http://localhost:8080. Details in [WEB.md](WEB.md).

## Study in Anki now
One file, `/mnt/project-files/medstudy/anki/batna.apkg`, holds every written lecture as a subdeck of `Batna`. Open it with AnkiDroid on the phone or tablet, or with Anki on the Mac. Importing a newer `batna.apkg` updates the cards in place and keeps your progress. `just anki` builds it into `dist/anki/`; details in [ANKI.md](ANKI.md).

## Your data and your content checks
- Reviews, your ✓ / ✎ / ✗ checks and review settings live in one SQLite file on each device: `~/Library/Application Support/app.batna/batna.db` on the Mac (beside `device-prefs.txt` and the downloaded content packs in `updates/`), and the app's private storage on Android. Settings › مذاكرتك shows the exact path. `BATNA_DATA_DIR=/some/folder just run` uses a separate profile (handy for previews). `cargo test` never uses the real folder: each test process gets a scratch folder of its own.
- Settings › صدّر مراجعاتك للمحتوى writes `batna-verdicts-YYYY-MM-DD.yaml` (format `batna.verdicts/v1`) to `~/Downloads` on the Mac, or to `Android/data/app.batna/files` on the phone and tablet (open it with the Files app or over USB). The same text is shown on screen, so you can copy it. Send it in the chat: `batna-tools` turns it into a fix list per lecture and adds your ✓ to `content/approved.txt`.
- Settings › نسخة احتياطية من كل حاجة writes `batna-export-YYYY-MM-DD.json` (every review, check and setting) to `~/Downloads` on the Mac. On the phone and tablet it is written to the app's folder, then the system "Save to" dialog offers Downloads or Drive. Settings › استرجع نسخة merges such a file back (nothing is deleted; the newer row wins). On Android its button opens the system file picker, so a copy on Drive restores a new phone without any cloud.
- Settings also sets the desired retention (85, 90 or 95%) and new items a day (15, 30, 45 or 60). After 400 reviews the schedule is fitted to your own memory, and it is refitted once a week.

## Sync between your devices (Batna Cloud)
Batna works fully offline. To keep the Mac, phone and tablet in step, deploy Batna's own free Cloudflare Worker once and sign in under Settings › المزامنة; the steps are in [CLOUD.md](CLOUD.md). The cloud URL and Google client come from `.env` (copy `.env.example`), which `just` loads at build time. Without them, the Sync section says sync isn't set up and nothing leaves the device.

On a device without your Gmail (a borrowed laptop, a library computer), open the web app and sign in under Settings › المزامنة with the username and password you set from a signed-in device ([CLOUD.md §4.1](CLOUD.md#41-username-and-password)).

## Your own cards
Study › كروتك holds cards you write yourself: «＋ كارت جديد» opens a short form (front, back, and optionally the lecture, book page and where it came from). On the phone and tablet, select text in any app and pick «Batna» from the menu, or share text to Batna: it opens the same form with the text on the back, ready for you to write the question. Your cards study like the book's, as their own deck («ذاكر كروتك بس», or the ✎ chip with the lectures), skip the ✓ / ✎ / ✗ check, sync with Batna Cloud, and go into Anki with `--own` ([ANKI.md](ANKI.md)).
