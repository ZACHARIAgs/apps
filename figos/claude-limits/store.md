How much of your Claude plan's limits is used: the 5-hour session and the week, a ring for each, and how long until it
starts over. A limit changes colour from 75%. Tap the screen to ask again.

Sign in to Claude on your phone, and the phone asks Anthropic for the numbers when you open the app and every 5 minutes
while it's open. The last answer is kept, and the watch says how old it is.

## Setup

1. In FMC Companion, open Claude Usage's page, then Settings, and tap **Sign in to Claude**.
2. Copy the link, open it in your browser and sign in.
3. Copy the code Claude shows, paste it in Settings and tap **Done**.

When FMC Companion asks, allow the requests to `platform.claude.com` (the sign-in) and `api.anthropic.com` (the
numbers).

The app asks the way Claude Code does. Anthropic doesn't document this for other apps, so it may stop working.

Settings also tells the watch your phone's time zone, for the times the limits start over. If the watch says **Check
time zone**, after a flight for example, open that page once.

## Without signing in

Claude Code on your computer can put the numbers in a secret gist on your GitHub instead, and the watch reads the gist
through your phone. They change only after Claude Code's next answer. The script and its setup are those of
[Claude Usage for the stock firmware](https://github.com/fmctools/apps/blob/main/apps/claude-usage/store.md#without-signing-in);
then enter the gist's address in Settings, **Use a gist instead**, and allow the requests to `gist.githubusercontent.com`.

## Privacy

- **Signed in:** the app asks Claude only for access to your profile, which covers the usage numbers. The sign-in is
  separate from Claude Code's. It stays on your phone and never goes to the watch. **Sign out** in Settings removes it
  from the phone.
- **With a gist:** the script reads only the two percentages and their reset times, and never touches your Claude
  sign-in. Anyone who has the gist's address can read those numbers.
- Either way, the numbers and your phone's offset from UTC go to the watch over Bluetooth, where someone nearby could
  read them. So does the gist's address.

This app isn't made by Anthropic. Claude is Anthropic's trademark.

This is a figOS app: it runs on figOS, the alternative firmware for the CMF Watch Pro 2, in place of the stock
watch software.

## Requirements

- The figOS firmware, 1.0.0.73-figos.30 or later: earlier ones can't ask the phone and refuse the app. It doesn't run on
  the stock firmware or with the App Loader, and a watch with figOS takes figOS apps only.
- FMC Companion on the phone, a version that answers figOS apps.
- A Claude Pro, Max or Ultra plan. With an API key there are no such limits to show.
