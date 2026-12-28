# Voice commands for an app of the suite

An app offers **data** (its sentences) and a **small service** that runs a command. TurboSuite does the listening, the matching and the talking.

**The service** is exported, with the action `turbonzl.droidauto.HOOK`, and hands out a `Messenger`. Every message and answer carries JSON in the Bundle string `json`.

**Trust.** The app checks each message itself: the package behind `Message.sendingUid` has to be `turbonzl.turbodroidauto.android`, signed with the TurboSuite key (certificate SHA-256 `5039379be5058a5ed1c1299b79ecf2304efda0e1fe75e8e62d91d656f5a11364`). A signature permission would not do, because the suite's apps have different keys. TurboSuite only talks to the packages in `native/core/src/suite.rs`, or to apps signed with its own key, and only runs commands of apps the user connected.

| `what` | Question | Answer | Waits |
|---|---|---|---|
| 1 | `{"v":1}` | `{"v":1,"app":"turbokeep","name":"TurboKeep","commands":[{"id":"add_item","sentences":["add .item. to (my|the)? tasks"]}]}` | 5 s |
| 2 | `{"v":1,"command":"add_item","captures":{"item":"milk"},"lang":"en"}` | `{"ok":true,"speech":"Added milk to your tasks"}` | 6 s |
| 3 | `{"v":1}` | `{"text":"…"}`: what the app has, in short, for Gemini. Only asked when the user shares that app. At most 40,000 characters | 15 s |

**Sentences**: words, `(a|b)` for one of these, `?` after a word or a group for "may be left out", `.name.` for free text. Capitals, punctuation and apostrophes do not matter. One slip in a longer word is forgiven.

**Private commands.** A command that reads the user's own things aloud is never offered to Gemini and its words never reach it. An id that starts with `read` is private by itself; say `"private": true` for others.

**When it did not work** (`ok: false`) and the command had free words in it, Gemini may be asked what was meant ("play a recommendation"). Not when `speech` ends in a question mark, and not with `"final": true`: say that when the words were understood and it still could not be done, such as when a server did not answer.

A slower command answers at once ("Looking for …") and carries on. `speech` is one or two short sentences without markup. Unknown fields are ignored.

## TurboMusic in the car
TurboSuite connects to TurboMusic's media session as an ordinary media browser, when the user connected TurboMusic. It shows title, cover and state, passes on the buttons, and hands on its lists with `tm:` before their ids. TurboMusic makes the sound.
