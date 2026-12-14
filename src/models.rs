use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// UI performance and visual styling mode.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiMode {
    /// Flat, high-contrast 2D schematic optimized for older or low-spec machines.
    #[default]
    Minimalistic,
    /// Styled mechanical keycaps with live illumination and dual legends.
    RichNative,
}

impl UiMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Minimalistic => "Minimalistic (Low-Spec)",
            Self::RichNative => "Rich Native",
        }
    }
}

/// Physical keyboard form factor selected by the user.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyboardSize {
    #[default]
    Size60,
    Size65,
    Size75,
    SizeTkl,
    Size96,
    SizeFull,
}

impl KeyboardSize {
    pub const ALL: [Self; 6] = [
        Self::Size60,
        Self::Size65,
        Self::Size75,
        Self::SizeTkl,
        Self::Size96,
        Self::SizeFull,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Size60 => "60% Compact (61 keys)",
            Self::Size65 => "65% Compact (68 keys)",
            Self::Size75 => "75% Compact (84 keys)",
            Self::SizeTkl => "TKL / 80% (87 keys)",
            Self::Size96 => "96% / 1800 Compact (100 keys)",
            Self::SizeFull => "Full-Size 100% (104/105 keys)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Size60 => "No F-row, arrows, or numpad. Ideal with CapsLock Virtual Fn.",
            Self::Size65 => "Compact alpha block plus dedicated arrows and nav column.",
            Self::Size75 => "Compact F-row, arrows, and nav column without numpad.",
            Self::SizeTkl => "Standard tenkeyless with separated F-row, 3x3 nav, and arrows.",
            Self::Size96 => "Compact full layout keeping F-row, arrows, and numpad tight.",
            Self::SizeFull => "Classic full desktop keyboard with dedicated nav and numpad.",
        }
    }
}

/// Logical and physical keyboard layout legend style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyboardLayoutKind {
    #[default]
    QwertyAnsi,
    QwertyIso,
    AzertyIso,
    QwertzIso,
    Dvorak,
    Colemak,
}

impl KeyboardLayoutKind {
    pub const ALL: [Self; 6] = [
        Self::QwertyAnsi,
        Self::QwertyIso,
        Self::AzertyIso,
        Self::QwertzIso,
        Self::Dvorak,
        Self::Colemak,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::QwertyAnsi => "QWERTY (ANSI - US)",
            Self::QwertyIso => "QWERTY (ISO - UK/Intl)",
            Self::AzertyIso => "AZERTY (ISO - French)",
            Self::QwertzIso => "QWERTZ (ISO - German)",
            Self::Dvorak => "Dvorak (ANSI)",
            Self::Colemak => "Colemak (ANSI)",
        }
    }

    pub fn is_iso(self) -> bool {
        matches!(self, Self::QwertyIso | Self::AzertyIso | Self::QwertzIso)
    }
}

/// Visual keyboard editing/preview layer in the GUI.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerView {
    #[default]
    Base,
    FnCapsLock,
    LanguagePreview,
}

impl LayerView {
    pub fn label(self) -> &'static str {
        match self {
            Self::Base => "Base Layer",
            Self::FnCapsLock => "Fn Layer (Hold CapsLock)",
            Self::LanguagePreview => "Language Preview",
        }
    }
}

/// OS-level media and volume control actions injected via Win32 SendInput.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaAction {
    PlayPause,
    NextTrack,
    PrevTrack,
    Stop,
    VolumeUp,
    VolumeDown,
    VolumeMute,
}

impl MediaAction {
    pub const ALL: [Self; 7] = [
        Self::PlayPause,
        Self::NextTrack,
        Self::PrevTrack,
        Self::Stop,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::VolumeMute,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PlayPause => "Media: Play / Pause",
            Self::NextTrack => "Media: Next Track (Skip)",
            Self::PrevTrack => "Media: Previous Track",
            Self::Stop => "Media: Stop",
            Self::VolumeUp => "Volume: Up",
            Self::VolumeDown => "Volume: Down",
            Self::VolumeMute => "Volume: Mute",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::PlayPause => "Play/Pause",
            Self::NextTrack => "Next >>",
            Self::PrevTrack => "<< Prev",
            Self::Stop => "Stop",
            Self::VolumeUp => "Vol +",
            Self::VolumeDown => "Vol -",
            Self::VolumeMute => "Mute",
        }
    }

    /// Returns the Windows Virtual-Key code corresponding to this media action.
    pub fn vk_code(self) -> u16 {
        match self {
            Self::PlayPause => 0xB3,  // VK_MEDIA_PLAY_PAUSE
            Self::NextTrack => 0xB0,  // VK_MEDIA_NEXT_TRACK
            Self::PrevTrack => 0xB1,  // VK_MEDIA_PREV_TRACK
            Self::Stop => 0xB2,       // VK_MEDIA_STOP
            Self::VolumeUp => 0xAF,   // VK_VOLUME_UP
            Self::VolumeDown => 0xAE, // VK_VOLUME_DOWN
            Self::VolumeMute => 0xAD, // VK_VOLUME_MUTE
        }
    }
}

