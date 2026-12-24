# Contributing

One app per pull request, in `apps/<name>/`. A PR that changes an app raises its `version` in `store.toml`; CI
checks that, and builds and tests the app. The one exception is a change to `settings.html` alone.

A review checks:

- **It builds from source here.** No prebuilt `.wp2app`, `.bin`, ELF or firmware file in the PR; the store gets what
  CI builds. Images for the icon and screenshots are fine.
- **It stays inside the app.** Only the `Api` table and the SDK, no writes to firmware or flash outside the app's own
  storage, nothing that keeps the motor or the screen on after the app exits.
- **No personal data.** No MAC addresses, serial numbers, pairing secrets or keys, GPS tracks, notification contents
  or real names other than the author's own. Placeholder MAC: `AA:BB:CC:DD:EE:FF`.
- **No copied code under an incompatible license.** This repository is MIT. In particular nothing from
  cmf-watch-utils (AGPL-3.0).
- **The listing tells the truth.** `store.md` says what the app does and what it needs (`## Requirements`). An app
  is listed as soon as it is merged, so merge it when it's ready.
- **Its settings page is safe.** `settings.html` ([docs/companion.md](docs/companion.md), "A settings page") goes live
  with the merge, with no build or release after it, so read all of it. One readable file: no minified or encoded code,
  nothing loaded from elsewhere. Tokens and passwords go to `fmc.setHeader`, for the host the user typed, never to
  `fmc.set`; the page says that what it saves crosses Bluetooth. Its keys and limits match the watch's parser, and an
  error says what to fix. It's built from [docs/settings.md](docs/settings.md), the kit part untouched (CI checks), and was
  opened in light and dark with `make settings APP=<name>`.
- **It looks like the watch.** Screens are built from the native components ([docs/components.md](docs/components.md)).
  LVGL directly, a canvas or a font of its own only in a game, a watch face or a drawing, and `custom_ui` in
  `store.toml` says which; CI checks this for new apps.
- **It was run.** In the emulator or on your own watch; say which in the PR, with a screenshot.

Contributions are MIT-licensed, like the rest of the repository.
