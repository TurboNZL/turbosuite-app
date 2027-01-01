# Sharing the car with TurboMusic

Two choices in TurboSuite (TurboMusic's page), both off by default, never both on. TurboMusic follows them; TurboSuite only says which is chosen.

| mode | What TurboMusic does |
|---|---|
| `off` | Nothing |
| `inside` | Its car screen gets a Talk button. Pressing it asks TurboSuite to listen. Tapping its widget opens TurboMusic, as before |
| `instead` | It takes its car entry out of Android Auto, without leaving an empty player behind. Its media session stays: TurboDroid Auto's screen plays it (only with that app installed; without it the mode reads `off`) |

**Say you can pair**: `<meta-data android:name="turbonzl.pairing" android:value="1" />` in the application. TurboSuite shows the choices only then.

**Read the mode**: query `content://turbonzl.turbodroidauto.android.pairing`: one row, column `mode`. No answer means `off`. Before trusting it, check that the provider's package is `turbonzl.turbodroidauto.android`, signed with the TurboSuite key (HOOKS.md).

**Changes**: broadcast `turbonzl.suite.PAIRING_CHANGED`, sent to TurboMusic's package. It carries nothing: read the mode again.

**Listen** (mode `inside`): bind `Intent("turbonzl.suite.PAIRING").setPackage("turbonzl.turbodroidauto.android")` with `BIND_AUTO_CREATE | BIND_INCLUDE_CAPABILITIES`, so that the microphone Android Auto allows TurboMusic reaches TurboSuite. Send `what = 1`; the answer's `json` is `{"ok":true}`, or `false` when not paired that way. Unbind after the listening, about ten seconds.

Both queries need `<queries><package android:name="turbonzl.turbodroidauto.android" /></queries>` in TurboMusic.

**Not yet tried**: whether Android gives TurboSuite the microphone on a press in TurboMusic's screen. It has to be tried in the car emulator, then in a car.
