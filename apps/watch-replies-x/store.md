# Watch Replies X

Read the notifications of your phone on the CMF Watch Pro 2 and answer them from the watch with one tap.

Watch Replies X shows the app name, the sender and the text of a new message on the watch, with six quick replies
below it. Tap a quick reply to send it back to the phone; the phone delivers it through the notification's own reply
action, or copies it to the clipboard when the app has none. The app keeps the last six messages, so an older one can
be answered again from History, and it vibrates on a new message (switch it off under Settings).

The screens are built from the stock watch components (`cmf-look`): the watch's own lists, cards, switch and confirm
sheet, in the watch's look and accent colour. The watch app speaks English and shows text in the letters the watch
font has: Latin and Cyrillic. The phone app sends other scripts (Persian, Arabic, Chinese, Hindi and so on)
transliterated to Latin letters.

The watch app works with its own Android phone app, Watch Replies X, not FMC Companion:
https://github.com/b69819537-cyber/watch-replies-x

## Requirements

- CMF Watch Pro 2 with the patched firmware and the App Loader (the current one from the store's firmware shelf, one
  that runs the native apps such as Storage)
- The Watch Replies X phone app (Android 12 or later) on the paired phone, with notification access allowed
- The phone app sets the quick replies, the language and vibration; the watch keeps only the vibration switch

## Notes

- Quick replies are set in the phone app (six for the chosen language).
- The watch app has not been run in the emulator or on a watch. It is checked with the pinned SDK: `cargo check`
  for the watch target and the host tests (phone frames, text cleaning, and every screen's batches against the
  loader's own checker).
