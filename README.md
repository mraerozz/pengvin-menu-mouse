# Menu Mouse

> **PengVIn (Linux) Only:** This is a native Linux `.so` mod built specifically for **PengVIn** (`0.3.0` / `0.3.1+`, ABI v1.4+) targeting title build **`1.0.2.1`**. Other ports, Windows runners, and title builds are **not supported or tested**.

Native Linux mod for **PengVIn** (ABI v1.4+) that adds a real point-and-click mouse cursor, smooth scrollbar & wheel scrolling, and snappy instant menu transitions to in-game menus (Pause, Settings, PengVIn, Landing, Shops, and Modal dialogs) by driving the title's `fwui` focus controller directly.

No WASD or D-pad emulation: moving the cursor over a menu row focuses that exact item, clicking sliders/tabs/toggles interacts directly, and dragging the scrollbar scrolls smoothly through virtualized lists.

## Features

- **Real OS cursor in menus:** Automatically unlocks and shows the cursor when a navigable menu opens, and restores camera lock immediately when returning to gameplay, the map, wheels, or photo mode.
- **Direct hit-testing & controls:** Reads live `fwui` node bounds and updates `FocusController` natively on the UI thread — supports buttons, toggles, sliders/steppers (click zones + horizontal drag), and direct Settings top tab bar jumps.
- **Smooth virtualized scrolling & grabbable scrollbar:** Scroll wheel and click-and-drag scrollbar support with serialized virtual-list recycling and hover-focus locking so the list never jumps back under your pointer while scrolling.
- **Instant menu animations & warm transitions:** Enabled by default (`Instant menu animations`, toggleable in **Pause → Settings → PengVIn → Mods**) to skip menu fades, slides, and Pause → Settings curtain delays while keeping Settings streaming groups warm for fast re-opens (Map, cutscenes, and loading screens stay stock).
- **Ultrawide aware:** Maps output pixels to the active stage coordinate space for both 16:9 and ultrawide (e.g. `3440×1440`) layouts.

## Installation (PengVIn Launcher)

1. Open **PengVIn Launcher → Mods → Browse → Sources**.
2. Paste this repository URL (`https://github.com/mraerozz/pengvin-menu-mouse`) and add it.
3. Click **Install** (PengVIn builds it locally in ~1–2 seconds with zero external crate downloads), then toggle **Menu Mouse** on.

## Controls

| Input | Action |
|---|---|
| **Mouse move** | Hover-focus menu item under cursor |
| **Left click** | Activate button/toggle, jump tabs, or step slider left/right |
| **Left drag (slider)** | Adjust slider continuously |
| **Left drag (scrollbar)** | Scroll list directly |
| **Right click** | Back / close (`Backspace`) |
| **Scroll wheel** | Smoothly scroll menu lists |
| **`F8`** | Toggle Menu Mouse on/off (rebindable) |

## Live Settings (**Pause → Settings → PengVIn → Mods**)

- **Enabled** (`true`): Master switch for menu cursor control.
- **Hover focus** (`true`): Focus items automatically as the mouse moves over them (temporarily suppressed while scrolling).
- **Right click back** (`true`): Right click sends Backspace to go back.
- **Wheel scroll** (`true`): Allow scroll wheel to scroll menu lists.
- **Scroll wheel speed** (`1`–`8`, default `2`): Smooth scroll distance per wheel notch.
- **Instant menu animations** (`true`): Skips menu fade, slide, and Pause → Settings transitions.
- **Menu animation speed** (`1.0`–`8.0`, default `2.5`): Animation speed multiplier when Instant menu animations is Off.
- **Hover highlight** (`false`): Draw a subtle outline around the hovered menu item.
- **Debug overlay** (`false`): Show cursor/stage coordinates and active hit info.

## Building Manually

```sh
cargo build --release --locked
```

Copy `mod.toml`, `icon.svg`, `README.md`, and `target/release/libmenu_mouse.so` into `<your-mods-folder>/menu-mouse/`.

## Compatibility

- Targets title build `1.0.2.1` on PengVIn `0.3.0` / `0.3.1+` (ABI v1.4–v1.6).
- Uses pre-boot `stage_entry` hooks, coexisting cleanly with PengVIn's built-in Pause/Settings menu hooks.
