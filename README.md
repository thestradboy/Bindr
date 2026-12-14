# Bindr

**Bindr** is a fast, lightweight Windows keyboard remapper, 60% Virtual Fn layer engine, global media shortcut controller, and zero-install Unicode language switcher built in pure Rust.

Designed to stay responsive and minimal on older or lower-spec machines without Electron/webview bloat, Bindr runs a native Win32 low-level keyboard hook (`WH_KEYBOARD_LL`) paired with a dual-mode native `egui` desktop UI.

## Core Features

- **Any Keyboard Size & Layout (Visual Interactive Keyboard)**
  - Switch keyboard sizes from a dropdown: **60% (61 keys)**, **65% (68 keys)**, **75% (84 keys)**, **TKL / 80% (87 keys)**, **96% Compact (100 keys)**, and **Full-Size 100% (104/105 keys)**.
  - Switch layouts live across **QWERTY (ANSI)**, **QWERTY (ISO)**, **AZERTY (ISO)**, **QWERTZ (ISO)**, **Dvorak**, and **Colemak** — including proper ISO tall Enter and split Left Shift geometry.
  - Click any key on-screen or use **Detect Physical Key** to highlight and remap a physical key immediately.

- **Two UI Performance Profiles**
  - **Minimalistic Mode (Recommended for Older / Low-Spec PCs)**: Flat 2D schematic with event-driven repaints and minimal GPU/CPU usage.
  - **Rich Native Mode**: Styled 3D mechanical keycaps, dual-legend overlays, and live physical key-press highlighting.

- **60% CapsLock Virtual Fn Layer (Tap-Hold)**
  - Hardware `Fn` keys are invisible to Windows, so Bindr turns `CapsLock` into a smart **Tap-Hold Virtual Fn** key:
    - **Quick Tap**: Triggers your configured tap action (normal `CapsLock`, `Escape`, `Play/Pause`, or `Toggle Language Swap`).
    - **Hold `CapsLock` + Key**: Unlocks arrows (`IJKL` / `WASD`), `F1`–`F12` (`1`–`=`), navigation (`Backspace` → `Del`, `H`/`E` → `Home`/`End`, `Y`/`G` → `PgUp`/`PgDn`), and media controls.

- **Global Spotify & Background Media Shortcuts**
  - Injects OS-level media keys (`VK_MEDIA_PLAY_PAUSE`, `VK_MEDIA_NEXT_TRACK`, `VK_MEDIA_PREV_TRACK`, `VK_VOLUME_*`) so you can skip, pause, or adjust audio without leaving your current window or game.
  - Includes pre-configured chords (`Ctrl + Right`, `Ctrl + Left`, `Ctrl + Down`) plus a hotkey recorder for custom shortcuts.

- **Hotkey-Gated Zero-Install Language Swap**
  - Activated strictly via a dedicated hotkey chord (default `Ctrl + Shift + L` to toggle, `Ctrl + Shift + K` to cycle languages) so single letter presses never switch scripts accidentally.
  - Injects Unicode characters directly via `SendInput` (`KEYEVENTF_UNICODE`) without installing Windows language packs, while automatically passing through system shortcuts (`Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, `Alt+Tab`).
  - Built-in packs: **Bengali (`বাংলা`)**, **Arabic (`العربية`)**, **Russian (`Русский`)**, **Spanish (`Español`)**, **French (`Français`)**, **German (`Deutsch`)**, **Hindi (`हिन्दी`)**, **Greek (`Ελληνικά`)**, and **Japanese Kana (`日本語 かな`)**, plus per-key custom overrides.

- **Safety, Gaming Mode & Permissions**
  - **Panic Kill-Switch**: Hardcoded **`Left Ctrl + Left Alt + Backspace`** immediately pauses all remaps, turns off language swap, and releases held keys.
  - **Gaming Safe Mode**: Detects watched game executables (or toggles manually) to keep `WASD` and typing untouched while preserving background media shortcuts.
  - **Standard User Default**: Runs without UAC prompts by default, with an optional on-demand **Restart as Administrator** option when remapping inside elevated apps.

## Building from Source (Windows)

Requirements:
- Rust toolchain (`x86_64-pc-windows-msvc`)
- Visual Studio C++ Build Tools

```powershell
# Run tests
cargo test

# Run release build
cargo run --release

# Build standalone executable (target/release/bindr.exe)
cargo build --release
```
