# nh-rs 1.8.1

December 30, 2026

[Русская версия](RELEASE-1.8.1.md)

The reader now releases memory as you turn pages. When you sign out from Settings, the app checks that it has removed your saved key.

## What changed

- **Reading.** The reader releases distant pages and cancels unnecessary downloads. The cache drops its image references as soon as it evicts an image or you clear the cache.
- **Large images.** The reader checks file size, page dimensions and memory requirements before converting pixels. If a page exceeds a limit, you’ll see an error message.
- **Signing out.** Account access and local web access stop immediately. If the app cannot remove your saved key, select **Retry**. The key may remain in storage until removal succeeds.
- **Dates.** If the system time zone is unavailable, publication and comment times appear in UTC. Dates outside the supported range are hidden.
- **Linux.** Updated D-Bus libraries fix message handling issues that could interrupt the connection or cause excessive memory use.

## Choosing an edition

Choose the standard `nh-rs` edition for desktop reading. For phone access on a trusted local network, choose `nh-rs-local-web`. The local server starts only when enabled and uses unencrypted HTTP.

Version 1.8.1 retains the existing settings, history and offline library formats. In-app updates preserve your edition. If you installed a system package, use the same installation method to update it.
