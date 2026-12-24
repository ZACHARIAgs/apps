# Settings page components

A settings page is what can't be typed on the watch: an address, a token, a list, a choice. It's one file,
`apps/<name>/settings.html` or `figos/<id>/settings.html`, that FMC Companion opens from the app's page. What a page can
do and how it reaches the phone: [companion.md](companion.md#a-settings-page).

**Build it from the kit.** You write the fields; the kit has the look of FMC Companion, in light and dark, and does the
loading, checking and saving. CI refuses a new page without the kit or with styles of its own.

![Every component, light and dark](components/settings.png)

## Start

```bash
make settings APP=my-app   # makes settings.html if there is none, opens it in the browser with a pretend phone
make settings              # every component on one page
```

Run it again after an edit. The pretend phone refuses what a real one does (keys, lengths, a token given to `set`) and
forgets everything on reload.

A page can load nothing, so the kit is copied into it, between `<!-- kit … -->` and `<!-- /kit -->`. Leave that part
alone: `make settings` writes it, from [`templates/settings.html`](../templates/settings.html). Your markup goes above
it, your script (if you need one) below.

```html
<title>Before I Go</title>
<form>
  <section>
    <h2>Things to check</h2>
    <div>
      <label>One per line <textarea name="items" rows="6" data-lines="10" data-bytes="28"></textarea></label>
    </div>
    <p>Up to 10. Leave it empty for the built-in list.</p>
  </section>
  <button>Save</button>
</form>
```

That's a whole page. `<title>` is the app's name. A `section` is a card: `h2` its title, `div` its rows, `p` the note
under it.

Buttons and switches are in the companion's yellow. For the app's own color, put the main color of its `icon.svg` on the
form: `<form data-accent="#D97757">`, six digits. The kit picks black or white for the text on it.

## Fields

Each is one `<label>` in a card: the label's text, then the field. **`name` is the storage key** the watch reads with
`storage.get`. The value in the HTML (`value`, `checked`, `selected`) is the default: it shows while nothing is stored,
or when what's stored isn't one of the choices.

| Component | Markup | Stored as |
|---|---|---|
| Text | `<input name="title" data-bytes="24">` | the text, trimmed |
| Address | `<input type="url" name="url">` | an `https://` address without `#…`; user names and passwords are refused |
| Secret | `<input type="password" data-header="Authorization" data-prefix="Bearer " data-for="url">` | nothing: it goes to `fmc.setHeader`. **It has no `name`** |
| Number | `<input type="number" name="goal" min="1" max="99" value="8" inputmode="numeric">` | `8` |
| Time | `<input type="time" name="at" value="09:00">` | `09:00`, always 24-hour |
| Menu | `<select name="days"><option value="3" selected>3 days</option>…</select>` | the option's `value` |
| Choice | `<input type="radio" name="clock" value="24" checked>`, a label each, in a card of their own | the `value` picked |
| Switch | `<input type="checkbox" name="buzz" value="1" checked>` | `value` when on, `0` when off (`data-off` changes it) |
| Slider | `<input type="range" name="volume" min="0" max="100" value="40" data-unit="%">` | `40` |
| Color | `<input type="color" name="color" value="#ff4419">` | `#ff4419` |
| List | `<textarea name="items" rows="6" data-lines="10" data-bytes="28">` | one item a line, without blank lines and double spaces |

- `data-bytes`: the most the watch takes, in UTF-8 bytes; in a list, per line. Copy it from the app's parser. Without it
  the limit is the phone's 512, which a whole list has to fit in too.
- `required`, `min`, `max`, `step` and `pattern` work as in any HTML form. For `pattern`, put the sentence to show in
  `title`.
- An empty field deletes its key.
- Secret: `data-for` names the address field its host comes from; for a fixed server use `data-host="api.example.com"`.
  A typed `Bearer ` isn't doubled. An empty field keeps the saved secret, and says "Saved".
- Menu for more than about four choices, Choice for fewer.

## Buttons, facts and messages

| Component | Markup |
|---|---|
| Save, one per page | `<button>Save</button>` |
| The main action that isn't Save, such as a sign-in | `<button type="button" id="login" class="main">Sign in</button>` |
| Another action | `<button type="button" id="test">Test the connection</button>` |
| One that deletes | `<button type="button" id="clear" class="delete">Clear the list</button>` |
| A fact in a card | `<p id="who">Not signed in.</p>` in place of a `label` |
| What few people need | `<details><summary>Use a gist instead</summary> … </details>`, around whole sections |
| Rows that come and go | `<div id="steps" hidden> … </div>` around sections and buttons |

The kit writes the messages under Save, or where you put an `<output></output>`: what's wrong, with the field marked, or
that it's saved. `data-saved="…"` on the
form replaces "Saved. The watch reads it when … opens.". The note about Bluetooth is the kit's too.

## Your own script

Most pages need none. After the kit:

```html
<script>
  // a check of your own: throw a sentence, or return the value to store
  settings.check.url = v => v.replace(/\/+$/, "")

  // a button: the text returned is shown, and so is the reason when it throws
  test.onclick = () => settings.run(async () => {
    const r = await fmc.request("GET", await fmc.get("url"))
    if (r.status != 200) throw new Error(`The server answered ${r.status}.`)
    return "It works."
  })
</script>
```

- `settings.load()` reads the fields again after your script changed the store.
- `settings.loaded = async () => …` runs after every read: when the page opens and after Save. Set up what isn't a field
  there. The text it returns is shown, in place of "Saved…" too, so it can try the address that was just saved.
- `settings.say("Checking...")` shows a message while something runs.

[`claude-usage`](../apps/claude-usage/settings.html) uses all of it: a sign-in in steps, and a test of every address.

## Something is missing

Add it to the kit in `templates/settings.html`, to `templates/settings-gallery.html` and to this page, then run
`make settings`: it copies the kit into every page that has one. A merge puts those pages on people's phones at once, so
open them all first. The pages from before the kit keep their own styles until someone moves them.
