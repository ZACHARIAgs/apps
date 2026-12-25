# AGENTS.md

Community apps for the CMF Watch Pro 2: one Rust crate per app in `apps/<name>/`, built with the
[cmf-watch-sdk](https://github.com/cmf-tech-community/cmf-watch-sdk) at the commit the `Makefile` pins
(`WP2_APPS_REV`). CI builds merged apps and publishes them to the FMC store. README.md is the human guide; this file
is what an agent needs on top.

**figOS apps** live in `figos/<id>/` (one C file against figOS's `figos_app.h`, built to WebAssembly, packed as kind
`wasm`) and run only on a watch with the figOS firmware: README.md, "figOS apps". figOS's own AGENTS.md ("An
installable app") is their manual; nothing below about the `Api` table, LVGL or the loader applies to them.

## Read first

`make sdk` checks the pinned SDK out to `.sdk/wp2-apps`. Its docs match the SDK you build with:

- `.sdk/wp2-apps/docs/app-guide.md`: the manual (app model, `Api`, widget and page, stock look, storage, phone
  channel, budgets, the shipping checklist in section 7).
- `.sdk/wp2-apps/docs/abi-1.4.md`: the channel key K, heart rate, pager, cards, stub version; horizontal pager,
  phone music (`media_key`, `media_bind`) and the 5 s escape for `own_back` apps need the loader of 2026-11-16.
  An app's own files on NAND for data over the 4 KiB `save` blob (`file_read`/`file_write`/`file_delete`, "Files")
  and the speaker (`audio_*`, "Audio") need the loader of 2026-11-21; the mic (`mic_*`) and the stock emoji
  (`emoji_read`) loader 6; `-22` on an older one. The simulator models files, audio and mic.
- `.sdk/wp2-apps/docs/storage-inspection.md`: read-only device storage metadata and bounded scans; requires a loader with storage service v1. Probe with `Storage::open`, not the ABI minor. Installed icons use `Batch::installed_app_icon` with `IconSize`. The desktop simulator has no LVGL; verify icon rendering in QEMU. Optional `Storage::volume(partition_index)` reports a verified mounted volume; probe for support and keep partition reservations as the older-loader fallback. `/NAND2:` recording capacity is separate from app storage. This needs the loader containing the mounted-volume query, not a firmware/stub update.
- `docs/settings.md`: the components of a settings page on the phone. Start one with `make settings APP=<name>`; never
  write its styles or its load/save code yourself, and never edit the part between the `kit` comments (CI checks). A
  missing component goes into the kit, `templates/settings.html`. Pages from before the kit keep what they have.
- `docs/components.md`: the native components every app is built from (below, "UI"). `docs/ui-style.md` has the
  numbers behind them, for adding one; the SDK's `.sdk/wp2-apps/docs/ui-style.md` is an earlier copy of it.
- `apps/storage` (the reference look, LVGL), `apps/ui-gallery` (stock LVGL widgets), `apps/vibration-lab` (the
  canvas template), `apps/sky-hop` (a game, canvas): worked examples. More in
  `.sdk/wp2-apps/sdk/examples` (`hello` and `herdr-agents` have a widget and a page, `face-clock` is a
  watch face with AOD).

**The SDK moves faster than the pin.** The owner publishes new loaders and stubs often, and the pinned docs only know
what existed at `WP2_APPS_REV`. Before telling anyone the watch can't do something, look at what is newer:

```bash
git -C .sdk/wp2-apps fetch --quiet origin && git -C .sdk/wp2-apps log --oneline HEAD..origin/main
```

If a newer commit has it, say so and move the pin first (skill `sdk-update`).

## UI

**Native components, always.** Build screens from `crates/cmf-look` (`cmf-look.workspace = true`); read
`docs/components.md` before writing or changing one. No `Class::`, `Prop::`, `b.create`, `b.style`, no `StockFont` or
own font, no canvas (`cmf-wp2-ui` beyond `haptic` and `motion`), no own palette in an app. A missing component goes
into `crates/cmf-look`, not into the app. The exceptions are a game, a watch face and a drawing, declared in
`store.toml` as `custom_ui = "game" | "face" | "drawing"`; don't declare one to get a different look, ask the owner.
`scripts/store native` fails CI for a new app that breaks this. Apps from before the rule keep what they have.
When you add a component: `docs/ui-style.md` has the numbers, `app-guide.md`, "Stock components: SDK and ui-gallery",
the SDK call behind each stock one.

Canvas apps (`cmf-wp2-ui`) draw text in `cmf_wp2_ui::font`: Inter Medium 20 px, the system font's family, baked into
the app (~10 KiB, any loader, in the simulator too), measured in pixels. The 16 px cell font of `Api::text` and
`cmf_wp2_ui::text` is for pixel-art looks only. From loader 7 a status bar (the time, GPS bars) sits centred at
y = 4, about 72 px wide, over every app: keep titles clear of the top ~30 px (`abi-1.4.md`, "Status bar").

## Platform notes

The current SDK also provides `Api::touch_moves`, `TOUCH_MOVE`, `Api::status_bar` and `Api::swipe_back`; probe their return values on older loaders (see `docs/abi-1.4.md`). `accent::Accent::open` probes the optional face-accent service; keep an app palette fallback (see `docs/accent-color.md`). To draw in the user's accent, call `accent::accent_or_stock(api)` once per screen or on `RESUME`: it answers the watch-wide accent setting (Follow face, one of eight colors, or a custom one; loader of 2026-12-18) and falls back to `stock::ACCENT` on any older loader. `Accent::get`/`set`/`set_rgb` read and change the setting (picker apps only; `set_rgb` needs a loader newer than 2026-12-18), `accent::on_accent(rgb)` picks black or white text on an accent fill. WP3 loaders now provide GPS, heart rate and phone media; `Class::Music` remains unsupported there. LVGL bitmap assets can opt into RGB565+alpha using `Batch::set_image_alpha`; use the standard bitmap generator (see `docs/bitmap-assets.md`). These SDK additions do not install a new loader or change firmware.

**Both watches, one package.** Every app runs on the Watch Pro 2 and the Watch 3 Pro. A call the watch can't do
answers `-95` (`cmf_wp2_app::E_UNSUPPORTED`) on loaders built from cmf-watch-sdk #65 on: on the Watch 3 Pro the music tile, audio,
mic, files (`file_*`, `emoji_read`) and memory arenas; on the Watch Pro 2 the gyroscope. Treat any non-zero result
as "not on this watch" and hide the feature; older loaders answer `-22` or `-19` for the same. Only an app that has
nothing to show without one watch's calls declares it: `app_features!(flags, cmf_wp2_app::MODEL_WP2)` (or
`MODEL_WP3`); the store, FMC Companion, `wp2apps install` and the loader then keep it off the other watch. Don't
tag an app that merely loses a feature. SDK `docs/abi-1.4.md`, "Watch models". On the Watch 3 Pro every installed
app also gets its own row at the top of the stock app list (stub 21), and the watch takes 24 apps instead of 16
(stub 26 with its loader; the Watch Pro 2 from stub 29). Neither needs app code.