/// Target action executed when a key or shortcut triggers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemapAction {
    Key(u16),
    Media(MediaAction),
    Chord {
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
        key: u16,
    },
    Text(String),
    ToggleLanguageSwap,
    CycleLanguage,
    Disabled,
}

impl RemapAction {
    pub fn short_summary(&self) -> String {
        match self {
            Self::Key(vk) => format_vk_short(*vk),
            Self::Media(m) => m.short_badge().to_string(),
            Self::Chord {
                ctrl,
                alt,
                shift,
                win,
                key,
            } => format_chord_string(*ctrl, *alt, *shift, *win, *key),
            Self::Text(txt) => {
                let preview: String = txt.chars().take(6).collect();
                if txt.chars().count() > 6 {
                    format!("\"{preview}..\"")
                } else {
                    format!("\"{preview}\"")
                }
            }
            Self::ToggleLanguageSwap => "Lang Toggle".to_string(),
            Self::CycleLanguage => "Lang Cycle".to_string(),
            Self::Disabled => "Disabled".to_string(),
        }
    }
}

/// Multi-key hotkey chord used for global shortcuts and language-swap toggles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyChord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u16,
}

impl HotkeyChord {
    pub fn new(ctrl: bool, alt: bool, shift: bool, win: bool, vk: u16) -> Self {
        Self {
            ctrl,
            alt,
            shift,
            win,
            vk,
        }
    }

    pub fn matches(&self, ctrl: bool, alt: bool, shift: bool, win: bool, vk: u16) -> bool {
        self.ctrl == ctrl
            && self.alt == alt
            && self.shift == shift
            && self.win == win
            && self.vk == vk
    }

    pub fn display(&self) -> String {
        format_chord_string(self.ctrl, self.alt, self.shift, self.win, self.vk)
    }
}

/// A named global shortcut binding (e.g., Ctrl + Right -> Media Next Track).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutBinding {
    pub id: String,
    pub name: String,
    pub trigger: HotkeyChord,
    pub action: RemapAction,
    pub enabled: bool,
}

/// Configuration for the 60% CapsLock Virtual Fn Layer (Tap-Hold).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CapsLockFnConfig {
    pub enabled: bool,
    /// Whether the physical keyboard has its own Fn key.
    pub has_hardware_fn: bool,
    /// Virtual-Key code that activates the Fn layer while held.
    #[serde(default = "default_trigger_vk")]
    pub trigger_vk: u16,
    pub tap_action: RemapAction,
    pub layer_binds: BTreeMap<u16, RemapAction>,
}

fn default_trigger_vk() -> u16 {
    0x14 // VK_CAPITAL
}

impl Default for CapsLockFnConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            has_hardware_fn: false,
            trigger_vk: default_trigger_vk(),
            tap_action: RemapAction::Key(0x14), // Normal CapsLock on quick tap
            layer_binds: default_fn_layer_binds(),
        }
    }
}

