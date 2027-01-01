# TurboSuite

One Android app for the whole suite: it installs and updates TurboMusic, TurboKeep and the others, and lets you use the ones you connect by voice, at home and in the car.

- **Say "Hey Turbo".** Speech is recognised on the phone itself. No sound leaves it.
- **Your apps, by voice.** An app is only touched after you connect it. Each one says what it can do (`docs/HOOKS.md`).
- **TurboDroid Auto.** An optional second app, installed from TurboSuite: in Android Auto it is a media app with a talk button that shows what TurboMusic plays. It has no screen on the phone.
- **Gemini, if you want it.** With a key of your own it answers what no app can. It never gets your notes or tasks read out, and looks into an app only when you allow that for the app.
- **Languages** are downloads: English, German, Spanish, French, Italian.
- **On a Linux computer** (`turbosuite-desktop-*-linux.deb`): talking and typing to it, timers, opening apps, directions and Gemini. "Hey Turbo" is heard while TurboSuite is open. Your other apps do not take commands there, and there is no Droid Auto.

## How it is built
`native/core` (Rust) decides everything: what a sentence means, who gets it, what Gemini is told, and what is on each screen. `apps/android` draws it with the engine's Compose kit and does what needs a phone: the microphone, the voice, downloads, the car. `native/desktop` is the computer's: the engine's shared screens and egui painter (`native/screens`, `native/egui-*`), with its own microphone, voice and downloads. `packs/` holds the languages, written by `scripts/make-packs.mjs`.

```
cd native && cargo test
cd native/desktop && cargo run   # needs libvosk.so beside the program, or TURBOSUITE_VOSK
gradle -p apps/android :app:assembleDebug      # after scripts/build-native.sh, which needs the Android NDK
```

## Releases
A push to `main` tests, builds, tries the app on an emulator and then releases `vYYYY.M.N`, signed with the TurboSuite key. The app updates itself from there.

## License
PolyForm Noncommercial 1.0.0, see `LICENSE`. Parts by others keep theirs: the kit's `liquid/` folder (Apache 2.0 and MIT), fonts (OFL), Lucide icons (ISC), Vosk and sherpa-onnx (Apache 2.0), egui (MIT or Apache 2.0).
