<div align="center">

<img src="assets/brand_logo/bindr_brand_logo.png" alt="Bindr Logo" width="300" />

### Remap any key, unlock 60% layers, control background media, and type across languages — built natively in Rust.

[![Release](https://img.shields.io/badge/RELEASE-v3.0.0-8b5cf6?style=flat-square&labelColor=18181b)](https://github.com/thestradboy/Bindr/releases/latest)
![Status](https://img.shields.io/badge/STATUS-IN%20DEVELOPMENT-f59e0b?style=flat-square&labelColor=18181b)
![Engine](https://img.shields.io/badge/ENGINE-RUST%20%2B%20WIN32-7c3aed?style=flat-square&labelColor=18181b)
![Platform](https://img.shields.io/badge/PLATFORM-WINDOWS%2010%20%2F%2011-0ea5e9?style=flat-square&labelColor=18181b)
![UI](https://img.shields.io/badge/UI-ICED%20NATIVE-10b981?style=flat-square&labelColor=18181b)

[Download](#download--install) • [Why Bindr](#why-bindr) • [Features](#features) • [60% Virtual Fn](#60-virtual-fn-layer) • [Language Swap](#zero-install-language-swap) • [Building](#building-from-source) • [Roadmap](#roadmap) • [FAQ](#faq)

</div>

---

> [!IMPORTANT]
> **v3.0.0 is now available in [Releases](https://github.com/thestradboy/Bindr/releases/latest)!** A ground-up UI rebuild on `iced 0.13`: left sidebar navigation, a click-to-assign Key Palette drawer with instant apply and 64-step Undo/Redo, drag-and-drop key swapping, a multi-step onboarding flow with live Minimal/Regular previews, and native Win32 system tray mode.

---

## Why Bindr

Most modern keyboard utilities either ship a heavy browser runtime that burns hundreds of megabytes of RAM in the background, or lock remapping behind proprietary vendor software that only works with one brand of keyboard.

**Bindr** takes the opposite approach. Powered by a pure-Rust Win32 low-level keyboard hook (`WH_KEYBOARD_LL`) and a lightweight native `iced` interface, it runs cleanly on both older, lower-spec laptops and modern gaming desktops—using minimal memory and staying responsive under load.

Instead of relying on keyboard hardware firmware that Windows cannot see (like the physical `Fn` key) or forcing you to install and manage extra OS keyboard packs, Bindr handles layers, media controls, and direct Unicode language output cleanly in software.

---

## Download & Install

Grab the latest build directly from the [GitHub Releases](https://github.com/thestradboy/Bindr/releases/latest) page:

| Package | Format | Notes |
| :--- | :--- | :--- |
| **[Bindr-v3.0.0-windows-x64.zip](https://github.com/thestradboy/Bindr/releases/download/v3.0.0/Bindr-v3.0.0-windows-x64.zip)** | Portable `.zip` | Extract anywhere and run `Bindr.exe` (includes `README.md` & `bindr.ico`) |
| **[Bindr.exe](https://github.com/thestradboy/Bindr/releases/download/v3.0.0/Bindr.exe)** | Standalone `.exe` | Single portable Windows x64 executable — no installer required |

1. Download **Bindr-v3.0.0-windows-x64.zip** (or standalone **Bindr.exe**).
2. Extract the zip to a folder of your choice and launch **`Bindr.exe`**.
3. Run the 3-second **`Fn` Key Compatibility Check** and choose **Minimalistic Mode** or **Rich Native Mode** in the setup popup. Your preferences persist across updates in `%APPDATA%\Bindr\options.txt`.

> [!NOTE]
> Verify your download anytime using `SHA256SUMS.txt` attached to each release.

---

## Features

- **Modern Native Interface (`iced 0.13`)**
  - Left sidebar navigation for the workspace tabs, design mode switching, and quick actions.
  - **Key Palette drawer**: click a key on the board, then click a target in the palette to assign it instantly—no separate apply step.
  - **64-step Undo/Redo** history for every configuration change.
  - **Drag-and-drop key swapping**: drag one keycap onto another to swap them directly on the board.
  - **Multi-step onboarding** with live Minimal and Regular design previews, plus the `Fn` key check.
  - **System tray mode**: hide Bindr to the native Win32 notification area and keep remaps running in the background.

- **Any Keyboard Size & Layout**
  - Switch form factors on the fly from a dropdown: **60% (61 keys)**, **65% (68 keys)**, **75% (84 keys)**, **TKL / 80% (87 keys)**, **96% Compact (100 keys)**, and **Full-Size 100% (104/105 keys)**.
  - Switch visual and keycap legends across **QWERTY (ANSI)**, **QWERTY (ISO)**, **AZERTY (ISO)**, **QWERTZ (ISO)**, **Dvorak**, and **Colemak**—including proper tall ISO Enter and split Left Shift geometry.
  - Click any keycap directly on screen or press **Detect Physical Key** and tap a key on your desk to select it immediately.

- **Two UI Performance Profiles**
  - **Minimalistic Mode**: Flat 2D schematic with zero glow effects and event-driven repainting—built specifically for older or low-spec machines.
  - **Rich Native Mode**: Styled 3D mechanical keycaps with raised surfaces, dual-legend overlays, and live physical key-press highlighting.

- **Background Media & Spotify Shortcuts**
  - Dispatches OS-level media keys (`Play/Pause`, `Next Track`, `Previous Track`, `Stop`, `Volume Up/Down/Mute`) via Win32 `SendInput`.
  - Skip or pause tracks in Spotify and background media players without tabbing out of a game or hovering the taskbar.

- **Safety, Gaming Mode & Permissions**
  - **Emergency Panic Kill-Switch**: Hardcoded **`Left Ctrl + Left Alt + Backspace`** immediately pauses all remaps, turns off Language Swap, and releases held keys.
  - **Gaming Safe Mode**: Detects foreground game executables (or toggles manually) to keep `WASD` and typing untouched while preserving media shortcuts.
  - **Standard User Default**: Runs without UAC prompts out of the box, with an optional on-demand **Restart as Administrator** button for elevated apps.

---

## 60% Virtual Fn Layer

Because Windows cannot detect hardware `Fn` keys on standard keyboards, Bindr turns **`CapsLock`** into a smart **Tap-Hold Virtual Fn** trigger:

- **Quick Tap `CapsLock`**: Fires your chosen tap action (normal `CapsLock`, `Escape`, `Media Play/Pause`, or `Toggle Language Swap`).
- **Hold `CapsLock` + Key**: Activates the customizable Fn Layer:

| Hold `CapsLock` + | Default Output |
| :--- | :--- |
| `I` / `J` / `K` / `L` or `W` / `A` / `S` / `D` | Arrow Keys (`Up` / `Left` / `Down` / `Right`) |
| `1` – `0`, `-`, `=` | `F1` – `F12` |
| `Space` or `P` | Media Play / Pause |
| `N` or `]` | Media Next Track (Skip) |
| `B` or `[` | Media Previous Track |
| `U` / `O` / `M` | Volume Down / Up / Mute |
| `Backspace` | `Delete` |
| `H` / `E` | `Home` / `End` |
| `Y` / `G` | `Page Up` / `Page Down` |

---

## Zero-Install Language Swap

Language Swap lets you type in another script immediately without downloading Windows language packs or juggling taskbar IME menus:

- **Hotkey-Gated**: Toggled only via a dedicated chord (**`Ctrl + Shift + L`** to toggle on/off, **`Ctrl + Shift + K`** to cycle active languages) so pressing single keys like `B` never switches scripts by accident.
- **Shortcut Pass-Through**: Automatically lets `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, and `Alt+Tab` pass through as standard shortcuts even while a language is active.
- **Built-in Language Packs**: **Bengali (`বাংলা`)**, **Arabic (`العربية`)**, **Russian (`Русский`)**, **Spanish (`Español`)**, **French (`Français`)**, **German (`Deutsch`)**, **Hindi (`हिन्दी`)**, **Greek (`Ελληνικά`)**, and **Japanese Kana (`日本語 かな`)**, plus per-key custom Unicode overrides.

---

## Building from Source

Requires Windows 10/11, the Rust MSVC toolchain (`x86_64-pc-windows-msvc`), and Visual Studio C++ Build Tools (with Windows SDK `rc.exe` for embedding the executable icon).

```powershell
# Run unit tests
cargo test

# Run the app in release mode
cargo run --release

# Build the standalone executable (target/release/bindr.exe)
cargo build --release
```

---

## Roadmap

- [x] Interactive visual keyboard (`60%`, `65%`, `75%`, `TKL`, `96%`, `Full-Size` & ANSI/ISO/AZERTY/QWERTZ/Dvorak/Colemak)
- [x] Minimalistic (low-spec) and Rich Native UI performance modes
- [x] CapsLock Tap-Hold Virtual Fn Layer & global media shortcuts
- [x] Hotkey-gated direct Unicode Language Swap + custom per-key overrides
- [x] Gaming Safe auto-detection, on-demand elevation & panic kill-switch
- [x] Packaged GitHub Releases (portable zip & standalone executable)
- [x] Persistent `%APPDATA%\Bindr\options.txt` storage, Brand Logo intro, Discord-style setup modal with `Fn` key check & purple theme
- [x] `iced 0.13` UI overhaul: sidebar navigation, Key Palette drawer with instant apply & 64-step Undo/Redo, drag-and-drop key swapping
- [x] Multi-step onboarding with live Minimal/Regular design previews
- [x] Native Win32 system tray mode
- [ ] Start-on-login toggle
- [ ] Per-app profile switching beyond Gaming Safe mode
- [ ] Installer package

---

## FAQ

**Does Bindr require running as Administrator?**  
No. It runs as a standard user by default to avoid UAC prompts and stay friendly with games. If you want remaps to apply inside elevated (Run-as-Admin) terminals or tools, use the **Restart Bindr as Administrator** button in the Safety tab.

**Will Language Swap break `Ctrl+C` or `Alt+Tab`?**  
No. Whenever `Ctrl`, `Win`, or non-AltGr `Alt` is held, Bindr bypasses Unicode translation so system and app shortcuts behave normally.

**What if I accidentally bind a key I need to type?**  
Press **`Left Ctrl + Left Alt + Backspace`** at any time—the hardcoded panic kill-switch cannot be overridden and immediately pauses all active remaps.