/// Builds the default 60% survival preset for the CapsLock Virtual Fn layer.
pub fn default_fn_layer_binds() -> BTreeMap<u16, RemapAction> {
    let mut map = BTreeMap::new();

    // IJKL and WASD arrows
    map.insert(b'I' as u16, RemapAction::Key(0x26)); // Up
    map.insert(b'J' as u16, RemapAction::Key(0x25)); // Left
    map.insert(b'K' as u16, RemapAction::Key(0x28)); // Down
    map.insert(b'L' as u16, RemapAction::Key(0x27)); // Right

    map.insert(b'W' as u16, RemapAction::Key(0x26)); // Up
    map.insert(b'A' as u16, RemapAction::Key(0x25)); // Left
    map.insert(b'S' as u16, RemapAction::Key(0x28)); // Down
    map.insert(b'D' as u16, RemapAction::Key(0x27)); // Right

    // Spotify / global media controls
    map.insert(0x20, RemapAction::Media(MediaAction::PlayPause)); // Space
    map.insert(b'P' as u16, RemapAction::Media(MediaAction::PlayPause));
    map.insert(b'N' as u16, RemapAction::Media(MediaAction::NextTrack));
    map.insert(0xDD, RemapAction::Media(MediaAction::NextTrack)); // ]
    map.insert(b'B' as u16, RemapAction::Media(MediaAction::PrevTrack));
    map.insert(0xDB, RemapAction::Media(MediaAction::PrevTrack)); // [
    map.insert(b'U' as u16, RemapAction::Media(MediaAction::VolumeDown));
    map.insert(b'O' as u16, RemapAction::Media(MediaAction::VolumeUp));
    map.insert(b'M' as u16, RemapAction::Media(MediaAction::VolumeMute));

    // F1 - F12 across number row + '-' and '='
    for (idx, vk) in [
        b'1' as u16,
        b'2' as u16,
        b'3' as u16,
        b'4' as u16,
        b'5' as u16,
        b'6' as u16,
        b'7' as u16,
        b'8' as u16,
        b'9' as u16,
        b'0' as u16,
        0xBD, // OEM_MINUS
        0xBB, // OEM_PLUS (=)
    ]
    .iter()
    .enumerate()
    {
        map.insert(*vk, RemapAction::Key(0x70 + idx as u16)); // VK_F1 .. VK_F12
    }

    // Navigation convenience on 60%
    map.insert(0x08, RemapAction::Key(0x2E)); // Backspace -> Delete
    map.insert(b'H' as u16, RemapAction::Key(0x24)); // H -> Home
    map.insert(b'E' as u16, RemapAction::Key(0x23)); // E -> End
    map.insert(b'Y' as u16, RemapAction::Key(0x21)); // Y -> Page Up
    map.insert(b'G' as u16, RemapAction::Key(0x22)); // G -> Page Down

    map
}

/// Controls how Bindr behaves when gaming or running anti-cheat titles.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameModeBehavior {
    /// All remaps, Fn layer, shortcuts, and language swap run normally.
    #[default]
    Normal,
    /// Disables base single-key remaps and Language Swap so WASD/typing stay safe,
    /// while keeping Media shortcuts and CapsLock Fn media keys active.
    GamingSafe,
    /// Completely bypasses interception (anti-cheat safe).
    FullPause,
}

impl GameModeBehavior {
    pub const ALL: [Self; 3] = [Self::Normal, Self::GamingSafe, Self::FullPause];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal (All Active)",
            Self::GamingSafe => "Gaming Safe (Media & Fn Only)",
            Self::FullPause => "Full Pause (Anti-Cheat Safe)",
        }
    }
}

/// Complete persisted configuration for Bindr.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BindrConfig {
    pub has_completed_setup: bool,
    /// Whether the user has been asked if their keyboard has a hardware Fn key.
    pub has_checked_fn: bool,
    pub ui_mode: UiMode,
    pub keyboard_size: KeyboardSize,
    pub keyboard_layout: KeyboardLayoutKind,
    pub base_remaps: BTreeMap<u16, RemapAction>,
    pub capslock_fn: CapsLockFnConfig,
    pub shortcuts: Vec<ShortcutBinding>,
    pub language_toggle_hotkey: HotkeyChord,
    pub language_cycle_hotkey: HotkeyChord,
    pub enabled_languages: Vec<String>,
    pub active_language_id: String,
    pub custom_language_overrides: BTreeMap<String, BTreeMap<u16, String>>,
    pub game_mode: GameModeBehavior,
    pub auto_detect_games: bool,
    pub watched_game_exes: BTreeSet<String>,
}

