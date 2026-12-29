# nh-rs 1.8.2

December 30, 2026

[Русская версия](RELEASE-1.8.2.md)

Version 1.8.2 adds high refresh rate display support and improves the first launch screen.

## What changed

- **High refresh rates.** While scrolling, the interface can render above 60 frames per second on high refresh rate displays. Actual frame rate depends on the display, graphics stack and power mode.
- **First launch.** The API key screen now shows the nh-rs logo and a button to switch between Russian and English. The choice applies immediately and is saved in settings.
- **System language.** If the saved language differs from a supported system language, the screen offers to switch. You can dismiss the offer and continue signing in.

Settings, history and offline library formats are unchanged. In-app updates preserve the installed edition. If you installed a system package, update it using the same method.
