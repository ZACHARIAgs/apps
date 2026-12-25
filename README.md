# CMF Watch Pro 2 apps

Community apps for the CMF Watch Pro 2, as listed in the [FMC store](https://fmc.freethinkel.dev/apps). Each app is a
Rust crate under `apps/`, built with [cmf-watch-sdk](https://github.com/cmf-tech-community/cmf-watch-sdk). Open a pull
request with yours; once it's merged, CI builds it and publishes it to the store.

An app runs on a watch with the patched firmware and the App Loader, both on the store's
[firmware shelf](https://fmc.freethinkel.dev/firmware). [figOS apps](#figos-apps), in `figos/`, run on a watch with
the figOS firmware instead.

The apps are in the [store](https://fmc.freethinkel.dev/apps) and under [`apps/`](apps), each with its `store.md`.
This README doesn't list them: a new app needs no change here. Good starting points:
[`vibration-lab`](apps/vibration-lab) (the canvas template), [`ui-gallery`](apps/ui-gallery) (the stock
widgets) and [`sky-hop`](apps/sky-hop) (a game).

## Make your own app

You need git, [uv](https://docs.astral.sh/uv/), [Rust](https://rustup.rs) with
`rustup target add thumbv7em-none-eabi` and `rustup component add llvm-tools`, and
[resvg](https://github.com/linebender/resvg) for the icon. `make doctor` tells you what's missing.

```bash
make new NAME=my-app        # apps/my-app, a copy of templates/native-app
make test APP=my-app        # its host unit tests
make sim APP=my-app         # run it in a window on your computer (canvas apps, not LVGL yet)
make build APP=my-app       # target/my-app.wp2app
```

The first `make` fetches cmf-watch-sdk at the commit the Makefile pins into `.sdk/wp2-apps`: the SDK crates, the
simulator and the packaging tools all come from there, so everyone builds the same bytes.

Then write the app. [docs/app-guide.md](https://github.com/cmf-tech-community/cmf-watch-sdk/blob/main/docs/app-guide.md)
in cmf-watch-sdk is the manual: the app model, the `Api` table, the stock look (`cmf_wp2_app::stock`), storage, the phone
channel, budgets. The apps here are worked examples of it.

- The crate name is the package name and the store's key: 1–23 lowercase letters, digits, `-` and `_`. It can't
  change later.
- `icon.svg` (96×96 viewBox) is the watch menu's icon and, rendered at 288 px, the store's. Images it references are
  resolved next to it. Style: [docs/app-icons.md](https://github.com/cmf-tech-community/cmf-watch-sdk/blob/main/docs/app-icons.md).
- `widget-icons/NN-name.svg` (40×40 viewBox, optional, at most 16) are the icons of a columns widget card (patched
  firmware stub 10); the build packs them behind the app, and their order in the file name is the index the app uses.
- Build the screens from the native components in [docs/components.md](docs/components.md). LVGL directly, a canvas or
  a font of your own is for games, watch faces and drawings; such an app says so in `store.toml` with `custom_ui`, and
  CI turns down a new app that doesn't. A game starts with `make new NAME=my-game TEMPLATE=apps/vibration-lab`.
- What can't be typed on the watch (an address, a token, a list) goes on a settings page on the phone: `make settings
  APP=my-app` makes one and opens it in the browser. You write the fields, the kit does the rest:
  [docs/settings.md](docs/settings.md).

### In the emulator or on a watch

The emulator comes from [cmf-watch-utils](https://github.com/arnav-kr/cmf-watch-utils), which isn't part of this
repository: set `CMF_WATCH_UTILS` to a checkout with its `runtime/`, `fixtures/` and the stock firmware dump, and
`STOCK_NOR` to a stock NOR image. Installing into the emulator also needs Android's `netsimd` (`WP2_NETSIMD`).

```bash
make emu HCI_PORT=7000                  # stub firmware + App Loader, booted in the emulator
make run APP=my-app HCI_PORT=7000       # build, install the loader if missing, install the app
make list HCI_PORT=7000                 # what's installed; make remove SLOT=N HCI_PORT=7000
make run APP=my-app ADDRESS=<watch>     # the same on your own watch (address from `make scan`)
```

Everything you install on your watch is at your own risk.

### Talking to a phone

An app can exchange short messages with a phone or a Mac (app-guide.md, section 4). On the phone side,
[FMC Companion](https://github.com/fmctools/companion) (iOS and Android) works next to Nothing X and answers apps'
requests for phone services: the calendar, reminders (iOS), location, weather, HTTPS requests, notifications and the
music player (Android), a notification on the phone, storage, the phone's battery, and background jobs that refresh
a widget while the app is closed (patched firmware stub 8, `1.0.0.73-wp2.11`, or later). The user allows each one per
app in the companion. [docs/companion.md](docs/companion.md) lists them with what each needs and what an app can
count on; [`crates/companion-rpc`](crates/companion-rpc) builds the requests and reads the answers, so an app never
deals with the byte layouts in
[docs/miniapp-rpc.md](https://github.com/fmctools/companion/blob/main/docs/miniapp-rpc.md).
[`apps/calendar`](apps/calendar) and [`apps/reminders`](apps/reminders) use it. Never send personal data over the
channel: anyone nearby can read it.

## Publish it

Add two files next to `Cargo.toml`:

`store.toml`, the listing:

```toml
name = "My App"                       # the store's title, at most 60 characters
summary = "What it does, in one line" # at most 140
version = "0.1.0"                     # MAJOR.MINOR.PATCH, each part at most 999
author = "Your Name"                  # at most 60
screenshots = ["shots/main.png"]      # optional, at most 8; png, jpeg, webp or svg, 2 MB each
```

`store.md`, the app page: Markdown, at most 8000 characters. Say what the app does, then what it needs under
`## Requirements` (the patched firmware, the App Loader, a companion app). Links like `/firmware` point into the store.

`make check` validates both. Open a pull request; [CONTRIBUTING.md](CONTRIBUTING.md) says what a review looks at.

### How an update reaches the store

Only through a pull request that raises the app's `version`:

1. **Pull request.** CI fails if an app's files changed but its `version` didn't go up from `main` (a version never
   goes down; a new app can start anywhere). It builds and tests every app the PR touches and attaches the packages
   to the run as the `store-apps` artifact; try yours before asking for a review.
   A change to `settings.html` alone needs no new version and builds nothing: FMC Companion reads that page from
   `main` ([docs/companion.md](docs/companion.md)).
2. **Merge to `main`.** CI publishes every app whose `version` is above the store's (or that the store hasn't got),
   so one a failed run missed goes out with the next merge. Nothing else publishes: not a rebuild, not an SDK bump,
   not a `store.md` edit without a new version.
3. **The store** refuses a version lower than the one it has, and a new package under the same version. A new app
   is listed right away; hiding or showing one is done in the store's admin, not here.
4. **Removing an app.** Delete its folder in a pull request; the merge deletes it from the store, downloads count
   included. Only the app's author (who added its `store.toml`) or a maintainer may: CI fails otherwise. More than one gone in one push stops CI instead (a broken checkout looks the same).

The `.wp2app` header's version number is derived from `version` (`major << 20 | minor << 10 | patch`). Everything in `store.toml`, `store.md`, the icon and screenshots is the listing: a
field or file removed here is removed from the store with the next version.

## figOS apps

[figOS](https://github.com/fmctools/figOS) is an alternative firmware for the Watch Pro 2. A watch with figOS takes
figOS apps only, and a watch without it takes none. A figOS app is one C file written against figOS's
[`tools/wasm/figos_app.h`](https://github.com/fmctools/figOS/blob/wp2/tools/wasm/figos_app.h), built to WebAssembly
and packed as a `.wp2app` of kind `wasm`. [`figos/tally`](figos/tally) is the example.

```
figos/<id>/
  <id>.c        FIG_APP("<id>", "Name", "RRGGBB", "icon"); then the callbacks (figos_app.h)
  store.toml    the listing, as for any app
  store.md      the app page; `## Requirements` says it needs the figOS firmware
  icon.svg      the store's icon (96x96 viewBox); on the watch figOS draws FIG_ICON's artwork, else the manifest's icon
  test.c        optional: what `make test` runs on the computer, the app's C with a fake figOS (figos/claude-limits)
```

- The id is the folder's name and the store's key: 1–15 lowercase letters, digits, `-` and `_`, and not the name of
  an app in `apps/`. `make check` refuses anything else.
- `make build APP=<id>` fetches figOS's `tools/wasm` at `FIGOS_REV` (the Makefile) into `.sdk/figos`, installs
  wasi-sdk with figOS's `get-wasi-sdk.sh` (into `~/.figos-cache/wasi`, or set `WASI_SDK`), builds
  `target/figos/<id>.wasm` with its `build.sh` (`-Wall -Werror`), refuses a module that imports anything figOS
  doesn't have (`printf`, for one), and packs `target/<id>.wp2app`. `make test APP=<id>` does the same.
- To try it, install the `.wasm` in figOS's simulator (`bin/figos install`, figOS's AGENTS.md, "An installable app").
- Publishing is the same as for any app: a pull request, a version raised with every change, CI builds it and the
  merge publishes it. The store lists it for figOS watches only.

## Maintainers

- **SDK bump:** change `WP2_APPS_REV` in the `Makefile`, `make build && make test`, open a PR. CI rebuilds every app
  but publishes none; raise an app's version in the same PR to ship it rebuilt. `FIGOS_REV` (figOS's `tools/wasm`
  for figOS apps) moves the same way.
- **Publishing by hand:** Actions → Store → Run workflow, with the apps and a dry run (the default), which asks the
  store what would change and saves nothing.
- The publish job sends each package to the store's `POST /api/store/publish` with the `STORE_PUBLISH_TOKEN` secret;
  `STORE_URL` is a repository variable. The token can only create, update or delete app listings.

## License

MIT. Contributions are accepted under the same license.