impl Default for BindrConfig {
    fn default() -> Self {
        let mut watched_games = BTreeSet::new();
        for exe in [
            "valorant-win64-shipping.exe",
            "cs2.exe",
            "fortniteclient-win64-shipping.exe",
            "r5apex.exe",
            "league of legends.exe",
            "overwatch.exe",
            "eldenring.exe",
            "javaw.exe",
            "minecraft.windows.exe",
            "rocketleague.exe",
        ] {
            watched_games.insert(exe.to_string());
        }

        Self {
            has_completed_setup: false,
            has_checked_fn: false,
            ui_mode: UiMode::Minimalistic,
            keyboard_size: KeyboardSize::Size60,
            keyboard_layout: KeyboardLayoutKind::QwertyAnsi,
            base_remaps: BTreeMap::new(),
            capslock_fn: CapsLockFnConfig::default(),
            shortcuts: default_media_shortcuts(),
            language_toggle_hotkey: HotkeyChord::new(true, false, true, false, b'L' as u16),
            language_cycle_hotkey: HotkeyChord::new(true, false, true, false, b'K' as u16),
            enabled_languages: vec![
                "bn".to_string(),
                "es".to_string(),
                "ar".to_string(),
                "ru".to_string(),
                "fr".to_string(),
            ],
            active_language_id: "bn".to_string(),
            custom_language_overrides: BTreeMap::new(),
            game_mode: GameModeBehavior::Normal,
            auto_detect_games: true,
            watched_game_exes: watched_games,
        }
    }
}

pub fn default_media_shortcuts() -> Vec<ShortcutBinding> {
    vec![
        ShortcutBinding {
            id: "spotify_next".to_string(),
            name: "Spotify / Media Skip Next".to_string(),
            trigger: HotkeyChord::new(true, false, false, false, 0x27), // Ctrl + Right Arrow
            action: RemapAction::Media(MediaAction::NextTrack),
            enabled: true,
        },
        ShortcutBinding {
            id: "spotify_prev".to_string(),
            name: "Spotify / Media Previous Track".to_string(),
            trigger: HotkeyChord::new(true, false, false, false, 0x25), // Ctrl + Left Arrow
            action: RemapAction::Media(MediaAction::PrevTrack),
            enabled: true,
        },
        ShortcutBinding {
            id: "spotify_play_pause".to_string(),
            name: "Spotify / Media Play or Pause".to_string(),
            trigger: HotkeyChord::new(true, false, false, false, 0x28), // Ctrl + Down Arrow
            action: RemapAction::Media(MediaAction::PlayPause),
            enabled: true,
        },
    ]
}

/// Directory containing the running executable, or the working directory if unknown.
fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn read_json_config(path: &Path) -> Option<BindrConfig> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Serialized name of a unit enum variant.
fn variant_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn parse_variant<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(name.to_string())).ok()
}

/// Accepts a `0x` prefixed hexadecimal or a plain decimal Virtual-Key code.
fn parse_vk(text: &str) -> Option<u16> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u16::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// Stores `parsed` into `slot` when present and reports whether it did.
fn assign<T>(slot: &mut T, parsed: Option<T>) -> bool {
    match parsed {
        Some(value) => {
            *slot = value;
            true
        }
        None => false,
    }
}

