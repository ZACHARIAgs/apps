Watch Replies X shows the notifications that reach your phone on the watch, and sends your answer back to the same
notification. Answer with one tap on a quick reply, or type your own reply on the watch keyboard.

It is a companion to the Android app of the same name, which listens to your notifications (WhatsApp, Telegram, SMS,
and any other app you allow), sends each new message to the watch, installs or updates this app on it, and sets the
language of both the phone app and the watch.

**What the watch does**

- A new message opens the **alert screen**: the sender, the app, the message and three quick replies. Tap a quick
  reply to send it at once, **Type reply** to write your own, or **Show message** to go to the main screen.
- The **main screen** has the clock, the app badge and sender name with arrows to older and newer messages, the
  message card, a big **Type reply** button and six quick replies. Turning the crown or tapping an arrow moves between
  the messages from the phone session.
- **Type reply** opens the keyboard: in Persian it has four tabs (Persian, English QWERTY with Shift, Persian and
  English digits, and eight emoji); in every other language it has three tabs (Latin QWERTY, Latin digits, emoji).
  The reply is sent to the notification it answers.
- The **history** button under the main screen lists the last six messages, newest first, four on a screen. Tap one to
  open it and answer it.
- **Settings**: six colour themes (night, ocean, emerald, violet, sunset, mono) and vibration on or off. They are
  saved on the watch. The same theme and vibration can be set from the phone app; the language comes from the phone
  app.
- A **PING/PONG** heartbeat keeps the link between the phone and the watch checked; a red dot shows when the phone is
  not connected.

**You choose the language in the phone app**

The phone app has one language card with ten languages: Persian, English, Chinese, Russian, Spanish, Arabic, Hindi,
French, German and Turkish. When you pick one, the phone app and the watch both use that language: every screen of
the phone app, the watch screens, the six default quick replies, the test message and the logs.

The watch draws Persian and English with its own fonts. For the other eight languages, the phone draws each of the
31 user-interface labels with the phone's own system font into a small black-and-white picture (at most 640 bytes)
and sends it in 96-byte chunks; the watch asks for the labels it needs, keeps up to eight of them cached, and shows
the label as soon as it arrives. Quick replies in any language work the same way as message text: text when the watch
font can draw it, a small picture when it cannot.

**Messages in any language**

The watch's own fonts cover Persian, English and a few symbols. When a message has text the watch cannot draw —
Chinese, Japanese, Korean, Russian, Greek, Hebrew, Hindi, Bengali, Tamil, Spanish and other accented Latin, and so on —
the phone renders the text with the phone's own system fonts into a small black-and-white picture and sends it to the
watch, which draws it in the message card. Sender names the watch fonts cannot draw are written in Latin letters
(similar-sounding transliteration). Quick replies can also be written in any language in the phone app; the watch
shows them as text when it can and as small pictures when it cannot, and tapping one sends it.

A picture message takes up to 44 Bluetooth frames (about 6 KB) and arrives over a few seconds; an old message opened
from the history is requested from the phone again (the phone keeps the last 16). The watch shows
**Loading message… / در حال گرفتن پیام…** until it arrives. Long messages show four lines on the main card and three on
the alert card, with an ellipsis; the full text is still what the phone received.

**What stays on the device**

Messages, replies and history live only in the watch's memory while the app is open; nothing is uploaded anywhere by
the watch app. The phone app keeps the last 16 rendered pictures in memory to answer history requests. Message text
travels between the phone and the watch over their Bluetooth connection.

## Requirements

- The [patched firmware](/firmware) and the [App Loader](/firmware).
- The **Watch Replies X phone app** (Android 12 or newer, `watch-replies-x-phone.apk`) from
  <https://github.com/b69819537-cyber/watch-replies-x>. It is not FMC Companion: it is the app that reads the notifications,
  sends messages to the watch, carries the quick replies and installs this app. Give it notification access and let it
  run in the background.
- Languages in the phone app: Persian, English, Chinese, Russian, Spanish, Arabic, Hindi, French, German and Turkish.
- Typing on the watch itself is Latin (and Persian when Persian is selected); received messages, quick replies and the
  watch interface follow the language selected in the phone app.
