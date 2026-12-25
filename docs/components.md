# Native components

An app is built from the components on this page, so that every app looks like the watch and nobody designs a list
row twice. They are in [`crates/cmf-look`](../crates/cmf-look) and draw with the watch's own LVGL and fonts. The
numbers behind them are in [ui-style.md](ui-style.md).

## The rule

- An app uses these components. It doesn't create LVGL objects, set LVGL styles, open or ship fonts, or draw its own
  pixels.
- The exceptions are screens that are a drawing. They say so in `store.toml`:

  | `custom_ui =` | For |
  |---|---|
  | `"game"` | a game, its menus included |
  | `"face"` | a watch face |
  | `"drawing"` | sketching, a map, a chart or an animation redrawn every frame |

  Wanting another look isn't one of them. A reviewer checks that the reason is true.
- CI checks this for every new app (`scripts/store native`; `make check` runs it too). Apps that were in the store
  before the rule keep their interface until someone moves them.
- A component is missing? Add it to `crates/cmf-look` with a line in its test and in this page, in a PR of its own.

## Start

`make new NAME=my-app` copies [`templates/native-app`](../templates/native-app): a list with a value, a switch and a
reset that asks first, its saved state and its tests. A game starts from the canvas template instead:
`make new NAME=my-game TEMPLATE=apps/vibration-lab`.

```rust
use cmf_look::{self as look, Batch, LvError, WHITE};

look::font(&mut b)?;                       // the four fonts, once, in a batch of their own
b.submit(&lv)?;

let accent = look::accent(api);            // the user's color; ask again on RESUME
look::theme(&mut b)?;                      // first in the first screen's batch
let (list, bar) = look::titled_list(&mut b, "Timer", accent)?;
let (card, _, value) = look::value_row(&mut b, list, "Length", "5 min")?;
b.submit(&lv)?;                            // the screen appears

b.text(value, "10 min")?;                  // later: only what changed
b.submit(&lv)?;
```

A batch holds 2048 bytes. A row takes 200 to 500, so submit after every four or so.

## Screens

| Component | What it is | Use it for |
|---|---|---|
| `titled_list(b, text, color)` | a list the crown scrolls, with the round scroll bar and a title | almost every screen. The title is `accent` on the first screen, `WHITE` on a sub-page |
| `list(b)` | the same without a title | a screen whose first card says what it is |
| `layer(b)` | an empty black screen; place its children with `b.align` | a picker, a countdown, a ring |
| `Live` | a caption over a big number the crown changes | a score, a counter |
| `confirm(b, question, accent)` | the question, an X and a check | before anything that can't be undone |
| `empty(b, layer, glyph, text)` | a circle with a glyph and a line under it | nothing here yet; with `Glyph::Alert`, an error |
| `pager`, `hpager` | full-screen pages with dots, vertical or horizontal | two to five read-outs of equal weight |
| `music` | the stock music page | phone music controls |
| `show(b, (root, bar), on)` | hides a list or brings it back with the crown | going to a sub-page and back; `b.del(root)` removes the sub-page |

![A titled list](components/list.png) ![Confirm](components/confirm.png) ![Empty](components/empty.png)

## Rows of a list

| Component | What it is | Use it for |
|---|---|---|
| `row(b, list, name)` | one line | opening a page that has no value to show |
| `value_row(b, list, name, value)` | a name, its value in grey under it | a setting or a page with a state |
| `icon_row(b, list, icon, name, value)` | the same with a 44 px icon | a menu of different things |
| `switch_row(b, list, name, on)`, `set_switch` | a name and a switch | on or off. The whole card is the target |
| `slider_row(b, list, name, text, (min, max, value), accent)` | a name, a value and a slider | a value set by feel: volume, brightness |
| `action_row(b, list, name, accent)`, `set_action` | a card filled with the accent | the screen's main action. One per screen |
| `delete_row(b, list, name, value, accent)` | a name in the accent | delete, reset. Its tap opens `confirm` |
| `button_row(b, list, name)` | a lower card, its name centred | Back, Cancel or More, as the last row |
| `fact(b, list, name, value)` | two lines, no card | something to read |
| `note(b, list, text)` | grey text over several lines | an explanation, up to 128 bytes |

A long name ends in dots. An icon is a 44×44 `bitmaps/name.png` on the card's color; at most 8 images, button glyphs
included, exist at once.

![Rows](components/rows.png) ![Slider and action](components/slider.png) ![Delete, fact and note](components/notes.png)

## On a layer

| Component | What it is | Use it for |
|---|---|---|
| `caption(b, layer, text)` | a grey line at the top | what the screen is about |
| `big_text(b, layer, text, w)` | 48 px text, centred, wrapped | a message read from a distance |
| `Readout` | a number in the stock's round dots | a countdown, the value a picker sets |
| `Digits` | dot digits, one of them turned by the crown | an amount set digit by digit |
| `roller(b, layer, w, options, at, accent)` | a column of choices | hours and minutes, a short list of words |
| `ring(b, layer, side, width, percent, accent)` | a ring from 12 o'clock | progress towards a goal, time left |
| `progress(b, layer, w, percent, accent)` | a bar | a transfer, a level |
| `round(b, layer, x, fill, glyph)` | a round button; `x` is `ROUND_LEFT` or `ROUND_RIGHT` | a pair at the bottom: stop and go |
| `pill(b, layer, fill, glyph)` | a wide button at the bottom | the only button of a picker |

![Ring and progress](components/ring.png) ![Rollers and a pill](components/roller.png)
![Readout and round buttons](components/readout.png)

Buttons take `Fill::Accent(accent)` for the main action and `Fill::Grey` for the rest. Their glyphs are `Cancel`,
`Confirm`, `Plus`, `Minus`, `Back`, `Next` and `Alert`. Declare how many different ones the app shows with
`cmf_look::glyph_slots!(n)` in `main.rs`; a wrong number fails the host test of that screen.

## Taps, values and the crown

- Give every event to one `Taps`. `taps.event(&e, api.now())` answers with the card or button that was tapped.
- When a tap opens or closes a screen, call `taps.screen_changed(api.now())`: the second tap of a double tap then
  doesn't hit the new screen. On `BUTTON` and `PAUSE` call `taps.cancel()`.
- `changed(&e, slider)` gives the new value of a slider or a roller.
- The crown scrolls the list that was made last. After closing a layer, give it back with `b.knob(list)`.
- A `CROWN` event while a list is up means that the App Loader took the crown as the app opened. Answer it with
  `b.knob(list)`, as the template does, or the crown won't scroll the first screen.

## Colors and text

- Colors come from the kit: `WHITE`, `GREY` and the accent. The accent is `look::accent(api)`, never a constant.
  Text in it goes through `accent_text`, so that a dark accent stays readable.
- Sentence case, short, no period at the end of a row. A number and its unit have a space: "239 KiB".
- The watch's font has Latin (ASCII) and Cyrillic letters only.

## Check it

The simulator has no LVGL. Test every screen's batch against the loader's checker, as
`templates/native-app/src/view.rs` does, then look at it in the emulator ([ui-style.md](ui-style.md), section 8).
