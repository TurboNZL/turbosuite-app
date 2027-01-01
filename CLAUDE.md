# TurboSuite: project handoff

The hub of the suite on Android: manages the other apps, voice ("Hey Turbo"), and the car (TurboDroid Auto). `README.md` says what it does; this file says why it is as it is.

## Rules
- **No code from Dicio or its fork `TurboNZL/turbodroid-auto`** (GPL-3.0). This app was written new, on 2026-12-26, so that it can be PolyForm. Do not open that repository to copy from it. The only parts taken over were written for the owner: the hook client, the TurboMusic link, the address variants.
- **Never change the app id (`turbonzl.turbodroidauto.android`) or the key.** The id is the old app's on purpose: this one installs over it, and the other apps check for that id and key before they obey.
- **The core decides, Android draws** (the engine's "build it once"). A label, a rule or a list of settings belongs in `native/core`. `tests/painter.rs` fails when the painter misses a part.
- **Nothing is connected until the user connects it**, and Gemini sees an app's data only when the user shares that app. `tests/talk.rs` holds these promises: do not loosen them.
- `apps/android/kit` is the engine's `compose-kit`: change it in the engine.
- Push straight to `main`; it releases. Run `node scripts/make-packs.mjs` after changing a language.

## Decisions
| Topic | Decision |
|---|---|
| Wake word | "Hey Turbo", spotted by Vosk with a small vocabulary of sound-alikes. No trained model, so no licence trouble (openWakeWord's are non-commercial). Measured with `scripts/wake-test` |
| Accents | The owner has a New Zealand accent. Vosk follows along and spots the wake word; then Parakeet reads the finished sentence again. Wrong words on two New Zealand voices no engine had met: Vosk 34 % and 23 %, Parakeet 110M 21 % and 14 %, Parakeet 0.6B 14 % and 8.5 % (`scripts/accent-test`; Wikipedia articles read aloud, so names and years make every number high). Do not measure with VCTK: Parakeet was trained on it and scores 1.4 % there |
| Corrections | Tapping your own words and putting them right teaches a replacement (`fixes.rs`), used on spoken sentences only |
| Old settings | The Gemini key, home address, boost and small speech model of TurboDroid Auto are taken over once (`Suite.moveIn`). Its files with settings stay untouched |
| Languages | English is built in; others are `packs/<code>.json` from `main` plus a Vosk model. The apps' own commands are English for now; Gemini bridges that |
| Updates | `Delta.kt` makes the new APK from the installed one: files the zip lists as unchanged are copied, the rest fetched in ranges, and the result must match the release's SHA-256 or the whole file is downloaded. 2027.1.1 to 2027.1.2 fetches 6.6 MB of 68.6 MB. No blockmap file and no change to any release. The owner does not want the app shrunk for download speed (2027-01-01) |
| Car | A plain media app. No Car App Library: the owner does not want custom car screens |

## Gotchas
- Try-outs (`native/core/src/tryout.rs`, `docs/TRYOUTS.md`) come from TurboNZL/turboui releases that carry a `tryout.json`. What the file says is a preview; the downloaded APK is checked again before Android is asked.
- Android only lets a microphone service start while the app is on the screen, so after a restart the app has to be opened once.
- Starting an app or navigation from the background needs "Display over other apps"; without it Android drops the start without an error, so `Assistant.start` checks first.
- TurboMusic must not hide its player from Android Auto: refusing the browse root left an empty player in the car.
- The car's map view has three buttons: play, and one each side. An app's own button gets a side only where previous or next is not offered, so
  Talk stands where previous was. The wheel's previous still works. Check car changes with the Car workflow (`apps/android/ci/car.py`, screenshots).
- The hook answer has to come within seconds: anything slow in an app answers first and works on.
