# What waits in which app

The owner's rule (2026-12-28): a change to an app's bridge to TurboSuite (its actions, sentences, languages) is put ready in that app and goes out **with its next normal release**. No app gets a release only for its bridge. Give the app's session the change in one piece, and keep this list.

| App | State | Waiting |
|---|---|---|
| TurboMusic | Released: play, pause, next, previous, play by name, what is playing, library summary | Nothing ready. Ideas: `"final": true` when the server does not answer; other languages |
| TurboKeep | Released: add a task, read the tasks | Nothing ready. Ideas: the same two |
| TurboPantry | Built on its `claude/native` branch: add, out of, running low, remove, do we have, read the list, what runs low, find a recipe | All of it, with the first release of its native app |

TurboSuite works with any version: an app that offers no commands, or fewer, is shown as it is, and its page says when an update may help.