impl BindrConfig {
    /// Per-user settings directory, independent of where the executable lives.
    pub fn appdata_dir() -> PathBuf {
        let dir = std::env::var_os("APPDATA")
            .map(|base| PathBuf::from(base).join("Bindr"))
            .unwrap_or_else(exe_dir);
        // A failure here surfaces as a write error in `save`.
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn config_path() -> PathBuf {
        Self::appdata_dir().join("bindr_config.json")
    }

    pub fn options_txt_path() -> PathBuf {
        Self::appdata_dir().join("options.txt")
    }

    /// Renders the settings as editable `key:value` lines. Remaps, shortcuts,
    /// overrides, and watched games travel in the `config_payload` line.
    pub fn to_options_txt(&self) -> String {
        let fn_layer = &self.capslock_fn;
        let mut lines = vec![
            format!("version:{}", env!("CARGO_PKG_VERSION")),
            format!("has_completed_setup:{}", self.has_completed_setup),
            format!("has_checked_fn:{}", self.has_checked_fn),
            format!("ui_mode:{}", variant_name(&self.ui_mode)),
            format!("keyboard_size:{}", variant_name(&self.keyboard_size)),
            format!("keyboard_layout:{}", variant_name(&self.keyboard_layout)),
            format!("has_hardware_fn:{}", fn_layer.has_hardware_fn),
            format!("fn_trigger_vk:0x{:02X}", fn_layer.trigger_vk),
            format!("fn_layer_enabled:{}", fn_layer.enabled),
            format!("active_language_id:{}", self.active_language_id),
            format!("game_mode:{}", variant_name(&self.game_mode)),
            format!("auto_detect_games:{}", self.auto_detect_games),
        ];
        if let Ok(json) = serde_json::to_string(self) {
            lines.push(format!("config_payload:{json}"));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    /// Parses `options.txt` contents. Explicit `key:value` lines take priority
    /// over the payload, falling back to `base` if `config_payload` is absent or corrupt.
    pub fn from_options_txt(raw: &str, base: Option<Self>) -> Option<Self> {
        let entries: Vec<(&str, &str)> = raw
            .trim_start_matches('\u{feff}')
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(key, value)| (key.trim(), value.trim()))
            .collect();

        let payload = entries
            .iter()
            .find(|(key, _)| *key == "config_payload")
            .and_then(|(_, json)| serde_json::from_str::<Self>(json).ok());

        let mut recognized = payload.is_some();
        let mut cfg = payload.or(base).unwrap_or_default();
        for (key, value) in entries {
            recognized |= cfg.apply_option(key, value);
        }
        recognized.then_some(cfg)
    }

    /// Applies one `options.txt` override; unknown keys and bad values are ignored.
    fn apply_option(&mut self, key: &str, value: &str) -> bool {
        match key {
            "has_completed_setup" => assign(&mut self.has_completed_setup, value.parse().ok()),
            "has_checked_fn" => assign(&mut self.has_checked_fn, value.parse().ok()),
            "ui_mode" => assign(&mut self.ui_mode, parse_variant(value)),
            "keyboard_size" => assign(&mut self.keyboard_size, parse_variant(value)),
            "keyboard_layout" => assign(&mut self.keyboard_layout, parse_variant(value)),
            "has_hardware_fn" => assign(&mut self.capslock_fn.has_hardware_fn, value.parse().ok()),
            "fn_trigger_vk" => assign(&mut self.capslock_fn.trigger_vk, parse_vk(value)),
            "fn_layer_enabled" => assign(&mut self.capslock_fn.enabled, value.parse().ok()),
            "active_language_id" => assign(
                &mut self.active_language_id,
                (!value.is_empty()).then(|| value.to_string()),
            ),
            "game_mode" => assign(&mut self.game_mode, parse_variant(value)),
            "auto_detect_games" => assign(&mut self.auto_detect_games, value.parse().ok()),
            _ => false,
        }
    }

    /// Loads `options.txt`, then the AppData JSON, then migrates a legacy
    /// `bindr_config.json` found next to the executable or in the working directory.
    pub fn load_or_default() -> Self {
        let json_fallback = read_json_config(&Self::config_path());
        let options = fs::read_to_string(Self::options_txt_path())
            .ok()
            .and_then(|raw| Self::from_options_txt(&raw, json_fallback.clone()));
        if let Some(cfg) = options {
            return cfg;
        }
        if let Some(cfg) = json_fallback {
            return cfg;
        }
        let legacy = [
            exe_dir().join("bindr_config.json"),
            PathBuf::from("bindr_config.json"),
        ];
        if let Some(cfg) = legacy.iter().find_map(|path| read_json_config(path)) {
            let _ = cfg.save();
            return cfg;
        }
        Self::default()
    }

    /// Writes both settings files, attempting each even if the other fails.
    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let json_written = fs::write(Self::config_path(), json);
        let options_written = fs::write(Self::options_txt_path(), self.to_options_txt());
        json_written.and(options_written).map_err(|e| e.to_string())
    }
}

pub fn format_chord_string(ctrl: bool, alt: bool, shift: bool, win: bool, vk: u16) -> String {
    let mut parts: Vec<String> = Vec::new();
    if ctrl {
        parts.push("Ctrl".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Shift".to_string());
    }
    if win {
        parts.push("Win".to_string());
    }
    parts.push(format_vk_short(vk));
    parts.join(" + ")
}

/// Concise human-readable name for a Win32 Virtual-Key code.
pub fn format_vk_short(vk: u16) -> String {
    match vk {
        0x08 => "Back".to_string(),
        0x09 => "Tab".to_string(),
        0x0D => "Enter".to_string(),
        0x10 | 0xA0 | 0xA1 => "Shift".to_string(),
        0x11 | 0xA2 | 0xA3 => "Ctrl".to_string(),
        0x12 | 0xA4 | 0xA5 => "Alt".to_string(),
        0x13 => "Pause".to_string(),
        0x14 => "CapsLock".to_string(),
        0x1B => "Esc".to_string(),
        0x20 => "Space".to_string(),
        0x21 => "PgUp".to_string(),
        0x22 => "PgDn".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x2C => "PrtSc".to_string(),
        0x2D => "Ins".to_string(),
        0x2E => "Del".to_string(),
        0x5B => "LWin".to_string(),
        0x5C => "RWin".to_string(),
        0x5D => "Menu".to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "Num*".to_string(),
        0x6B => "Num+".to_string(),
        0x6D => "Num-".to_string(),
        0x6E => "Num.".to_string(),
        0x6F => "Num/".to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x90 => "NumLk".to_string(),
        0x91 => "ScrLk".to_string(),
        0xAD => "VolMute".to_string(),
        0xAE => "Vol-".to_string(),
        0xAF => "Vol+".to_string(),
        0xB0 => "Next".to_string(),
        0xB1 => "Prev".to_string(),
        0xB2 => "Stop".to_string(),
        0xB3 => "Play/Pause".to_string(),
        0xBA => ";".to_string(),
        0xBB => "=".to_string(),
        0xBC => ",".to_string(),
        0xBD => "-".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xC0 => "`".to_string(),
        0xDB => "[".to_string(),
        0xDC => "\\".to_string(),
        0xDD => "]".to_string(),
        0xDE => "'".to_string(),
        0xE2 => "ISO\\".to_string(),
        0xFF => "Fn".to_string(),
        _ => format!("VK_{vk:02X}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_serialization() {
        let mut cfg = BindrConfig {
            ui_mode: UiMode::RichNative,
            keyboard_size: KeyboardSize::SizeTkl,
            keyboard_layout: KeyboardLayoutKind::AzertyIso,
            ..Default::default()
        };
        cfg.base_remaps.insert(0x14, RemapAction::Key(0x1B));
        cfg.base_remaps
            .insert(0x70, RemapAction::Media(MediaAction::PlayPause));

        let json = serde_json::to_string_pretty(&cfg).expect("serialize config");
        let parsed: BindrConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(cfg, parsed);
    }

    #[test]
    fn options_txt_round_trip_and_override() {
        let mut cfg = BindrConfig {
            has_completed_setup: true,
            keyboard_size: KeyboardSize::Size75,
            ..Default::default()
        };
        cfg.base_remaps.insert(0x14, RemapAction::Key(0x1B));
        cfg.custom_language_overrides
            .entry("bn".to_string())
            .or_default()
            .insert(0x41, "a:b".to_string());

        let text = cfg.to_options_txt();
        assert_eq!(BindrConfig::from_options_txt(&text, None), Some(cfg.clone()));

        let edited = text
            .replace("\nui_mode:Minimalistic\n", "\nui_mode:RichNative\n")
            .replace("\nhas_hardware_fn:false\n", "\nhas_hardware_fn:true\n")
            .replace("\nfn_trigger_vk:0x14\n", "\nfn_trigger_vk:0xFF\n");
        cfg.ui_mode = UiMode::RichNative;
        cfg.capslock_fn.has_hardware_fn = true;
        cfg.capslock_fn.trigger_vk = 0xFF;
        assert_eq!(BindrConfig::from_options_txt(&edited, None), Some(cfg.clone()));

        // Missing or corrupt payload falls back to the supplied JSON base instead of wiping remaps.
        let stripped = "ui_mode:Minimalistic\nconfig_payload:not_valid_json\n";
        let recovered = BindrConfig::from_options_txt(stripped, Some(cfg.clone()))
            .expect("recover with base");
        assert_eq!(recovered.ui_mode, UiMode::Minimalistic);
        assert_eq!(recovered.base_remaps, cfg.base_remaps);

        assert_eq!(BindrConfig::from_options_txt("", None), None);
    }

    #[test]
    fn hotkey_chord_matching() {
        let chord = HotkeyChord::new(true, false, true, false, b'L' as u16);
        assert!(chord.matches(true, false, true, false, b'L' as u16));
        assert!(!chord.matches(false, false, true, false, b'L' as u16));
        assert!(!chord.matches(true, false, true, false, b'K' as u16));
        assert_eq!(chord.display(), "Ctrl + Shift + L");
    }
}
