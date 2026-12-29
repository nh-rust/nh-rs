# nh-rs color palettes

[Русская версия](THEMES.md)

nh-rs 1.8.0 has Dark, Light and the five additional themes below. Select a
theme in **Settings → Interface → Theme**. The circle next to its name shows
the accent and background colors. The choice takes effect immediately and
survives a restart. In `local-web`, the web interface shares the desktop theme.

## Implementation

- [`Palette`](../src/ui/theme.rs) defines the colors. GPUI combines a base
  `light` or `dark` scheme with the palette. The web client receives the colors
  and scheme from the app's settings.
- The tray's browser QR page uses the app palette selected when it opens. The QR code itself stays black and white.
- Primary buttons use `accent` for the background and `on-accent` for the text.
  On hover, GPUI blends 8% `text` into the primary or secondary button background.
- **Tint reader pages** applies a translucent `page-tint` overlay in the
  desktop reader. Covers are unaffected. Turn it off to see the original
  illustration colors.
- **Reading focus** uses AMOLED colors for the reader background and controls
  while keeping the selected application theme.

## Tokens

| Token | Used for |
| --- | --- |
| `bg` | Main content background |
| `sidebar` | Sidebar background |
| `card` | Gallery cards, inputs, the resume card and settings panels |
| `border` | Outlines, separators and progress track |
| `text` | Primary text, including reader text and the active menu item |
| `text-muted` | Secondary text, placeholders and inactive menu items |
| `accent` | Logo, progress, primary buttons and card tags |
| `on-accent` | Text and icons over the accent |
| `active-item-bg` | Active sidebar item background |
| `reader-bg` | Background around reader pages |
| `page-tint` | Translucent page tint in the desktop reader |
| `success` | Success messages such as “Settings saved” |

## AMOLED

- ID: `amoled`
- Name: “AMOLED” in both languages
- Color scheme: `dark`
- Pure black for nighttime reading and OLED screens.

| Token | Hex |
| --- | --- |
| `bg` | `#000000` |
| `sidebar` | `#0A0A0B` |
| `card` | `#151517` |
| `border` | `#2A2A2E` |
| `text` | `#CFCFD4` |
| `text-muted` | `#8E8E96` |
| `accent` | `#FF5478` |
| `on-accent` | `#14000A` |
| `active-item-bg` | `#3A0F1C` |
| `reader-bg` | `#000000` |
| `page-tint` | `#D6D6D6` |
| `success` | `#7BD88F` |

## Sepia

- ID: `sepia`
- Name: “Sepia” / «Сепия»
- Color scheme: `light`
- Warm paper tones for long daytime reading sessions.

| Token | Hex |
| --- | --- |
| `bg` | `#F1E6CE` |
| `sidebar` | `#E8DABB` |
| `card` | `#F8F0DC` |
| `border` | `#CDBB96` |
| `text` | `#3B2E1E` |
| `text-muted` | `#6B573C` |
| `accent` | `#92381F` |
| `on-accent` | `#FFF8EA` |
| `active-item-bg` | `#DCC69C` |
| `reader-bg` | `#E6D8B6` |
| `page-tint` | `#F3E7C9` |
| `success` | `#2F6330` |

## Midnight

- ID: `midnight`
- Name: “Midnight” / «Полночь»
- Color scheme: `dark`
- Deep blue, softer than black in low light.

| Token | Hex |
| --- | --- |
| `bg` | `#101728` |
| `sidebar` | `#172038` |
| `card` | `#1F2A47` |
| `border` | `#34426A` |
| `text` | `#DDE4F6` |
| `text-muted` | `#97A4C6` |
| `accent` | `#82AAFF` |
| `on-accent` | `#0A1124` |
| `active-item-bg` | `#2A3A66` |
| `reader-bg` | `#0B101D` |
| `page-tint` | `#DADDE6` |
| `success` | `#7BD88F` |

## Sakura

- ID: `sakura`
- Name: “Sakura” / «Сакура»
- Color scheme: `light`
- Light pink with an accent close to the app's signature color.

| Token | Hex |
| --- | --- |
| `bg` | `#FFF5F7` |
| `sidebar` | `#FCE5EC` |
| `card` | `#FFFFFF` |
| `border` | `#EFC4D1` |
| `text` | `#3B1D29` |
| `text-muted` | `#7C5263` |
| `accent` | `#B51F59` |
| `on-accent` | `#FFFFFF` |
| `active-item-bg` | `#F8CCDA` |
| `reader-bg` | `#FBE9EE` |
| `page-tint` | `#FFF9FA` |
| `success` | `#2E7031` |

## Matcha

- ID: `matcha`
- Name: “Matcha” / «Матча»
- Color scheme: `dark`
- A dark theme with subdued greens.

| Token | Hex |
| --- | --- |
| `bg` | `#171F1A` |
| `sidebar` | `#1F2922` |
| `card` | `#28342B` |
| `border` | `#3E4E42` |
| `text` | `#DEE6D7` |
| `text-muted` | `#9DAD98` |
| `accent` | `#ADCD6E` |
| `on-accent` | `#15200C` |
| `active-item-bg` | `#37492F` |
| `reader-bg` | `#111813` |
| `page-tint` | `#DDDCCB` |
| `success` | `#7BD88F` |

## Verification

The `ui::theme` tests check the token values and how the palette is applied
to the sidebar. `ui::reader` tests cover page-turn colors and AMOLED reading focus.