Motion: `Api::accelerometer(true)` on both watches, `Api::gyroscope(true)` on the Watch 3 Pro only, then `MOTION`
events and `Api::motion()` (SDK `docs/abi-1.4.md`, "Motion"; the loader with motion, not yet in the simulator).

Watch faces: `crates/face-kit` composes a dial row by row (shapes, big digits, curved labels, the digit roll of figOS), each
pixel written once, so a full redraw doesn't flicker. Its `bake-type` turns an open font into the app's digits and labels.
Small text and icons: bake a `Strike` per size and draw it with `Row::text` (`apps/card/bake`); `Labels` are scaled and turned, for
text round the rim. Repaint only what changed with `paint_box`: a flush costs the rows and the box it spans.
Its `FACE` and `AOD` are copies of `cmf_wp2_app::FACE` and `cmf_wp2_app::AOD` (same values) from before the pin had
them; new code takes the SDK's. Worked examples: `apps/horizon`, `apps/stagger`; the plain LVGL one is the SDK's
`face-clock`. What a face must do: "Watch face" in the table below.

## What an app can be

One package can offer several of these; ask which the owner wants before building.

| Surface | How | Loader |
|---|---|---|
| Menu app | the default: a row in Apps, `main` runs until `BUTTON` | any |
| Widget card | `app_features!(WIDGET)`; `api.widget(title, value)` stores text (23 B / 39 B, `\n` = 2nd line) the stub draws on a 344×166 card left of the face. A NAND write: on change, never per frame. A tap opens the app | 2026-11-15 |
| Columns card | the same tile in the layout of the stock weather-by-hour card: `api.widget_columns(&[Column])`, 1-4 columns of caption, icon, value (text ≤ 9 B). Icons: `widget-icons/NN-name.svg` (40×40, ≤ 16, index = file name order), packed by `make build`. `-22` = this watch can't: write `api.widget` instead and don't retry per tick. `app-guide.md`, "Columns card" | stub 10 and its loader (merged, not yet released) |
| Page | `app_features!(PAGE)`: the app is a whole screen next to the face. `api.on_page()` is `true` there; no `BUTTON` (the app never exits itself), swipe away = `PAUSE`, back = `RESUME` | 2026-11-15 |
| Watch face | `app_features!(FACE)`: the app replaces the stock face. It runs as a page does, in the clock view: `api.on_page()` is `true`, no `BUTTON` (the crown press stays the watch's), swipe to the cards = `PAUSE`, back = `RESUME`; every way home lands on it. It shows the time itself, so call `api.status_bar(false)`. With the watch's AOD setting on, screen-off keeps the panel lit and sends `AOD` (`delta` 1): draw a dim, time-only frame (few lit pixels), then redraw about once a minute; `AOD` with `delta` 0 = awake, full face again. AOD off: the screen just goes dark. One face app at a time; deleting it (or a missing package, or a loader that doesn't load) gives the stock face back. `app-guide.md`, "Watch face"; example `face-clock` in the SDK, `apps/horizon`, `apps/stagger` here | FMC or Cinder stub 27 + loader 2026-12-21-ca1811a |
| Crown double press | nothing in the app: the user picks any installed app in the stock Settings → "Double press", and two crown presses within 400 ms start it as a widget tap does. Deleting the app clears the pick | stub 25 and a loader with the picker (2026-12-21-ca1811a has both) |
| Phone or Mac link | `send`/`recv`, `MESSAGE`: section "Apps that talk to a phone" below | 2026-11-13 for K |
| Phone services | calendar, reminders, location, weather, HTTP, notifications, media, a notification on the phone, storage, background jobs, from FMC Companion over `R1` messages (`crates/companion-rpc`): "FMC Companion" below | 2026-11-13 for K |

The user adds a widget or a page on the watch: long press on the app's row in Apps → "Add widget" / "Add page".
A face the same way: long press → "Watch face" (the row then says "Is the watch face"; the same row gives the stock
face back). Details: `app-guide.md`, "Widget", "Page" and "Watch face". A "full-screen widget" means a page. A
package with `FACE` installs on any loader; an older one just doesn't offer "Watch face".

## Memory and direct display

The pinned SDK includes `cmf_wp2_app::memory::Memory::open(api)` and `api.display()`.
Probe support before use. The Watch Pro 2 loader grants one arena per app and releases it
on unload. Handle unsupported and insufficient-memory responses. Keep LVGL command
records and `IMAGE_SRC` pixels in the app image. Arena pixels can feed synchronous `BLIT`.
See the SDK's `docs/app-guide.md`, "Memory", and `docs/abi-1.4.md`, "Memory service v1".

Direct display provides two RGB565 buffers on a Watch Pro 2 loader with that service.
It is exclusive with LVGL mode for the app run. Follow frame leases and pause/resume
handling in `docs/app-guide.md`, "Direct display". Older loaders, Watch 3 Pro and the
desktop simulator return unsupported. The simulator also lacks the memory service.
Compilation with this SDK does not upgrade an installed loader.

Stub 12 adds Watch 3 Pro face formats on Watch Pro 2. Stub 13 adds opt-in animation
replay on screen wake. Both need the matching patched firmware OTA. The SDK ABI remains
1.3. See the SDK's `docs/abi-1.4.md` and `docs/recon.md` for the firmware requirements.

## Loop

```bash
make new NAME=my-app     # copy of templates/native-app; a game: TEMPLATE=apps/vibration-lab
make test APP=my-app     # host unit tests
make sim APP=my-app      # simulator window: canvas apps only
make build APP=my-app    # target/my-app.wp2app
make settings APP=my-app # its settings page on the phone, in the browser; made if missing
make check               # store.toml / store.md
```

- **The simulator has no LVGL** (`lv_submit` returns `-95`), no widget card of either kind, no page and no watch face
  (`on_page()` is `false`, no `AOD` event): a face is checked in the emulator (the SDK's `tests/test_face_app_e2e.py`). An
  LVGL app is tested by host tests of its batch builder (each batch validates against the loader's checker) and in
  the emulator. The simulator is not a reason to pick canvas.
- `make build` needs `resvg`, `llvm-objcopy` (rustup `llvm-tools`) and a C linker; `make doctor` lists what is missing.
- Emulator and watch targets (`emu`, `run`, `list`) need `CMF_WATCH_UTILS`, `STOCK_NOR` and `WP2_NETSIMD`: README.md.

## Skills

Step-by-step recipes in `.claude/skills/` (plain Markdown, any agent can follow them):

- `watch-app`: a new app or a change to one, from choosing its surfaces to the PR.
- `sdk-update`: move `WP2_APPS_REV` to a newer cmf-watch-sdk and teach this file what it brought.

## Hard rules

1. No writes to a physical watch (`make run ADDRESS=…`, `remove`, firmware) without the owner's explicit yes.
   The simulator and the emulator are fine.
2. No prebuilt `.wp2app`, `.bin`, ELF or firmware in commits; no personal data (MAC, serial, pairing secret, keys,
   GPS tracks, notification text). Placeholder MAC: `AA:BB:CC:DD:EE:FF`.
3. Nothing from cmf-watch-utils (AGPL-3.0) is copied here; this repository is MIT.
4. One app per PR. Every change to an app raises `version` in its `store.toml`, or CI fails (a change to
   `settings.html` alone doesn't). An SDK bump is a PR of its own.
5. The app stays inside the `Api` table: nothing keeps the motor, the screen or a sensor on after it exits.

## Apps that talk to a phone

Watch side: `send`/`recv` and the `MESSAGE` event (`app-guide.md`, section 4, with its protocol design rules).
Treat every message as untrusted: anyone in BLE range can read the pairing secret and send messages. For the same
reason nothing personal goes over the channel: no names, event or message titles, locations. Send counts, flags,
times of day.

**Owner-approved exception:** `music-controller` may transfer the current media notification's title, artist, and a
low-resolution artwork thumbnail to its own watch face. This exception is scoped to that app and method; keep all other
apps on the default non-personal rule. Parse the transferred values as untrusted, bound their lengths, and do not
persist them in the watch's app storage.

Phone side, next to the Nothing X app on the same phone: the channel key K (`abi-1.4.md`, "Writing a host"). No
bind, no "Paired" popup, Nothing X keeps working. What exists today:

- The watch needs the stub with K (`fw-wp2.bin` from 2026-11-13 or later, by OTA) and a loader from 2026-11-13 or
  later. Stock firmware has no channel at all.
- Host implementations: Python (`wp2apps.channel.Channel(channel_key=True)`, Mac) and FMC Companion (below), iOS
  and Android. The Android one (a second GATT client next to Nothing X) is not yet tried on a real watch.
- A Mac and a phone can't both be connected: the watch takes one central.

An app that needs a companion says so under `## Requirements` in `store.md`, naming the companion and where to get
it.

### FMC Companion

The phone app for the watch and fmc.tools, MIT, iOS (SwiftUI) and Android (Compose):
[fmctools/companion](https://github.com/fmctools/companion). It reads the App Loader state over K next to Nothing X,
browses the FMC catalog, installs watch faces (Nothing X closed first), updates the App Loader, and answers watch
apps' requests for phone services (below). Its Apps tab lists the apps on the watch with a switch per service each
asked for.

What a watch app can count on from the companion: [docs/companion.md](docs/companion.md). That covers the Apps tab,
an app's settings page on the phone (`apps/<name>/settings.html`, `figos/<id>/settings.html`: what can't be typed on the watch),
one BLE link with several sessions, iOS background limits (about 10 s per wake), why there are no web modules, and
building your own companion.

**Phone services.** The spec, and the only source of truth for byte layouts, is
[`docs/miniapp-rpc.md`](https://github.com/fmctools/companion/blob/main/docs/miniapp-rpc.md) in the companion repo
(`gh api repos/fmctools/companion/contents/docs/miniapp-rpc.md -H "Accept: application/vnd.github.raw"`); read it
before writing an app that uses one. Its encodings are pinned by `ios/WireKit/Tests/WireKitTests/rpc-vectors.json`
there.

Don't hand-roll `R1Q`: use **`crates/companion-rpc`** (`companion-rpc.workspace = true` in the app's `Cargo.toml`). It
builds every request below (multi-part ones too), reads replies, collects a result's records with retry and back-off
(`Call`) and decodes each method's records; `tests/vectors.rs` checks it against a copy of `rpc-vectors.json` (copy it
again when the spec changes). `make test` runs it. Worked examples: `apps/calendar` (`src/model.rs`), `apps/reminders`
(`src/model.rs`: a list call and a write call side by side, cache, pending writes).

| Method | Id | Cap | Platform | Returns / does |
|---|---|---|---|---|
| `caps` | `0x01` | none | both | the method ids this app may call now: tells "allow on your phone" from an empty result |
| `calendar.events` | `0x10` | `calendar` | both | events for 1-7 days from today: day, start, duration, flags, RGB565 colour, title |
| `reminders` | `0x11` | `reminders` | iOS | open reminders (≤ 20): id, due day and minute, flags, list colour, title |
| `reminders.complete` | `0x12` | `reminders` | iOS | marks one done |
| `reminders.lists` | `0x13` | `reminders` | iOS | the lists (≤ 20): id, open count, flags, colour, name; `reminders` takes a list id to answer for one. An older companion answers `BAD_REQUEST` |
| `location` | `0x20` | `location` | both | lat/lon in 0.1°, fix age, locality name |
| `weather` | `0x30` | `weather` | both | now, the next hours (up to 24: temperature, code, precipitation chance, night) and up to 7 days. Hours need a companion of 2026-11-20 or later: an older one answers `BAD_REQUEST` (Android) or without the hourly record (iOS), so ask again with `hours` 0 and show no hours |
| `http.get` | `0x40` | `http:<host>` | both | status, length, body (≤ 2048 B) of an `https://` GET |
| `http.request` | `0x41` | `http:<host>` | both | any method with a body (multi-part), the same reply |
| `notifications` | `0x50` | `notifications` | Android | the notifications shown now (≤ 10) |
| `notify` | `0x51` | `notify` | both | posts a notification on the phone (1 per 10 s), optionally "find my phone" |
| `storage.get/put/delete` | `0x60`-`0x62` | none | both | the app's own key/value store on the phone, 64 KiB |
| `phone.battery` | `0x70` | none | both | level and plugged |
| `media.now_playing`, `media.control` | `0x80`, `0x81` | `media` | Android | the playing track; play/pause/next/previous |
| `job.set`, `job.delete` | `0x90`, `0x91` | the job's request's | both | the phone runs a request every N min while the app is closed and `PUSH`es the result into its widget or start blob (stub 8, below) |

A method the phone's OS can't do answers `UNAVAILABLE` and `caps` never lists it: reminders on Android, notifications
and media on iOS. Both companions implement every method. Only `calendar.events` is tried on a real watch; `reminders` and
`reminders.complete` ran in the emulator against a fake phone (`apps/reminders`), the rest have no watch app, so expect
to find the first bugs.

How it works and what it can't do:

- RPC rides on app messages: every message starts with `R1`, then `Q` (request, watch → phone:
  `R1Q id method args`) or `A` (reply: `R1A id status index total record`). Other prefixes stay the app's own. A
  result of N records comes as N messages; empty or an error is one message with `total` 0. A request too big for one
  message (`http.request`, `storage.put`, `job.set`) goes as up to 9 parts; the phone answers after the last.
- The watch pulls: the phone answers the running app only, and nothing is pushed to a closed app (except a job's
  result, stub 8). Replies carry no link-level request id: ignore replies whose `id` is not your latest.
- Statuses: 0 `OK`, 1 `BAD_REQUEST`, 2 `DENIED` (the user said no, or the OS permission is off), 3 `UNAVAILABLE`
  (no fix, no network, timeout, not on this OS), 4 `ASK`, 5 `TOO_LARGE`. No answer at all (phone asleep, out of range,
  companion not running, often on iOS): show the cached copy from `store` and ask again after 3 s, then less often.
- **Allow on your phone.** Grants are per app package. The first call of a method returns `ASK` and the phone posts a
  notification (once a day per app and cap); show "Allow … in FMC Companion on your phone" and ask again every ~10 s.
  The user allows or denies on the app's page in the companion's Apps tab; after that `DENIED` means "turn it on
  there" (say where), and no new notification comes.
- Limits: a message is 1-128 bytes, a record ≤ 121; 4 messages in the inbox and the outbox, so drain `recv` every
  loop and pace multi-part sends. The phone answers within 8 s (iOS gives it about 10 s per wake). Text fields are
  UTF-8, ≤ 64 bytes; the watch font has ASCII and Cyrillic only, anything else draws as `?`. Times are the phone's
  local day + minute, no zones.
- Personal data: K is readable by anyone in BLE range. Calendar and reminder titles and notification text are off by
  default (records come with flag bit 2 and an empty title; show "busy" / "Reminder"); a per-app "Show text on the
  watch" switch turns them on. Location is 0.1° only. Event locations, attendees and notes are never sent. A watch
  app sends nothing personal either: ids, counts, flags, except for the scoped `music-controller` artwork/track-text
  exception described above.

**What needs a newer watch.** Patched firmware **stub 8** (published 2026-11-19 as `1.0.0.73-wp2.11`, by OTA) with the
loader of 2026-11-19 brings 16 app slots instead of 8 and `PUSH`, which `job.set` needs to refresh a widget or start
blob in the background; on an older stub the phone runs the job and drops the result. The order of apps in the Apps
menu is the user's, set in FMC Companion; an app can't change it.

**Stub 10** with its loader (cmf-watch-sdk #23, merged, no loader release yet) draws v2 widget records (the columns card), takes
them by `PUSH` too, and accepts a package with a widget icon trailer (`docs/app-icons.md` in the SDK). Stub 9, the one
watches run now, is the watch face bootloop guard and has none of it: it refuses a package with the trailer at `END`
and v2 records. A host installing on a stub below 10 must cut the trailer off; anything that checks a package for its
exact header length (a store, an installer) refuses one with a trailer until it learns it.
