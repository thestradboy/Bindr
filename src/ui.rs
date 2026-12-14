//! Bindr desktop application built on `iced`.
//!
//! The window walks a first-time user through a three-step setup (welcome card,
//! physical Fn key check, design choice) and then opens the workspace: a left
//! navigation rail, the interactive visual keyboard, and four tool tabs (Remap,
//! Media & Shortcuts, Language Swap, Safety & Settings). Every configuration
//! change is recorded for undo/redo, pushed to the keyboard hook, and saved to
//! `%APPDATA%\Bindr`.

use crate::hook::{
    is_running_as_admin, relaunch_as_admin, trigger_media_action, HookRuntimeState,
};
use crate::keyboard_canvas::palette::*;
use crate::keyboard_canvas::{
    fn_trigger_vk, is_fn_key, key_overlay_summary, KeyboardCanvasEvent, KeyboardCanvasProgram,
    MiniDesignPreviewProgram,
};
use crate::languages::{builtin_language_packs, LanguagePack};
use crate::layout::*;
use crate::models::{
    default_fn_layer_binds, format_vk_short, BindrConfig, ConfigHistory, GameModeBehavior,
    HotkeyChord, KeyboardLayoutKind, KeyboardSize, LayerView, MediaAction, RemapAction,
    ShortcutBinding, UiMode,
};
use crate::tray;
use iced::alignment::Horizontal;
use iced::font::Weight;
use iced::widget::canvas::Canvas;
use iced::widget::text::Shaping;
use iced::widget::{
    button, canvas, center, column, container, horizontal_space, image, mouse_area, pick_list,
    row, scrollable, text, text_input, toggler, tooltip, vertical_space, Column, Container, Row, Space,
    Text,
};
use iced::{
    window, Alignment, Background, Border, Color, Element, Font, Length, Shadow, Size,
    Subscription, Task, Theme, Vector,
};
use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

type El<'a> = Element<'a, Message>;

const BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};
const SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

const SIDEBAR_WIDTH: f32 = 235.0;
const WORKSPACE_PADDING: f32 = 20.0;
const FN_CHECK_WINDOW: Duration = Duration::from_secs(3);
const RETURNING_WELCOME: Duration = Duration::from_millis(800);
const TAGLINE: &str =
    "High-Performance Keyboard Remapper • 60% Virtual Fn • Zero-Install Unicode";

static APP_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon/bindr_icon_64x64.png");
static BRAND_LOGO_PNG: &[u8] = include_bytes!("../assets/brand_logo/bindr_brand_logo_512x512.png");

/// Keys that can serve as a software Virtual Fn trigger, with their pill labels.
const VIRTUAL_FN_TRIGGERS: [(u16, &str); 4] = [
    (VK_CAPITAL, "CapsLock"),
    (VK_RMENU, "Right Alt"),
    (VK_APPS, "Menu"),
    (VK_RCONTROL, "Right Ctrl"),
];

// ---------------------------------------------------------------------------
// Screen, tab and helper enums
// ---------------------------------------------------------------------------

/// Where the window is in the setup flow; `Workspace` is the main editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    /// First launch: logo, tagline and "Get Started".
    WelcomeCard,
    /// Physical Fn key detection, or CapsLock Virtual Fn fallback.
    FnKeyCheck,
    /// Minimal vs Regular design cards with live previews.
    DesignChoice,
    /// Brief brand splash for returning users.
    ReturningWelcome,
    Workspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceTab {
    Remap,
    Shortcuts,
    Languages,
    Safety,
}

impl WorkspaceTab {
    const ALL: [Self; 4] = [Self::Remap, Self::Shortcuts, Self::Languages, Self::Safety];

    fn label(self) -> &'static str {
        match self {
            Self::Remap => "Remap",
            Self::Shortcuts => "Media & Shortcuts",
            Self::Languages => "Language Swap",
            Self::Safety => "Safety & Settings",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Remap => "⌨",
            Self::Shortcuts => "♫",
            Self::Languages => "あ",
            Self::Safety => "⛨",
        }
    }
}

/// Category tabs of the click-to-assign key palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteCategory {
    Media,
    Navigation,
    FunctionKeys,
    Modifiers,
    Alphas,
    Chords,
}

impl PaletteCategory {
    const ALL: [Self; 6] = [
        Self::Media,
        Self::Navigation,
        Self::FunctionKeys,
        Self::Modifiers,
        Self::Alphas,
        Self::Chords,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Media => "Media & Spotify",
            Self::Navigation => "Arrows & Nav",
            Self::FunctionKeys => "F-Keys",
            Self::Modifiers => "Modifiers & Core",
            Self::Alphas => "Alphas & Symbols",
            Self::Chords => "Chords / Text / Disable",
        }
    }
}

/// What a recorded hotkey chord will be assigned to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyTarget {
    NewShortcut,
    LanguageToggle,
    LanguageCycle,
}

/// Modifier toggles of the custom chord builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordModifier {
    Ctrl,
    Alt,
    Shift,
    Win,
}

/// Result of the Fn key check shown on the setup card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FnCheckOutcome {
    /// A non-typing key arrived during the check and now drives the Fn layer.
    Detected(u16),
    /// No Fn key reached Windows (`timed_out`) or the user said it is hidden.
    Hidden { timed_out: bool },
}

/// Bindable key offered in the chord builder's picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyChoice {
    vk: u16,
    label: &'static str,
}

impl fmt::Display for KeyChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label)
    }
}

#[derive(Debug, Clone, Default)]
struct ChordDraft {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    key: Option<KeyChoice>,
}

/// Keys a person types with every day. The Fn key check ignores them so a
/// stray letter, digit, Space or CapsLock press is never adopted as Fn.
pub fn is_regular_typing_key(vk: u16) -> bool {
    matches!(
        vk,
        VK_BACK
            | VK_TAB
            | VK_RETURN
            | VK_CAPITAL
            | VK_ESCAPE
            | VK_SPACE
            | 0x10..=0x12 // generic Shift / Ctrl / Alt
            | VK_PRIOR..=VK_DOWN
            | VK_INSERT
            | VK_DELETE
            | VK_0..=VK_9
            | VK_A..=VK_Z
            | VK_LWIN
            | VK_RWIN
            | VK_NUMPAD0..=VK_DIVIDE
            | VK_LSHIFT..=VK_RMENU
            | VK_OEM_1..=VK_OEM_3
            | VK_OEM_4..=VK_OEM_7
            | VK_OEM_102
    )
}

fn trigger_name(vk: u16) -> String {
    VIRTUAL_FN_TRIGGERS
        .iter()
        .find(|(trigger, _)| *trigger == vk)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| match vk {
            VK_HARDWARE_FN => "Fn".to_string(),
            other => format_vk_short(other),
        })
}

fn layer_name(layer: LayerView) -> &'static str {
    match layer {
        LayerView::FnCapsLock => "Fn Layer",
        LayerView::Base | LayerView::LanguagePreview => "Base Layer",
    }
}

fn game_mode_description(mode: GameModeBehavior) -> &'static str {
    match mode {
        GameModeBehavior::Normal => {
            "Every remap, the Fn layer, shortcuts and Language Swap run normally."
        }
        GameModeBehavior::GamingSafe => {
            "Base remaps and Language Swap step aside so WASD and chat stay untouched; media shortcuts and the Fn layer keep working."
        }
        GameModeBehavior::FullPause => {
            "Bindr stops intercepting input entirely. Safest choice for kernel-level anti-cheat."
        }
    }
}

fn media_tile_label(media: MediaAction) -> &'static str {
    match media {
        MediaAction::PlayPause => "Play / Pause",
        MediaAction::NextTrack => "Next Track >>",
        MediaAction::PrevTrack => "<< Prev Track",
        MediaAction::Stop => "Stop",
        MediaAction::VolumeUp => "Volume Up +",
        MediaAction::VolumeDown => "Volume Down -",
        MediaAction::VolumeMute => "Volume Mute",
    }
}

fn key_tiles(keys: &[(u16, &str)]) -> Vec<(String, RemapAction, Color)> {
    keys.iter()
        .map(|(vk, label)| ((*label).to_string(), RemapAction::Key(*vk), LAVENDER))
        .collect()
}

fn chord(ctrl: bool, alt: bool, shift: bool, win: bool, key: u16) -> RemapAction {
    RemapAction::Chord {
        ctrl,
        alt,
        shift,
        win,
        key,
    }
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    WindowResized(Size),

    // Setup flow
    GetStarted,
    StartFnCheck,
    FnHiddenUseCapsLock,
    SetFnTrigger(u16),
    ShowHardwareFnKey(bool),
    ContinueToDesign,
    BackToFnCheck,
    CancelSetup,
    ChooseDesign(UiMode),
    EnterWorkspace,

    // Sidebar
    OpenSetup,
    SetUiMode(UiMode),
    SelectTab(WorkspaceTab),
    MinimizeToTray,
    SetLanguageSwap(bool),
    TogglePause,
    ClearPanic,

    // Header and keyboard
    SizeChanged(KeyboardSize),
    LayoutChanged(KeyboardLayoutKind),
    SetLayerView(LayerView),
    DetectPhysicalKey,
    Undo,
    Redo,
    CanvasEvent(KeyboardCanvasEvent),

    // Remap tab
    ResetSelectedKey,
    SetFnEnabled(bool),
    SetTapAction(RemapAction),
    ApplySurvivalPreset,
    SelectPaletteCategory(PaletteCategory),
    AssignAction(RemapAction),
    ToggleChordModifier(ChordModifier),
    ChordKeyPicked(KeyChoice),
    AssignCustomChord,
    TextMacroChanged(String),
    AssignTextMacro,

    // Media & Shortcuts tab
    TestMedia(MediaAction),
    ShortcutToggled(usize, bool),
    RemoveShortcut(usize),
    NewShortcutNameChanged(String),
    NewShortcutMediaPicked(MediaAction),
    RecordHotkey(HotkeyTarget),
    AddShortcut,

    // Language Swap tab
    LanguageCycleToggled(String, bool),
    ActivateLanguage(String),
    TypingTestChanged(String),
    LanguageOverrideChanged(u16, String),

    // Safety & Settings tab
    SetGameMode(GameModeBehavior),
    AutoDetectGamesToggled(bool),
    NewGameExeChanged(String),
    AddGameExe,
    RemoveGameExe(String),
    RelaunchAsAdmin,
    MinimizeToTrayToggled(bool),
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

pub struct BindrApp {
    config: BindrConfig,
    runtime: Arc<HookRuntimeState>,
    history: ConfigHistory,
    theme: Theme,
    logo: image::Handle,
    app_icon: image::Handle,
    packs: Vec<LanguagePack>,
    key_choices: Vec<KeyChoice>,
    is_admin: bool,

    step: OnboardingStep,
    /// Setup was reopened from the workspace sidebar (shows Cancel, records undo).
    setup_from_workspace: bool,
    returning_started_at: Option<Instant>,
    fn_check_started_at: Option<Instant>,
    fn_check_outcome: Option<FnCheckOutcome>,
    /// Last regular typing key ignored by the running Fn check.
    fn_check_rejected: Option<u16>,

    tab: WorkspaceTab,
    layer_view: LayerView,
    selected_vk: u16,
    hovered_vk: Option<u16>,
    palette_category: PaletteCategory,
    chord_draft: ChordDraft,
    text_macro: String,
    new_shortcut_name: String,
    new_shortcut_trigger: Option<HotkeyChord>,
    new_shortcut_media: MediaAction,
    recording: Option<HotkeyTarget>,
    detect_pending: bool,
    typing_test: String,
    new_game_exe: String,
    /// Language override field being typed into, so one burst of typing is one undo step.
    last_override_edit: Option<(String, u16)>,

    held_keys: HashSet<u16>,
    fn_held: bool,
    last_revision: u64,
    window_size: Size,
    status: String,
}

impl BindrApp {
    pub fn new(config: BindrConfig, runtime: Arc<HookRuntimeState>) -> Self {
        let returning = config.has_completed_setup;
        let theme = Theme::custom(
            "Bindr Amethyst".to_string(),
            iced::theme::Palette {
                background: WINDOW_BG,
                text: TEXT_BODY,
                primary: AMETHYST,
                success: EMERALD,
                danger: CORAL,
            },
        );
        let key_choices = selectable_vks()
            .into_iter()
            .map(|(vk, label)| KeyChoice { vk, label })
            .collect();
        let status = if returning {
            format!("Welcome back. {} mode is ready.", config.ui_mode.short_label())
        } else {
            "Welcome to Bindr.".to_string()
        };

        Self {
            config,
            runtime,
            history: ConfigHistory::default(),
            theme,
            logo: image::Handle::from_bytes(BRAND_LOGO_PNG),
            app_icon: image::Handle::from_bytes(APP_ICON_PNG),
            packs: builtin_language_packs(),
            key_choices,
            is_admin: is_running_as_admin(),
            step: if returning {
                OnboardingStep::ReturningWelcome
            } else {
                OnboardingStep::WelcomeCard
            },
            setup_from_workspace: false,
            returning_started_at: returning.then(Instant::now),
            fn_check_started_at: None,
            fn_check_outcome: None,
            fn_check_rejected: None,
            tab: WorkspaceTab::Remap,
            layer_view: LayerView::Base,
            selected_vk: VK_CAPITAL,
            hovered_vk: None,
            palette_category: PaletteCategory::Media,
            chord_draft: ChordDraft::default(),
            text_macro: String::new(),
            new_shortcut_name: String::new(),
            new_shortcut_trigger: None,
            new_shortcut_media: MediaAction::NextTrack,
            recording: None,
            detect_pending: false,
            typing_test: String::new(),
            new_game_exe: String::new(),
            last_override_edit: None,
            held_keys: HashSet::new(),
            fn_held: false,
            last_revision: 0,
            window_size: Size::new(1240.0, 800.0),
            status,
        }
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let hidden = self.runtime.window_hidden_to_tray.load(Ordering::Relaxed);
        let busy = !hidden
            && (self.step == OnboardingStep::ReturningWelcome
                || self.fn_check_started_at.is_some()
                || self.detect_pending
                || self.recording.is_some());
        let interval = if hidden {
            Duration::from_millis(250)
        } else if busy {
            Duration::from_millis(40)
        } else if self.step == OnboardingStep::Workspace
            && self.config.ui_mode == UiMode::RichNative
        {
            Duration::from_millis(33)
        } else {
            Duration::from_millis(120)
        };
        Subscription::batch([
            iced::time::every(interval).map(|_| Message::Tick),
            window::resize_events().map(|(_, size)| Message::WindowResized(size)),
        ])
    }

    // -----------------------------------------------------------------------
    // Configuration plumbing
    // -----------------------------------------------------------------------

    /// Snapshots the configuration for undo before an edit. Edits made during
    /// first-time setup are not undoable; setup reopened from the workspace is.
    fn record(&mut self) {
        if self.step == OnboardingStep::Workspace || self.setup_from_workspace {
            self.history.record_before_change(&self.config);
        }
        self.last_override_edit = None;
    }

    /// Pushes the configuration to the hook and writes both settings files.
    fn commit(&mut self) {
        self.runtime.sync_config(self.config.clone());
        if let Err(err) = self.config.save() {
            self.status = format!("Could not save settings: {err}");
        }
    }

    /// Layer that palette assignments and resets apply to.
    fn edit_layer(&self) -> LayerView {
        match self.layer_view {
            LayerView::FnCapsLock => LayerView::FnCapsLock,
            LayerView::Base | LayerView::LanguagePreview => LayerView::Base,
        }
    }

    fn current_binding(&self) -> Option<&RemapAction> {
        match self.edit_layer() {
            LayerView::FnCapsLock => self.config.capslock_fn.layer_binds.get(&self.selected_vk),
            _ => self.config.base_remaps.get(&self.selected_vk),
        }
    }

    fn key_name(&self, vk: u16) -> String {
        vk_friendly_name(vk, self.config.keyboard_layout)
    }

    fn fn_layer_label(&self) -> String {
        format!("Fn Layer (Hold {})", trigger_name(fn_trigger_vk(&self.config)))
    }

    fn active_pack(&self) -> Option<&LanguagePack> {
        self.packs
            .iter()
            .find(|pack| pack.id == self.config.active_language_id)
    }

    fn cancel_fn_check(&mut self) {
        self.runtime.fn_test_mode.store(false, Ordering::Relaxed);
        self.fn_check_started_at = None;
    }

    /// Updates the Virtual Fn trigger and keeps a default quick-tap binding in sync
    /// so switching away from CapsLock won't accidentally toggle CapsLock on quick taps.
    fn set_fn_trigger(&mut self, new_trigger: u16) {
        let prev_trigger = fn_trigger_vk(&self.config);
        self.config.capslock_fn.trigger_vk = new_trigger;
        if self.config.capslock_fn.tap_action == RemapAction::Key(prev_trigger)
            || (new_trigger == VK_HARDWARE_FN
                && self.config.capslock_fn.tap_action == RemapAction::Key(VK_CAPITAL))
        {
            self.config.capslock_fn.tap_action = if new_trigger == VK_HARDWARE_FN {
                RemapAction::Disabled
            } else {
                RemapAction::Key(new_trigger)
            };
        }
    }

    fn adopt_hardware_fn(&mut self, vk: u16) {
        self.record();
        self.config.capslock_fn.has_hardware_fn = true;
        self.set_fn_trigger(vk);
        self.config.capslock_fn.enabled = true;
        self.commit();
        self.fn_check_outcome = Some(FnCheckOutcome::Detected(vk));
    }

    fn apply_hidden_fn(&mut self, timed_out: bool) {
        self.record();
        self.config.capslock_fn.has_hardware_fn = false;
        let next_trigger = if VIRTUAL_FN_TRIGGERS
            .iter()
            .any(|(vk, _)| *vk == self.config.capslock_fn.trigger_vk)
        {
            self.config.capslock_fn.trigger_vk
        } else {
            VK_CAPITAL
        };
        self.set_fn_trigger(next_trigger);
        self.config.capslock_fn.enabled = true;
        self.commit();
        self.fn_check_outcome = Some(FnCheckOutcome::Hidden { timed_out });
    }

    // -----------------------------------------------------------------------
    // Live polling (driven by the tick subscription)
    // -----------------------------------------------------------------------

    fn on_tick(&mut self) {
        let now = Instant::now();

        if self
            .runtime
            .tray_restore_requested
            .swap(false, Ordering::Relaxed)
        {
            self.status = "Welcome back. Bindr was restored from the system tray.".to_string();
        }

        if self.runtime.window_hidden_to_tray.load(Ordering::Relaxed) {
            return;
        }

        if self.step == OnboardingStep::ReturningWelcome
            && self
                .returning_started_at
                .is_none_or(|start| now.duration_since(start) >= RETURNING_WELCOME)
        {
            self.enter_workspace();
        }

        self.poll_fn_check(now);
        self.poll_key_detection();
        self.poll_hotkey_recording();

        let revision = self.runtime.ui_revision();
        if revision != self.last_revision {
            self.last_revision = revision;
            self.refresh_live_state();
        }
    }

    fn poll_fn_check(&mut self, now: Instant) {
        let Some(started) = self.fn_check_started_at else {
            return;
        };
        let vk = self.runtime.detected_fn_vk.swap(0, Ordering::Relaxed);
        if vk != 0 {
            if is_regular_typing_key(vk) {
                // Keep listening: only a real Fn key may end the check early.
                self.fn_check_rejected = Some(vk);
                self.runtime.fn_test_mode.store(true, Ordering::Relaxed);
            } else {
                self.cancel_fn_check();
                self.adopt_hardware_fn(vk);
                return;
            }
        }
        if now.duration_since(started) >= FN_CHECK_WINDOW {
            self.cancel_fn_check();
            self.apply_hidden_fn(true);
        }
    }

    fn poll_key_detection(&mut self) {
        if !self.detect_pending || self.runtime.detect_next_key_mode.load(Ordering::Relaxed) {
            return;
        }
        self.detect_pending = false;
        let vk = self.runtime.detected_vk.swap(0, Ordering::Relaxed);
        if vk != 0 {
            self.selected_vk = vk;
            self.status = format!("Detected {} (0x{vk:02X}).", self.key_name(vk));
        }
    }

    fn poll_hotkey_recording(&mut self) {
        let Some(target) = self.recording else {
            return;
        };
        if self.runtime.record_hotkey_mode.load(Ordering::Relaxed) {
            return;
        }
        self.recording = None;
        let recorded = self
            .runtime
            .recorded_hotkey
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        let Some(chord) = recorded else {
            return;
        };
        let shown = chord.display();
        match target {
            HotkeyTarget::NewShortcut => {
                self.new_shortcut_trigger = Some(chord);
                self.status = format!("Recorded trigger [{shown}].");
            }
            HotkeyTarget::LanguageToggle => {
                self.record();
                self.config.language_toggle_hotkey = chord;
                self.commit();
                self.status = format!("Language Swap toggle hotkey set to [{shown}].");
            }
            HotkeyTarget::LanguageCycle => {
                self.record();
                self.config.language_cycle_hotkey = chord;
                self.commit();
                self.status = format!("Cycle Language hotkey set to [{shown}].");
            }
        }
    }

    fn refresh_live_state(&mut self) {
        self.fn_held = self.runtime.capslock_fn_held.load(Ordering::Relaxed);
        if self.config.ui_mode == UiMode::RichNative {
            if let Ok(held) = self.runtime.held_physical_keys.lock() {
                self.held_keys.clone_from(&held);
            }
        } else {
            self.held_keys.clear();
        }
        // The cycle hotkey switches language inside the hook; mirror it here.
        let live = self.runtime.current_active_language_id();
        if live != self.config.active_language_id && self.config.enabled_languages.contains(&live)
        {
            self.config.active_language_id = live;
        }
    }

    fn enter_workspace(&mut self) {
        self.step = OnboardingStep::Workspace;
        self.returning_started_at = None;
        self.setup_from_workspace = false;
    }

    // -----------------------------------------------------------------------
    // Update
    // -----------------------------------------------------------------------

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => self.on_tick(),
            Message::WindowResized(size) => {
                if size.width < 1.0 || size.height < 1.0 {
                    // Windows reports a zero size when the window is minimized.
                    if self.config.minimize_to_tray
                        && !self.runtime.window_hidden_to_tray.load(Ordering::Relaxed)
                        && tray::hide_main_window_to_tray(&self.runtime)
                    {
                        self.status =
                            "Bindr is running in the system tray. Click the tray icon to reopen."
                                .to_string();
                    }
                } else {
                    self.window_size = size;
                }
            }

            // ---------------- Setup flow ----------------
            Message::GetStarted => {
                self.step = OnboardingStep::FnKeyCheck;
                self.fn_check_outcome = None;
            }
            Message::StartFnCheck => {
                self.runtime.detected_fn_vk.store(0, Ordering::Relaxed);
                self.runtime.fn_test_mode.store(true, Ordering::Relaxed);
                self.fn_check_started_at = Some(Instant::now());
                self.fn_check_outcome = None;
                self.fn_check_rejected = None;
            }
            Message::FnHiddenUseCapsLock => {
                self.cancel_fn_check();
                self.apply_hidden_fn(false);
            }
            Message::SetFnTrigger(vk) => {
                self.record();
                if vk == VK_HARDWARE_FN {
                    self.config.capslock_fn.has_hardware_fn = true;
                }
                self.set_fn_trigger(vk);
                self.commit();
                self.status = format!("Virtual Fn trigger set to {}.", trigger_name(vk));
            }
            Message::ShowHardwareFnKey(show) => {
                self.record();
                self.config.capslock_fn.has_hardware_fn = show;
                if !show && self.config.capslock_fn.trigger_vk == VK_HARDWARE_FN {
                    self.set_fn_trigger(VK_CAPITAL);
                }
                self.commit();
            }
            Message::ContinueToDesign => {
                self.cancel_fn_check();
                self.step = OnboardingStep::DesignChoice;
            }
            Message::BackToFnCheck => self.step = OnboardingStep::FnKeyCheck,
            Message::CancelSetup => {
                self.cancel_fn_check();
                self.enter_workspace();
            }
            Message::ChooseDesign(mode) => {
                self.record();
                self.config.ui_mode = mode;
                self.config.has_completed_setup = true;
                self.config.has_checked_fn = true;
                self.commit();
                self.held_keys.clear();
                self.enter_workspace();
                self.status = format!(
                    "{} design selected. Settings saved to %APPDATA%\\Bindr.",
                    mode.label()
                );
            }
            Message::EnterWorkspace => self.enter_workspace(),

            // ---------------- Sidebar ----------------
            Message::OpenSetup => {
                self.step = OnboardingStep::FnKeyCheck;
                self.setup_from_workspace = true;
                self.fn_check_outcome = None;
                self.fn_check_rejected = None;
            }
            Message::SetUiMode(mode) => {
                if mode != self.config.ui_mode {
                    self.record();
                    self.config.ui_mode = mode;
                    self.commit();
                    self.held_keys.clear();
                    self.status = format!("Switched to the {} design.", mode.short_label());
                }
            }
            Message::SelectTab(tab) => self.tab = tab,
            Message::MinimizeToTray => {
                self.status = if tray::hide_main_window_to_tray(&self.runtime) {
                    "Bindr is running in the system tray. Click the tray icon to reopen."
                        .to_string()
                } else {
                    "Could not find the Bindr window to hide.".to_string()
                };
            }
            Message::SetLanguageSwap(on) => {
                self.runtime.language_swap_active.store(on, Ordering::Relaxed);
                self.runtime.request_ui_repaint();
                self.status = if on {
                    "Language Swap is on.".to_string()
                } else {
                    "Language Swap is off.".to_string()
                };
            }
            Message::TogglePause => {
                if self.runtime.panic_triggered.load(Ordering::Relaxed) {
                    self.runtime.clear_panic();
                    self.status = "Panic cleared. Engine resumed.".to_string();
                } else {
                    let paused = !self.runtime.paused_by_user.load(Ordering::Relaxed);
                    self.runtime.paused_by_user.store(paused, Ordering::Relaxed);
                    if paused {
                        self.runtime.release_active_remaps();
                    }
                    self.runtime.request_ui_repaint();
                    self.status = if paused {
                        "Engine paused. Keys pass through untouched.".to_string()
                    } else {
                        "Engine resumed.".to_string()
                    };
                }
            }
            Message::ClearPanic => {
                self.runtime.clear_panic();
                self.status = "Panic cleared. Engine resumed.".to_string();
            }

            // ---------------- Header & keyboard ----------------
            Message::SizeChanged(size) => {
                self.record();
                self.config.keyboard_size = size;
                self.commit();
            }
            Message::LayoutChanged(layout) => {
                self.record();
                self.config.keyboard_layout = layout;
                self.commit();
            }
            Message::SetLayerView(layer) => self.layer_view = layer,
            Message::DetectPhysicalKey => {
                if self.detect_pending {
                    self.runtime
                        .detect_next_key_mode
                        .store(false, Ordering::Relaxed);
                    self.detect_pending = false;
                } else {
                    self.runtime.detected_vk.store(0, Ordering::Relaxed);
                    self.runtime
                        .detect_next_key_mode
                        .store(true, Ordering::Relaxed);
                    self.detect_pending = true;
                    self.status = "Press any physical key to select it.".to_string();
                }
            }
            Message::Undo => {
                if let Some(previous) = self.history.undo(&self.config) {
                    self.config = previous;
                    self.last_override_edit = None;
                    self.commit();
                    self.status = "Undid the last change.".to_string();
                }
            }
            Message::Redo => {
                if let Some(next) = self.history.redo(&self.config) {
                    self.config = next;
                    self.last_override_edit = None;
                    self.commit();
                    self.status = "Redid the change.".to_string();
                }
            }
            Message::CanvasEvent(event) => self.on_canvas_event(event),

            // ---------------- Remap tab ----------------
            Message::ResetSelectedKey => self.assign(None),
            Message::AssignAction(action) => self.assign(Some(action)),
            Message::SetFnEnabled(on) => {
                self.record();
                self.config.capslock_fn.enabled = on;
                self.commit();
            }
            Message::SetTapAction(action) => {
                self.record();
                self.config.capslock_fn.tap_action = action;
                self.commit();
            }
            Message::ApplySurvivalPreset => {
                self.record();
                self.config.capslock_fn.layer_binds = default_fn_layer_binds();
                self.config.capslock_fn.enabled = true;
                self.layer_view = LayerView::FnCapsLock;
                self.commit();
                self.status = "60% survival preset applied: arrows, media, F1–F12 and navigation on the Fn layer.".to_string();
            }
            Message::SelectPaletteCategory(category) => self.palette_category = category,
            Message::ToggleChordModifier(modifier) => {
                let draft = &mut self.chord_draft;
                match modifier {
                    ChordModifier::Ctrl => draft.ctrl = !draft.ctrl,
                    ChordModifier::Alt => draft.alt = !draft.alt,
                    ChordModifier::Shift => draft.shift = !draft.shift,
                    ChordModifier::Win => draft.win = !draft.win,
                }
            }
            Message::ChordKeyPicked(choice) => self.chord_draft.key = Some(choice),
            Message::AssignCustomChord => match self.chord_draft.key {
                Some(choice) => {
                    let d = &self.chord_draft;
                    let action = chord(d.ctrl, d.alt, d.shift, d.win, choice.vk);
                    self.assign(Some(action));
                }
                None => self.status = "Pick a key for the chord first.".to_string(),
            },
            Message::TextMacroChanged(value) => self.text_macro = value,
            Message::AssignTextMacro => {
                if self.text_macro.is_empty() {
                    self.status = "Type the text the key should produce first.".to_string();
                } else {
                    let action = RemapAction::Text(self.text_macro.clone());
                    self.assign(Some(action));
                }
            }

            // ---------------- Media & Shortcuts tab ----------------
            Message::TestMedia(media) => {
                trigger_media_action(media);
                self.status = format!("Sent {}.", media.label());
            }
            Message::ShortcutToggled(index, on) => {
                if index < self.config.shortcuts.len() {
                    self.record();
                    self.config.shortcuts[index].enabled = on;
                    self.commit();
                }
            }
            Message::RemoveShortcut(index) => {
                if index < self.config.shortcuts.len() {
                    self.record();
                    let removed = self.config.shortcuts.remove(index);
                    self.commit();
                    self.status = format!("Removed shortcut \"{}\".", removed.name);
                }
            }
            Message::NewShortcutNameChanged(name) => self.new_shortcut_name = name,
            Message::NewShortcutMediaPicked(media) => self.new_shortcut_media = media,
            Message::RecordHotkey(target) => {
                if self.recording == Some(target) {
                    self.runtime
                        .record_hotkey_mode
                        .store(false, Ordering::Relaxed);
                    self.recording = None;
                } else {
                    if let Ok(mut slot) = self.runtime.recorded_hotkey.lock() {
                        *slot = None;
                    }
                    self.runtime
                        .record_hotkey_mode
                        .store(true, Ordering::Relaxed);
                    self.recording = Some(target);
                    self.status = "Press the full key combination now…".to_string();
                }
            }
            Message::AddShortcut => self.add_shortcut(),

            // ---------------- Language Swap tab ----------------
            Message::LanguageCycleToggled(id, include) => {
                self.record();
                let langs = &mut self.config.enabled_languages;
                if include {
                    if !langs.contains(&id) {
                        langs.push(id);
                    }
                } else {
                    langs.retain(|lang| *lang != id);
                    if self.config.active_language_id == id {
                        if let Some(first) = self.config.enabled_languages.first() {
                            self.config.active_language_id = first.clone();
                        }
                    }
                }
                self.commit();
            }
            Message::ActivateLanguage(id) => {
                self.record();
                if !self.config.enabled_languages.contains(&id) {
                    self.config.enabled_languages.push(id.clone());
                }
                self.config.active_language_id = id;
                self.layer_view = LayerView::LanguagePreview;
                self.commit();
                if let Some(pack) = self.active_pack() {
                    self.status = format!(
                        "{} ({}) is the active language, previewed on the keyboard.",
                        pack.native_name, pack.badge
                    );
                }
            }
            Message::TypingTestChanged(value) => self.typing_test = value,
            Message::LanguageOverrideChanged(vk, value) => {
                let lang = self.config.active_language_id.clone();
                let field = Some((lang.clone(), vk));
                if self.last_override_edit != field {
                    self.record();
                    self.last_override_edit = field;
                }
                let overrides = &mut self.config.custom_language_overrides;
                let map = overrides.entry(lang.clone()).or_default();
                if value.is_empty() {
                    map.remove(&vk);
                    if map.is_empty() {
                        overrides.remove(&lang);
                    }
                } else {
                    map.insert(vk, value);
                }
                self.commit();
            }

            // ---------------- Safety & Settings tab ----------------
            Message::SetGameMode(mode) => {
                self.record();
                self.config.game_mode = mode;
                self.commit();
                if mode != GameModeBehavior::Normal {
                    self.runtime.release_active_remaps();
                }
                self.status = format!("Game mode: {}.", mode.label());
            }
            Message::AutoDetectGamesToggled(on) => {
                self.record();
                self.config.auto_detect_games = on;
                self.commit();
            }
            Message::NewGameExeChanged(value) => self.new_game_exe = value,
            Message::AddGameExe => {
                let mut exe = self.new_game_exe.trim().to_ascii_lowercase();
                if exe.is_empty() {
                    self.status = "Type a game executable name first, e.g. game.exe.".to_string();
                } else {
                    if !exe.ends_with(".exe") {
                        exe.push_str(".exe");
                    }
                    self.record();
                    self.config.watched_game_exes.insert(exe.clone());
                    self.commit();
                    self.new_game_exe.clear();
                    self.status = format!("Now watching {exe}.");
                }
            }
            Message::RemoveGameExe(exe) => {
                self.record();
                self.config.watched_game_exes.remove(&exe);
                self.commit();
            }
            Message::RelaunchAsAdmin => match relaunch_as_admin() {
                Ok(()) => {
                    self.runtime.release_active_remaps();
                    tray::remove_system_tray_icon();
                    return iced::exit();
                }
                Err(err) => self.status = err,
            },
            Message::MinimizeToTrayToggled(on) => {
                self.record();
                self.config.minimize_to_tray = on;
                self.commit();
            }
        }
        Task::none()
    }

    /// Applies `action` (or the default when `None`) to the selected key on the editing layer.
    fn assign(&mut self, action: Option<RemapAction>) {
        let layer = self.edit_layer();
        let vk = self.selected_vk;
        let summary = action
            .as_ref()
            .map(RemapAction::short_summary)
            .unwrap_or_else(|| "Default".to_string());
        self.record();
        self.config.apply_layer_remap(layer, vk, action);
        self.commit();
        self.status = format!("{} → {summary} on {}.", self.key_name(vk), layer_name(layer));
    }

    fn add_shortcut(&mut self) {
        let name = self.new_shortcut_name.trim().to_string();
        let Some(trigger) = self.new_shortcut_trigger.clone() else {
            self.status = "Record a trigger hotkey first.".to_string();
            return;
        };
        if name.is_empty() {
            self.status = "Give the shortcut a name first.".to_string();
            return;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        self.record();
        self.config.shortcuts.push(ShortcutBinding {
            id: format!("custom_{stamp}"),
            name: name.clone(),
            trigger,
            action: RemapAction::Media(self.new_shortcut_media),
            enabled: true,
        });
        self.commit();
        self.new_shortcut_name.clear();
        self.new_shortcut_trigger = None;
        self.status = format!("Added shortcut \"{name}\".");
    }

    fn on_canvas_event(&mut self, event: KeyboardCanvasEvent) {
        match event {
            KeyboardCanvasEvent::SelectKey(vk) => self.selected_vk = vk,
            KeyboardCanvasEvent::HoverKey(vk) => self.hovered_vk = vk,
            KeyboardCanvasEvent::SwapKeys { src_vk, dst_vk } => {
                let layer = self.edit_layer();
                let before = self.config.clone();
                if self.config.swap_layer_keys(self.layer_view, src_vk, dst_vk) {
                    if self.step == OnboardingStep::Workspace {
                        self.history.record_before_change(&before);
                    }
                    self.last_override_edit = None;
                    self.selected_vk = dst_vk;
                    self.commit();
                    self.status = format!(
                        "Swapped {} ⇄ {} on {}",
                        self.key_name(src_vk),
                        self.key_name(dst_vk),
                        layer_name(layer)
                    );
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // View
    // -----------------------------------------------------------------------

    pub fn view(&self) -> El<'_> {
        match self.step {
            OnboardingStep::WelcomeCard => self.view_welcome(),
            OnboardingStep::FnKeyCheck => self.view_fn_check(),
            OnboardingStep::DesignChoice => self.view_design_choice(),
            OnboardingStep::ReturningWelcome => self.view_returning(),
            OnboardingStep::Workspace => self.view_workspace(),
        }
    }

    // ---------------- Setup flow ----------------

    fn view_welcome(&self) -> El<'_> {
        let card = column![
            image(self.logo.clone()).width(160.0).height(160.0),
            txt("Bindr", 46.0, CREAM).font(BOLD),
            txt(TAGLINE, 15.0, TEXT_MUTED)
                .width(Length::Fill)
                .align_x(Horizontal::Center),
            Space::with_height(6.0),
            button(txt("Get Started", 17.0, CREAM).font(SEMIBOLD))
                .padding([12, 44])
                .style(primary_button)
                .on_press(Message::GetStarted),
            txt(
                "Step 1 of 3  •  Setup takes under a minute  •  Settings stay on this PC",
                12.0,
                with_alpha(TEXT_MUTED, 0.75)
            ),
        ]
        .spacing(14)
        .align_x(Alignment::Center);

        backdrop(hero_card(card, 540.0))
    }

    fn view_fn_check(&self) -> El<'_> {
        let mut body = Column::new().spacing(14).width(Length::Fill);

        body = body.push(step_header(
            "Step 2 of 3",
            "Fn Key Check",
            "Most 60% and laptop keyboards handle Fn inside their firmware, so Windows never sees it. \
             Bindr checks whether yours reports Fn, and otherwise gives you a Tap-Hold Virtual Fn.",
        ));

        if let Some(started) = self.fn_check_started_at {
            let remaining = FN_CHECK_WINDOW
                .saturating_sub(started.elapsed())
                .as_secs_f32();
            let mut banner_body = column![txt(
                format!("Press your physical Fn key now... ({remaining:.1}s)"),
                18.0,
                GOLD
            )
            .font(BOLD)]
            .spacing(6);
            banner_body = banner_body.push(match self.fn_check_rejected {
                Some(vk) => txt(
                    format!(
                        "Ignored {} — that's a regular typing key. Press only the Fn key.",
                        self.key_name(vk)
                    ),
                    13.0,
                    AMBER,
                ),
                None => txt(
                    "Letters, digits, Space and CapsLock are ignored, so only a real Fn key counts.",
                    13.0,
                    TEXT_MUTED,
                ),
            });
            body = body.push(banner(banner_body, GOLD));
        } else {
            body = body.push(
                row![
                    button(txt("Test My Physical Fn Key (3s Check)", 15.0, CREAM).font(SEMIBOLD))
                        .padding([12, 20])
                        .style(primary_button)
                        .on_press(Message::StartFnCheck),
                    button(txt("My Keyboard Hides Fn (Use CapsLock)", 15.0, TEXT_BODY))
                        .padding([12, 20])
                        .style(secondary_button)
                        .on_press(Message::FnHiddenUseCapsLock),
                ]
                .spacing(12)
                .wrap(),
            );
        }

        match self.fn_check_outcome {
            Some(FnCheckOutcome::Detected(vk)) => {
                body = body.push(banner(
                    column![
                        txt(
                            format!("✓ Physical Fn key recognized (VK 0x{vk:02X})"),
                            17.0,
                            EMERALD
                        )
                        .font(BOLD),
                        txt(
                            "The dedicated Fn key is now enabled on your visual keyboard. Hold it to \
                             reach the Fn layer: arrows, media keys, F1–F12 and navigation.",
                            13.5,
                            TEXT_BODY
                        ),
                    ]
                    .spacing(6),
                    EMERALD,
                ));
            }
            Some(FnCheckOutcome::Hidden { timed_out }) => {
                let headline = if timed_out {
                    "No Fn key reached Windows — your keyboard hides it in firmware"
                } else {
                    "Using a Tap-Hold Virtual Fn instead of a hardware Fn key"
                };
                let trigger = trigger_name(fn_trigger_vk(&self.config));
                body = body.push(banner(
                    column![
                        txt(headline, 17.0, LAVENDER).font(BOLD),
                        txt(
                            format!(
                                "Bindr hid the dead Fn key from your visual keyboard and set up {trigger} \
                                 as a Tap-Hold Virtual Fn: tap it for its normal action, hold it for the Fn layer."
                            ),
                            13.5,
                            TEXT_BODY
                        ),
                        txt("Virtual Fn trigger", 12.0, TEXT_MUTED).font(SEMIBOLD),
                        self.trigger_pills(false),
                        styled_toggler(
                            self.config.capslock_fn.has_hardware_fn,
                            "Show hardware Fn key on visual keyboard",
                            Message::ShowHardwareFnKey
                        ),
                    ]
                    .spacing(8),
                    LAVENDER,
                ));
            }
            None => {}
        }

        let mut footer = Row::new().spacing(12).align_y(Alignment::Center);
        if self.setup_from_workspace {
            footer = footer.push(
                button(txt("Cancel / Back to Workspace", 14.0, TEXT_BODY))
                    .padding([11, 18])
                    .style(secondary_button)
                    .on_press(Message::CancelSetup),
            );
        }
        footer = footer.push(horizontal_space()).push(
            button(txt("Continue to Design Choice →", 15.0, CREAM).font(SEMIBOLD))
                .padding([12, 24])
                .style(primary_button)
                .on_press(Message::ContinueToDesign),
        );
        body = body.push(Space::with_height(4.0)).push(footer);

        backdrop(hero_card(body, 680.0))
    }

    fn view_design_choice(&self) -> El<'_> {
        let cards = row![
            self.design_card(
                UiMode::Minimalistic,
                "Low-Spec / Flat 2D",
                "Ultra-clean flat 2D schematic with crisp 1px borders and zero idle keystroke animations."
            ),
            self.design_card(
                UiMode::RichNative,
                "Rich Native / 3D Amethyst",
                "3D mechanical keycaps with raised bevels, live keypress travel, and amethyst illumination."
            ),
        ]
        .spacing(18);

        let mut footer = Row::new().spacing(12).align_y(Alignment::Center).push(
            button(txt("← Back to Fn Check", 14.0, TEXT_BODY))
                .padding([10, 16])
                .style(secondary_button)
                .on_press(Message::BackToFnCheck),
        );
        footer = footer.push(horizontal_space()).push(txt(
            "You can switch designs anytime from the sidebar.",
            12.5,
            TEXT_MUTED,
        ));

        let body = column![
            step_header(
                "Step 3 of 3",
                "Choose Your Design",
                "Both designs edit the same layout. Pick the one that suits this PC."
            ),
            cards,
            footer,
        ]
        .spacing(18);

        backdrop(hero_card(body, 900.0))
    }

    fn design_card(
        &self,
        mode: UiMode,
        badge_text: &'static str,
        description: &'static str,
    ) -> El<'_> {
        let accent = if mode == UiMode::RichNative {
            LAVENDER
        } else {
            TEXT_MUTED
        };
        let current = self.config.has_completed_setup && self.config.ui_mode == mode;
        let preview: Canvas<MiniDesignPreviewProgram, Message> =
            canvas(MiniDesignPreviewProgram::new(mode))
                .width(Length::Fill)
                .height(135.0);

        let mut header = row![
            txt(mode.short_label(), 22.0, CREAM).font(BOLD),
            badge(badge_text, accent),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        if current {
            header = header.push(horizontal_space()).push(badge("Current", EMERALD));
        }

        let content = column![
            header,
            container(preview)
                .width(Length::Fill)
                .style(move |_| surface(INPUT_BG, SUBTLE_LINE, 10.0)),
            txt(description, 13.5, TEXT_BODY).height(40.0),
            button(
                txt("Choose", 16.0, CREAM)
                    .font(SEMIBOLD)
                    .width(Length::Fill)
                    .align_x(Horizontal::Center)
            )
            .width(Length::Fill)
            .padding([11, 16])
            .style(primary_button)
            .on_press(Message::ChooseDesign(mode)),
        ]
        .spacing(12);

        container(content)
            .padding(16)
            .width(Length::FillPortion(1))
            .style(move |_| {
                let border = if current { AMETHYST } else { SUBTLE_LINE };
                surface(CARD_ELEVATED, border, 14.0)
            })
            .into()
    }

    fn view_returning(&self) -> El<'_> {
        let elapsed = self
            .returning_started_at
            .map(|start| start.elapsed().as_secs_f32())
            .unwrap_or(1.0);
        let fade = (elapsed / 0.35).clamp(0.0, 1.0);
        let content = column![
            image(self.logo.clone()).width(140.0).height(140.0),
            txt("Bindr", 44.0, with_alpha(CREAM, fade)).font(BOLD),
            txt(
                format!(
                    "Entering workspace ({} mode)...",
                    self.config.ui_mode.short_label()
                ),
                15.0,
                with_alpha(TEXT_MUTED, fade)
            ),
            txt("Click anywhere to skip", 11.5, with_alpha(TEXT_MUTED, 0.5 * fade)),
        ]
        .spacing(12)
        .align_x(Alignment::Center);

        mouse_area(
            center(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| surface(PANEL_BG, PANEL_BG, 0.0)),
        )
        .on_press(Message::EnterWorkspace)
        .into()
    }

    // ---------------- Workspace ----------------

    fn view_workspace(&self) -> El<'_> {
        let tab_content = match self.tab {
            WorkspaceTab::Remap => self.view_remap_tab(),
            WorkspaceTab::Shortcuts => self.view_shortcuts_tab(),
            WorkspaceTab::Languages => self.view_languages_tab(),
            WorkspaceTab::Safety => self.view_safety_tab(),
        };

        let main = column![
            self.view_header(),
            self.view_keyboard(),
            self.view_key_status_strip(),
            scrollable(container(tab_content).padding(iced::Padding {
                right: 14.0,
                ..iced::Padding::ZERO
            }))
            .height(Length::Fill),
        ]
        .spacing(12);

        let divider = container(Space::new(1.0, Length::Fill))
            .style(|_| surface(SUBTLE_LINE, SUBTLE_LINE, 0.0));

        row![
            self.view_sidebar(),
            divider,
            container(main)
                .padding(WORKSPACE_PADDING)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| surface(WINDOW_BG, WINDOW_BG, 0.0)),
        ]
        .into()
    }

    fn view_sidebar(&self) -> El<'_> {
        let privilege = if self.is_admin {
            badge("Admin", GOLD)
        } else {
            badge("Standard", EMERALD)
        };
        let brand = row![
            image(self.app_icon.clone()).width(36.0).height(36.0),
            column![
                txt("BINDR", 19.0, CREAM).font(BOLD),
                txt(format!("v{}", env!("CARGO_PKG_VERSION")), 11.0, TEXT_MUTED),
            ]
            .spacing(0),
            horizontal_space(),
            privilege,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mode_switch = container(
            row(
                [UiMode::Minimalistic, UiMode::RichNative].map(|mode| {
                    let active = self.config.ui_mode == mode;
                    button(
                        txt(mode.short_label(), 13.0, if active { CREAM } else { TEXT_MUTED })
                            .font(SEMIBOLD)
                            .width(Length::Fill)
                            .align_x(Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(segment_button(active))
                    .on_press(Message::SetUiMode(mode))
                    .into()
                }),
            )
            .spacing(4),
        )
        .padding(4)
        .style(|_| surface(INPUT_BG, SUBTLE_LINE, 10.0));

        let nav = Column::with_children(WorkspaceTab::ALL.map(|tab| {
            let active = self.tab == tab;
            let color = if active { CREAM } else { TEXT_MUTED };
            button(
                row![
                    txt(tab.glyph(), 15.0, if active { LAVENDER } else { TEXT_MUTED })
                        .width(22.0),
                    txt(tab.label(), 14.5, color).font(SEMIBOLD),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(nav_button(active))
            .on_press(Message::SelectTab(tab))
            .into()
        }))
        .spacing(4);

        let utilities = column![
            section_label("UTILITIES"),
            button(txt("Setup / Fn Check", 13.5, TEXT_BODY))
                .width(Length::Fill)
                .padding([8, 12])
                .style(secondary_button)
                .on_press(Message::OpenSetup),
            button(txt("Minimize to Tray", 13.5, TEXT_BODY))
                .width(Length::Fill)
                .padding([8, 12])
                .style(secondary_button)
                .on_press(Message::MinimizeToTray),
        ]
        .spacing(6);

        let content = column![
            brand,
            mode_switch,
            section_label("WORKSPACE"),
            nav,
            utilities,
            vertical_space(),
            self.view_engine_card(),
        ]
        .spacing(14);

        container(content)
            .width(SIDEBAR_WIDTH)
            .height(Length::Fill)
            .padding(16)
            .style(|_| surface(PANEL_BG, PANEL_BG, 0.0))
            .into()
    }

    fn view_engine_card(&self) -> El<'_> {
        let rt = &self.runtime;
        let panic = rt.panic_triggered.load(Ordering::Relaxed);
        let paused = rt.paused_by_user.load(Ordering::Relaxed);
        let game = rt.effective_game_mode();
        let (status_label, status_color) = if panic {
            ("● PAUSED (PANIC)", CORAL)
        } else if paused || game == GameModeBehavior::FullPause {
            ("● PAUSED", AMBER)
        } else if game == GameModeBehavior::GamingSafe {
            ("● GAMING SAFE", CORAL)
        } else {
            ("● ACTIVE", EMERALD)
        };

        let lang_on = rt.language_swap_active.load(Ordering::Relaxed);
        let (lang_label, lang_color) = match (self.active_pack(), lang_on) {
            (Some(pack), true) => (
                format!("LANG: {} ({}) ON", pack.native_name, pack.badge),
                LAVENDER,
            ),
            (Some(pack), false) => (format!("LANG: {} OFF", pack.badge), TEXT_MUTED),
            (None, true) => ("LANG: ON".to_string(), LAVENDER),
            (None, false) => ("LANG: OFF".to_string(), TEXT_MUTED),
        };

        let (engine_label, engine_style): (&str, ButtonStyle) = if panic {
            ("Clear Panic & Resume", danger_button)
        } else if paused {
            ("Resume Engine", primary_button)
        } else {
            ("Pause Engine", secondary_button)
        };

        let events = rt.total_remaps_fired.load(Ordering::Relaxed);
        let content = column![
            row![
                txt("ENGINE", 11.0, TEXT_MUTED).font(SEMIBOLD),
                horizontal_space(),
                badge(status_label, status_color),
            ]
            .align_y(Alignment::Center),
            button(txt(lang_label, 12.5, lang_color).font(SEMIBOLD))
                .width(Length::Fill)
                .padding([7, 10])
                .style(segment_button(lang_on))
                .on_press(Message::SetLanguageSwap(!lang_on)),
            button(
                txt(engine_label, 13.0, CREAM)
                    .font(SEMIBOLD)
                    .width(Length::Fill)
                    .align_x(Horizontal::Center)
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(engine_style)
            .on_press(Message::TogglePause),
            txt(format!("Events: {events}"), 12.0, TEXT_MUTED),
        ]
        .spacing(8);

        container(content)
            .padding(12)
            .width(Length::Fill)
            .style(|_| surface(CARD_BG, SUBTLE_LINE, 12.0))
            .into()
    }

    fn view_header(&self) -> El<'_> {
        let detect: El<'_> = if self.detect_pending {
            button(txt("Press any key...", 13.5, PANEL_BG).font(BOLD))
                .padding([8, 14])
                .style(gold_button)
                .on_press(Message::DetectPhysicalKey)
                .into()
        } else {
            button(txt("Detect Physical Key", 13.5, TEXT_BODY))
                .padding([8, 14])
                .style(secondary_button)
                .on_press(Message::DetectPhysicalKey)
                .into()
        };
        let undo_label = match self.history.undo_len() {
            0 => "Undo".to_string(),
            n => format!("Undo ({n})"),
        };
        let redo_label = match self.history.redo_len() {
            0 => "Redo".to_string(),
            n => format!("Redo ({n})"),
        };

        let top = row![
            labeled(
                "Size",
                tooltip(
                    pick_list(
                        &KeyboardSize::ALL[..],
                        Some(self.config.keyboard_size),
                        Message::SizeChanged
                    )
                    .width(240.0)
                    .padding([7, 10]),
                    container(txt(self.config.keyboard_size.description(), 12.5, TEXT_BODY))
                        .padding([6, 10])
                        .style(|_| surface(CARD_ELEVATED, SUBTLE_LINE, 8.0)),
                    tooltip::Position::Bottom,
                )
                .into()
            ),
            labeled(
                "Layout",
                pick_list(
                    &KeyboardLayoutKind::ALL[..],
                    Some(self.config.keyboard_layout),
                    Message::LayoutChanged
                )
                .width(210.0)
                .padding([7, 10])
                .into()
            ),
            horizontal_space(),
            detect,
            button(txt(undo_label, 13.5, TEXT_BODY))
                .padding([8, 14])
                .style(secondary_button)
                .on_press_maybe(self.history.can_undo().then_some(Message::Undo)),
            button(txt(redo_label, 13.5, TEXT_BODY))
                .padding([8, 14])
                .style(secondary_button)
                .on_press_maybe(self.history.can_redo().then_some(Message::Redo)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let layers = [
            (LayerView::Base, LayerView::Base.label().to_string()),
            (LayerView::FnCapsLock, self.fn_layer_label()),
            (
                LayerView::LanguagePreview,
                LayerView::LanguagePreview.label().to_string(),
            ),
        ];
        let layer_pills = container(
            row(layers.map(|(layer, label)| {
                let active = self.layer_view == layer;
                button(txt(label, 13.0, if active { CREAM } else { TEXT_MUTED }).font(SEMIBOLD))
                    .padding([6, 14])
                    .style(segment_button(active))
                    .on_press(Message::SetLayerView(layer))
                    .into()
            }))
            .spacing(4),
        )
        .padding(4)
        .style(|_| surface(INPUT_BG, SUBTLE_LINE, 10.0));

        let bottom = row![
            layer_pills,
            horizontal_space(),
            txt(&self.status, 12.5, TEXT_MUTED),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        column![top, bottom].spacing(10).into()
    }

    fn view_keyboard(&self) -> El<'_> {
        let program = KeyboardCanvasProgram::new(
            &self.config,
            &self.held_keys,
            self.layer_view,
            self.selected_vk,
            self.fn_held,
            &self.config.active_language_id,
        );
        let available =
            (self.window_size.width - SIDEBAR_WIDTH - 1.0 - WORKSPACE_PADDING * 2.0).max(320.0);
        let height = program
            .preferred_size(available)
            .height
            .min(self.window_size.height * 0.40)
            .max(150.0);
        Element::from(canvas(program).width(Length::Fill).height(height))
            .map(Message::CanvasEvent)
    }

    fn view_key_status_strip(&self) -> El<'_> {
        let vk = self.hovered_vk.unwrap_or(self.selected_vk);
        let summary = key_overlay_summary(&self.config, vk, &self.config.active_language_id);
        let lang_badge = self
            .active_pack()
            .map(|pack| pack.badge.clone())
            .unwrap_or_else(|| "--".to_string());

        let item = |label: String, value: String, color: Color| -> El<'_> {
            row![
                txt(label, 12.5, TEXT_MUTED),
                txt(value, 12.5, color).font(SEMIBOLD)
            ]
            .spacing(5)
            .into()
        };

        let content = row![
            item(
                "Key:".to_string(),
                format!("{} (0x{:02X})", summary.key_name, summary.vk),
                CREAM
            ),
            item(
                "Base:".to_string(),
                summary.base.unwrap_or_else(|| "Default".to_string()),
                LAVENDER
            ),
            item(
                "Fn Layer:".to_string(),
                summary.fn_layer.unwrap_or_else(|| "None".to_string()),
                if summary.is_fn_key { GOLD } else { AMBER }
            ),
            item(
                format!("Language ({lang_badge}):"),
                summary.language.unwrap_or_else(|| "-".to_string()),
                LILAC
            ),
            horizontal_space(),
            txt(
                "Click any key to select • Drag a key onto another key to swap",
                12.0,
                with_alpha(TEXT_MUTED, 0.8)
            ),
        ]
        .spacing(18)
        .align_y(Alignment::Center);

        container(content)
            .padding([9, 14])
            .width(Length::Fill)
            .style(|_| surface(SECTION_BG, SUBTLE_LINE, 10.0))
            .into()
    }

    // ---------------- Remap tab ----------------

    fn view_remap_tab(&self) -> El<'_> {
        column![
            self.view_inspector(),
            self.view_fn_bar(),
            self.view_palette()
        ]
        .spacing(14)
        .into()
    }

    fn view_inspector(&self) -> El<'_> {
        let vk = self.selected_vk;
        let layer = self.edit_layer();
        let binding: El<'_> = match self.current_binding() {
            Some(action) => badge(action.short_summary(), EMERALD),
            None if layer == LayerView::FnCapsLock && is_fn_key(&self.config, vk) => {
                badge("Fn trigger", GOLD)
            }
            None if layer == LayerView::FnCapsLock => badge("Unbound", TEXT_MUTED),
            None => badge("Default", TEXT_MUTED),
        };

        let targets = [
            (LayerView::Base, "Base Layer".to_string()),
            (LayerView::FnCapsLock, self.fn_layer_label()),
        ];
        let target_pills = row(targets.map(|(target, label)| {
            let active = layer == target;
            button(txt(label, 12.5, if active { CREAM } else { TEXT_MUTED }).font(SEMIBOLD))
                .padding([6, 12])
                .style(segment_button(active))
                .on_press(Message::SetLayerView(target))
                .into()
        }))
        .spacing(4);

        let content = row![
            column![
                txt("SELECTED KEY", 11.0, TEXT_MUTED).font(SEMIBOLD),
                txt(
                    format!("Selected Key: {} (VK 0x{vk:02X})", self.key_name(vk)),
                    16.0,
                    CREAM
                )
                .font(BOLD),
            ]
            .spacing(3),
            horizontal_space(),
            column![
                txt("EDITING", 11.0, TEXT_MUTED).font(SEMIBOLD),
                target_pills
            ]
            .spacing(4),
            column![txt("BINDING", 11.0, TEXT_MUTED).font(SEMIBOLD), binding].spacing(6),
            button(txt("Reset Key to Default", 13.0, CORAL))
                .padding([8, 12])
                .style(danger_button)
                .on_press(Message::ResetSelectedKey),
        ]
        .spacing(16)
        .align_y(Alignment::Center);

        container(content)
            .padding(14)
            .width(Length::Fill)
            .style(card_style)
            .into()
    }

    /// Selector pills for the Virtual Fn trigger key (optionally offering Hardware Fn).
    fn trigger_pills(&self, include_hardware: bool) -> El<'_> {
        let current = fn_trigger_vk(&self.config);
        let mut options: Vec<(u16, &str)> = VIRTUAL_FN_TRIGGERS.to_vec();
        if include_hardware {
            options.push((VK_HARDWARE_FN, "Hardware Fn"));
        }
        row(options.into_iter().map(|(vk, label)| {
            pill(label, current == vk, GOLD, Message::SetFnTrigger(vk))
        }))
        .spacing(6)
        .wrap()
        .into()
    }

    fn view_fn_bar(&self) -> El<'_> {
        let fn_cfg = &self.config.capslock_fn;
        let trigger_vk = fn_trigger_vk(&self.config);
        let trigger = trigger_name(trigger_vk);
        let default_tap_label = format!("Normal {trigger}");
        let tap_options = [
            (default_tap_label, RemapAction::Key(trigger_vk)),
            ("Esc (60% Fav)".to_string(), RemapAction::Key(VK_ESCAPE)),
            (
                "Play/Pause".to_string(),
                RemapAction::Media(MediaAction::PlayPause),
            ),
            ("Lang Toggle".to_string(), RemapAction::ToggleLanguageSwap),
            ("Disabled".to_string(), RemapAction::Disabled),
        ];
        let tap_pills = row(tap_options.into_iter().map(|(label, action)| {
            let active = fn_cfg.tap_action == action;
            pill(label, active, LAVENDER, Message::SetTapAction(action))
        }))
        .spacing(6)
        .wrap();

        let content = column![
            row![
                column![
                    txt("60% VIRTUAL FN", 11.0, GOLD).font(SEMIBOLD),
                    styled_toggler(
                        fn_cfg.enabled,
                        format!("Hold {trigger} as Virtual Fn Layer"),
                        Message::SetFnEnabled
                    ),
                ]
                .spacing(6),
                horizontal_space(),
                button(txt("Apply 60% Survival Preset", 13.5, CREAM).font(SEMIBOLD))
                    .padding([9, 14])
                    .style(primary_button)
                    .on_press(Message::ApplySurvivalPreset),
            ]
            .align_y(Alignment::Center),
            row![
                column![
                    txt(format!("Quick tap {trigger}"), 12.0, TEXT_MUTED),
                    tap_pills
                ]
                .spacing(6)
                .width(Length::FillPortion(1)),
                column![
                    txt("Virtual Fn trigger", 12.0, TEXT_MUTED),
                    self.trigger_pills(true),
                    styled_toggler(
                        fn_cfg.has_hardware_fn,
                        "Show Fn key on keyboard",
                        Message::ShowHardwareFnKey
                    ),
                ]
                .spacing(6)
                .width(Length::FillPortion(1)),
            ]
            .spacing(18),
        ]
        .spacing(12);

        container(content)
            .padding(14)
            .width(Length::Fill)
            .style(|_| surface(CARD_BG, with_alpha(GOLD, 0.35), 12.0))
            .into()
    }

    fn palette_tiles(&self, category: PaletteCategory) -> Vec<(String, RemapAction, Color)> {
        match category {
            PaletteCategory::Media => {
                let mut tiles: Vec<_> = MediaAction::ALL
                    .iter()
                    .map(|m| {
                        (
                            media_tile_label(*m).to_string(),
                            RemapAction::Media(*m),
                            EMERALD,
                        )
                    })
                    .collect();
                tiles.push((
                    "Toggle Language Swap".to_string(),
                    RemapAction::ToggleLanguageSwap,
                    LILAC,
                ));
                tiles.push((
                    "Cycle Language".to_string(),
                    RemapAction::CycleLanguage,
                    LILAC,
                ));
                tiles
            }
            PaletteCategory::Navigation => key_tiles(&[
                (VK_UP, "Up"),
                (VK_LEFT, "Left"),
                (VK_DOWN, "Down"),
                (VK_RIGHT, "Right"),
                (VK_HOME, "Home"),
                (VK_END, "End"),
                (VK_PRIOR, "Page Up"),
                (VK_NEXT, "Page Down"),
                (VK_INSERT, "Insert"),
                (VK_DELETE, "Delete"),
                (VK_SNAPSHOT, "Print Screen"),
                (VK_SCROLL, "Scroll Lock"),
                (VK_PAUSE, "Pause"),
            ]),
            PaletteCategory::FunctionKeys => {
                let mut tiles = key_tiles(&[(VK_ESCAPE, "Esc")]);
                tiles.extend((0..12u16).map(|i| {
                    (
                        format!("F{}", i + 1),
                        RemapAction::Key(VK_F1 + i),
                        LAVENDER,
                    )
                }));
                tiles
            }
            PaletteCategory::Modifiers => key_tiles(&[
                (VK_CAPITAL, "CapsLock"),
                (VK_TAB, "Tab"),
                (VK_RETURN, "Enter"),
                (VK_BACK, "Backspace"),
                (VK_SPACE, "Spacebar"),
                (VK_LSHIFT, "Left Shift"),
                (VK_RSHIFT, "Right Shift"),
                (VK_LCONTROL, "Left Ctrl"),
                (VK_RCONTROL, "Right Ctrl"),
                (VK_LMENU, "Left Alt"),
                (VK_RMENU, "Right Alt"),
                (VK_LWIN, "Left Win"),
                (VK_RWIN, "Right Win"),
                (VK_APPS, "Menu / App"),
                (VK_HARDWARE_FN, "Hardware Fn"),
            ]),
            PaletteCategory::Alphas => {
                let mut tiles: Vec<_> = (VK_A..=VK_Z)
                    .chain(VK_1..=VK_9)
                    .chain(std::iter::once(VK_0))
                    .map(|vk| {
                        (
                            char::from(vk as u8).to_string(),
                            RemapAction::Key(vk),
                            LAVENDER,
                        )
                    })
                    .collect();
                tiles.extend(key_tiles(&[
                    (VK_OEM_3, "` ~"),
                    (VK_OEM_MINUS, "- _"),
                    (VK_OEM_PLUS, "= +"),
                    (VK_OEM_4, "[ {"),
                    (VK_OEM_6, "] }"),
                    (VK_OEM_5, "\\ |"),
                    (VK_OEM_1, "; :"),
                    (VK_OEM_7, "' \""),
                    (VK_OEM_COMMA, ", <"),
                    (VK_OEM_PERIOD, ". >"),
                    (VK_OEM_2, "/ ?"),
                    (VK_OEM_102, "ISO \\"),
                ]));
                tiles
            }
            PaletteCategory::Chords => [
                ("Copy (Ctrl+C)", chord(true, false, false, false, VK_C)),
                ("Paste (Ctrl+V)", chord(true, false, false, false, VK_V)),
                ("Cut (Ctrl+X)", chord(true, false, false, false, VK_X)),
                ("Undo (Ctrl+Z)", chord(true, false, false, false, VK_Z)),
                ("Redo (Ctrl+Y)", chord(true, false, false, false, VK_Y)),
                ("Select All (Ctrl+A)", chord(true, false, false, false, VK_A)),
                ("Task View (Win+Tab)", chord(false, false, false, true, VK_TAB)),
                (
                    "Screenshot (Win+Shift+S)",
                    chord(false, false, true, true, VK_S),
                ),
                ("Lock PC (Win+L)", chord(false, false, false, true, VK_L)),
            ]
            .into_iter()
            .map(|(label, action)| (label.to_string(), action, AMBER))
            .collect(),
        }
    }

    fn tile_grid(&self, tiles: Vec<(String, RemapAction, Color)>) -> El<'_> {
        let current = self.current_binding();
        row(tiles.into_iter().map(|(label, action, accent)| {
            let selected = current == Some(&action)
                || (current.is_none() && action == RemapAction::Key(self.selected_vk));
            button(txt(label, 13.0, if selected { CREAM } else { TEXT_BODY }).font(SEMIBOLD))
                .padding([9, 14])
                .style(tile_button(selected, accent))
                .on_press(Message::AssignAction(action))
                .into()
        }))
        .spacing(8)
        .wrap()
        .into()
    }

    fn view_palette(&self) -> El<'_> {
        let category_tabs = row(PaletteCategory::ALL.map(|category| {
            let active = self.palette_category == category;
            button(
                txt(category.label(), 13.0, if active { CREAM } else { TEXT_MUTED }).font(SEMIBOLD),
            )
            .padding([7, 12])
            .style(segment_button(active))
            .on_press(Message::SelectPaletteCategory(category))
            .into()
        }))
        .spacing(6)
        .wrap();

        let target = format!(
            "Click a tile to assign it to {} on the {}. Changes apply and save instantly.",
            self.key_name(self.selected_vk),
            layer_name(self.edit_layer())
        );

        let mut body = column![
            row![
                txt("KEY PALETTE", 11.0, LAVENDER).font(SEMIBOLD),
                horizontal_space(),
                txt(target, 12.0, TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            category_tabs,
            self.tile_grid(self.palette_tiles(self.palette_category)),
        ]
        .spacing(12);

        if self.palette_category == PaletteCategory::Chords {
            body = body
                .push(self.view_chord_builder())
                .push(self.view_text_macro())
                .push(self.view_disable_row());
        }

        container(body)
            .padding(14)
            .width(Length::Fill)
            .style(card_style)
            .into()
    }

    fn view_chord_builder(&self) -> El<'_> {
        let d = &self.chord_draft;
        let mods = [
            (ChordModifier::Ctrl, "Ctrl", d.ctrl),
            (ChordModifier::Alt, "Alt", d.alt),
            (ChordModifier::Shift, "Shift", d.shift),
            (ChordModifier::Win, "Win", d.win),
        ];
        let mut content = Row::new().spacing(8).align_y(Alignment::Center).push(
            txt("Custom Chord", 13.0, TEXT_MUTED)
                .font(SEMIBOLD)
                .width(110.0),
        );
        for (modifier, label, on) in mods {
            content = content.push(pill(
                label,
                on,
                AMBER,
                Message::ToggleChordModifier(modifier),
            ));
        }
        content = content
            .push(txt("+", 14.0, TEXT_MUTED))
            .push(
                pick_list(
                    &self.key_choices[..],
                    self.chord_draft.key,
                    Message::ChordKeyPicked,
                )
                .placeholder("Key…")
                .width(170.0)
                .padding([6, 10]),
            )
            .push(horizontal_space())
            .push(
                button(txt("Assign Custom Chord", 13.0, CREAM).font(SEMIBOLD))
                    .padding([8, 14])
                    .style(primary_button)
                    .on_press(Message::AssignCustomChord),
            );
        sub_panel(content.into())
    }

    fn view_text_macro(&self) -> El<'_> {
        let content = row![
            txt("Text Macro", 13.0, TEXT_MUTED)
                .font(SEMIBOLD)
                .width(110.0),
            text_input("Any Unicode text, e.g. ¯\\_(ツ)_/¯ or your email", &self.text_macro)
                .on_input(Message::TextMacroChanged)
                .on_submit(Message::AssignTextMacro)
                .padding([7, 10])
                .width(Length::Fill),
            button(txt("Assign Text Macro", 13.0, CREAM).font(SEMIBOLD))
                .padding([8, 14])
                .style(primary_button)
                .on_press(Message::AssignTextMacro),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        sub_panel(content.into())
    }

    fn view_disable_row(&self) -> El<'_> {
        let disabled = self.current_binding() == Some(&RemapAction::Disabled);
        let unmodified = self.current_binding().is_none();
        let content = row![
            button(txt("Disable Key (Block Input)", 13.0, CORAL).font(SEMIBOLD))
                .padding([9, 14])
                .style(tile_button(disabled, CORAL))
                .on_press(Message::AssignAction(RemapAction::Disabled)),
            button(txt("Unmodified / Reset Key", 13.0, TEXT_BODY).font(SEMIBOLD))
                .padding([9, 14])
                .style(tile_button(unmodified, LAVENDER))
                .on_press(Message::ResetSelectedKey),
        ]
        .spacing(8);
        sub_panel(content.into())
    }

    // ---------------- Media & Shortcuts tab ----------------

    fn view_shortcuts_tab(&self) -> El<'_> {
        let media_bar = card(
            column![
                section_heading(
                    "Live Media Test",
                    "Send OS media keys right now to check Spotify, browsers and system volume respond."
                ),
                row(MediaAction::ALL.map(|media| {
                    button(txt(media_tile_label(media), 13.0, TEXT_BODY).font(SEMIBOLD))
                        .padding([8, 12])
                        .style(tile_button(false, EMERALD))
                        .on_press(Message::TestMedia(media))
                        .into()
                }))
                .spacing(8)
                .wrap(),
            ]
            .spacing(10),
        );

        let mut list = Column::new().spacing(8);
        if self.config.shortcuts.is_empty() {
            list = list.push(txt(
                "No global shortcuts yet. Add one below.",
                13.0,
                TEXT_MUTED,
            ));
        }
        for (index, shortcut) in self.config.shortcuts.iter().enumerate() {
            let action_badge = match &shortcut.action {
                RemapAction::Media(media) => media.label().to_string(),
                other => other.short_summary(),
            };
            let row_content = row![
                toggler(shortcut.enabled)
                    .on_toggle(move |on| Message::ShortcutToggled(index, on))
                    .size(20.0)
                    .style(toggler_style),
                txt(
                    &shortcut.name,
                    14.0,
                    if shortcut.enabled { CREAM } else { TEXT_MUTED }
                )
                .font(SEMIBOLD)
                .width(Length::Fill),
                badge(format!("[{}]", shortcut.trigger.display()), LAVENDER),
                txt("→", 14.0, TEXT_MUTED),
                badge(action_badge, EMERALD),
                button(txt("Remove", 12.5, CORAL))
                    .padding([6, 12])
                    .style(danger_button)
                    .on_press(Message::RemoveShortcut(index)),
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            list = list.push(
                container(row_content)
                    .padding([10, 14])
                    .width(Length::Fill)
                    .style(|_| surface(CARD_ELEVATED, SUBTLE_LINE, 10.0)),
            );
        }
        let shortcuts = card(
            column![
                section_heading(
                    "Active Global Shortcuts",
                    "Work in every app. Changes are saved instantly and can be undone."
                ),
                list,
            ]
            .spacing(10),
        );

        let recording = self.recording == Some(HotkeyTarget::NewShortcut);
        let record_label = if recording {
            "Press a key combination…".to_string()
        } else {
            match &self.new_shortcut_trigger {
                Some(chord) => format!("Trigger: [{}] (re-record)", chord.display()),
                None => "Record Trigger Hotkey".to_string(),
            }
        };
        let can_add =
            !self.new_shortcut_name.trim().is_empty() && self.new_shortcut_trigger.is_some();
        let add_card = card(
            column![
                section_heading(
                    "Add New Global Shortcut",
                    "Name it, record the key combination, then pick the media action it fires."
                ),
                row![
                    text_input("Shortcut name, e.g. Spotify Volume Up", &self.new_shortcut_name)
                        .on_input(Message::NewShortcutNameChanged)
                        .padding([8, 10])
                        .width(Length::FillPortion(3)),
                    record_button(record_label, recording, HotkeyTarget::NewShortcut),
                    pick_list(
                        &MediaAction::ALL[..],
                        Some(self.new_shortcut_media),
                        Message::NewShortcutMediaPicked
                    )
                    .padding([8, 10])
                    .width(Length::FillPortion(2)),
                    button(txt("Add Shortcut", 13.5, CREAM).font(SEMIBOLD))
                        .padding([9, 16])
                        .style(primary_button)
                        .on_press_maybe(can_add.then_some(Message::AddShortcut)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(10),
        );

        column![media_bar, shortcuts, add_card].spacing(14).into()
    }

    // ---------------- Language Swap tab ----------------

    fn view_languages_tab(&self) -> El<'_> {
        let swap_on = self.runtime.language_swap_active.load(Ordering::Relaxed);
        let hotkey_card = |title: &'static str,
                           chord: &HotkeyChord,
                           target: HotkeyTarget|
         -> El<'_> {
            let recording = self.recording == Some(target);
            let label = if recording {
                "Press keys…".to_string()
            } else {
                "Record".to_string()
            };
            container(
                row![
                    column![
                        txt(title, 11.5, TEXT_MUTED).font(SEMIBOLD),
                        txt(format!("[{}]", chord.display()), 14.0, LAVENDER).font(BOLD),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    record_button(label, recording, target),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .width(Length::FillPortion(1))
            .style(|_| surface(CARD_ELEVATED, SUBTLE_LINE, 10.0))
            .into()
        };

        let top = card(
            row![
                container(styled_toggler(
                    swap_on,
                    "Zero-Install Language Swap Active",
                    Message::SetLanguageSwap
                ))
                .width(Length::FillPortion(1)),
                hotkey_card(
                    "TOGGLE HOTKEY",
                    &self.config.language_toggle_hotkey,
                    HotkeyTarget::LanguageToggle
                ),
                hotkey_card(
                    "CYCLE LANGUAGE HOTKEY",
                    &self.config.language_cycle_hotkey,
                    HotkeyTarget::LanguageCycle
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );

        let mut packs = Column::new().spacing(8).push(section_heading(
            "Language Packs",
            "Toggle which packs the cycle hotkey visits. Click a pack to make it active.",
        ));
        for pack in &self.packs {
            let active = pack.id == self.config.active_language_id;
            let included = self.config.enabled_languages.contains(&pack.id);
            let id_toggle = pack.id.clone();
            let entry = button(
                row![
                    txt(&pack.native_name, 17.0, if active { CREAM } else { TEXT_BODY })
                        .font(BOLD),
                    txt(&pack.name, 12.5, TEXT_MUTED),
                    horizontal_space(),
                    badge(pack.badge.as_str(), if active { GOLD } else { LILAC }),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(tile_button(active, LILAC))
            .on_press(Message::ActivateLanguage(pack.id.clone()));
            packs = packs.push(
                row![
                    toggler(included)
                        .on_toggle(move |on| Message::LanguageCycleToggled(id_toggle.clone(), on))
                        .size(20.0)
                        .style(toggler_style),
                    entry,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }

        let right: El<'_> = match self.active_pack() {
            Some(pack) => self.view_language_details(pack, swap_on),
            None => card(txt(
                "Pick a language pack on the left to preview and customize it.",
                13.5,
                TEXT_MUTED,
            )),
        };

        column![
            top,
            row![
                container(card(packs)).width(Length::FillPortion(2)),
                container(right).width(Length::FillPortion(3)),
            ]
            .spacing(14),
        ]
        .spacing(14)
        .into()
    }

    fn view_language_details<'a>(&'a self, pack: &'a LanguagePack, swap_on: bool) -> El<'a> {
        let details = column![
            row![
                txt(&pack.native_name, 26.0, CREAM).font(BOLD),
                badge(pack.badge.as_str(), GOLD),
                horizontal_space(),
                badge(
                    if swap_on { "Swap ON" } else { "Swap OFF" },
                    if swap_on { EMERALD } else { TEXT_MUTED }
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            txt(format!("{} — {}", pack.name, pack.description), 13.0, TEXT_MUTED),
        ]
        .spacing(6);

        let hint = if swap_on {
            "Type below: Bindr turns your keystrokes into this script with no OS keyboard install."
        } else {
            "Turn Language Swap on (toggle above or its hotkey), then type below to try it."
        };
        let typing = column![
            txt("LIVE TYPING TEST", 11.0, LAVENDER).font(SEMIBOLD),
            text_input("Start typing to test the language swap…", &self.typing_test)
                .on_input(Message::TypingTestChanged)
                .size(18.0)
                .padding([10, 12]),
            txt(hint, 12.0, TEXT_MUTED),
        ]
        .spacing(6);

        let overrides = self.config.custom_language_overrides.get(&pack.id);
        let mut list = Column::new().spacing(6);
        for (vk, default_out) in &pack.unshifted {
            let vk = *vk;
            let value = overrides
                .and_then(|map| map.get(&vk))
                .map(String::as_str)
                .unwrap_or("");
            list = list.push(
                row![
                    txt(self.key_name(vk), 13.0, TEXT_BODY)
                        .font(SEMIBOLD)
                        .width(110.0),
                    txt(default_out, 15.0, LILAC).width(60.0),
                    txt("→", 13.0, TEXT_MUTED),
                    text_input(default_out, value)
                        .on_input(move |s| Message::LanguageOverrideChanged(vk, s))
                        .padding([5, 8])
                        .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        let custom = column![
            row![
                txt("CUSTOM KEY OVERRIDES", 11.0, LAVENDER).font(SEMIBOLD),
                horizontal_space(),
                txt("Leave a field empty to keep the default", 11.5, TEXT_MUTED),
            ],
            scrollable(container(list).padding(iced::Padding {
                right: 12.0,
                ..iced::Padding::ZERO
            }))
            .height(260.0),
        ]
        .spacing(8);

        card(column![details, typing, custom].spacing(16))
    }

    // ---------------- Safety & Settings tab ----------------

    fn view_safety_tab(&self) -> El<'_> {
        let mut modes = Column::new().spacing(8);
        for mode in GameModeBehavior::ALL {
            let active = self.config.game_mode == mode;
            let accent = match mode {
                GameModeBehavior::Normal => EMERALD,
                GameModeBehavior::GamingSafe => AMBER,
                GameModeBehavior::FullPause => CORAL,
            };
            modes = modes.push(
                button(
                    column![
                        row![
                            txt(mode.label(), 14.5, if active { CREAM } else { TEXT_BODY })
                                .font(BOLD),
                            horizontal_space(),
                        ]
                        .push_maybe(active.then(|| badge("Selected", accent))),
                        txt(game_mode_description(mode), 12.5, TEXT_MUTED),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .padding([10, 14])
                .style(tile_button(active, accent))
                .on_press(Message::SetGameMode(mode)),
            );
        }

        let foreground = self
            .runtime
            .foreground_exe
            .read()
            .map(|exe| exe.clone())
            .unwrap_or_default();
        let game_detected = self.runtime.auto_game_detected.load(Ordering::Relaxed);
        let fg_row = row![
            txt("Foreground Process:", 13.0, TEXT_MUTED),
            txt(
                if foreground.is_empty() {
                    "(unknown)".to_string()
                } else {
                    foreground
                },
                13.0,
                CREAM
            )
            .font(SEMIBOLD),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .push_maybe(game_detected.then(|| badge("Game Detected", CORAL)));

        let mut watched = Column::new().spacing(6);
        for exe in &self.config.watched_game_exes {
            watched = watched.push(
                container(
                    row![
                        txt(exe, 13.0, TEXT_BODY).width(Length::Fill),
                        button(txt("Remove", 12.0, CORAL))
                            .padding([4, 10])
                            .style(danger_button)
                            .on_press(Message::RemoveGameExe(exe.clone())),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(|_| surface(CARD_ELEVATED, SUBTLE_LINE, 8.0)),
            );
        }

        let left = card(
            column![
                section_heading(
                    "Gaming & Anti-Cheat Protection",
                    "Choose how Bindr behaves while you play."
                ),
                modes,
                styled_toggler(
                    self.config.auto_detect_games,
                    "Auto-switch to Gaming Safe when a watched game is focused",
                    Message::AutoDetectGamesToggled
                ),
                fg_row,
                txt("WATCHED GAMES", 11.0, LAVENDER).font(SEMIBOLD),
                row![
                    text_input("game.exe", &self.new_game_exe)
                        .on_input(Message::NewGameExeChanged)
                        .on_submit(Message::AddGameExe)
                        .padding([7, 10])
                        .width(Length::Fill),
                    button(txt("Add Game .exe", 13.0, CREAM).font(SEMIBOLD))
                        .padding([8, 14])
                        .style(primary_button)
                        .on_press(Message::AddGameExe),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                scrollable(container(watched).padding(iced::Padding {
                    right: 12.0,
                    ..iced::Padding::ZERO
                }))
                .height(190.0),
            ]
            .spacing(12),
        );

        let panic_active = self.runtime.panic_triggered.load(Ordering::Relaxed);
        let panic_card = container(
            column![
                txt("EMERGENCY PANIC KILL-SWITCH", 11.0, CORAL).font(SEMIBOLD),
                row![
                    txt("Press", 13.5, TEXT_BODY),
                    badge("Left Ctrl + Left Alt + Backspace", CORAL),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                txt(
                    "Instantly pauses every remap and releases held keys, from any app, even if the window is hidden.",
                    12.5,
                    TEXT_MUTED
                ),
            ]
            .spacing(8)
            .push_maybe(panic_active.then(|| {
                button(txt("Clear Panic & Resume", 13.5, CREAM).font(SEMIBOLD))
                    .padding([8, 14])
                    .style(danger_solid_button)
                    .on_press(Message::ClearPanic)
            })),
        )
        .padding(14)
        .width(Length::Fill)
        .style(|_| surface(mix_color(CARD_BG, CORAL, 0.06), with_alpha(CORAL, 0.45), 12.0));

        let privileges = card(
            column![
                row![
                    txt("WINDOWS PRIVILEGES", 11.0, LAVENDER).font(SEMIBOLD),
                    horizontal_space(),
                    if self.is_admin {
                        badge("Administrator", GOLD)
                    } else {
                        badge("Standard User", EMERALD)
                    },
                ]
                .align_y(Alignment::Center),
                txt(
                    if self.is_admin {
                        "Running elevated: remaps also reach apps that run as Administrator (Task Manager, some games and launchers)."
                    } else {
                        "Windows blocks remaps inside apps running as Administrator unless Bindr is elevated too."
                    },
                    12.5,
                    TEXT_MUTED
                ),
            ]
            .spacing(8)
            .push_maybe((!self.is_admin).then(|| {
                button(txt("Restart Bindr as Administrator", 13.5, CREAM).font(SEMIBOLD))
                    .padding([8, 14])
                    .style(primary_button)
                    .on_press(Message::RelaunchAsAdmin)
            })),
        );

        let tray_card = card(
            column![
                txt("SYSTEM TRAY", 11.0, LAVENDER).font(SEMIBOLD),
                styled_toggler(
                    self.config.minimize_to_tray,
                    "Minimize to System Tray",
                    Message::MinimizeToTrayToggled
                ),
                txt(
                    "Minimizing hides Bindr to the notification area; the engine keeps running.",
                    12.5,
                    TEXT_MUTED
                ),
                button(txt("Minimize to Tray Now", 13.5, TEXT_BODY))
                    .padding([8, 14])
                    .style(secondary_button)
                    .on_press(Message::MinimizeToTray),
            ]
            .spacing(8),
        );

        let storage = card(
            column![
                txt("PERSISTENT SETTINGS STORAGE", 11.0, LAVENDER).font(SEMIBOLD),
                path_row("Options", "%APPDATA%\\Bindr\\options.txt"),
                path_row("Full config", "%APPDATA%\\Bindr\\bindr_config.json"),
                txt(
                    "Every change saves instantly to both files.",
                    12.0,
                    TEXT_MUTED
                ),
            ]
            .spacing(8),
        );

        row![
            container(left).width(Length::FillPortion(1)),
            column![panic_card, privileges, tray_card, storage]
                .spacing(14)
                .width(Length::FillPortion(1)),
        ]
        .spacing(14)
        .into()
    }
}

// ---------------------------------------------------------------------------
// Small widget helpers
// ---------------------------------------------------------------------------

/// Text with complex-script shaping, so Bengali, Arabic, Devanagari and kana render correctly.
fn txt<'a>(content: impl text::IntoFragment<'a>, size: f32, color: Color) -> Text<'a> {
    text(content)
        .size(size)
        .color(color)
        .shaping(Shaping::Advanced)
}

fn section_label<'a>(label: &'a str) -> Text<'a> {
    txt(label, 11.0, with_alpha(TEXT_MUTED, 0.8)).font(SEMIBOLD)
}

fn section_heading<'a>(title: &'a str, subtitle: &'a str) -> El<'a> {
    column![
        txt(title, 16.0, CREAM).font(BOLD),
        txt(subtitle, 12.5, TEXT_MUTED)
    ]
    .spacing(3)
    .into()
}

fn step_header<'a>(step: &'a str, title: &'a str, subtitle: &'a str) -> El<'a> {
    column![
        txt(step, 12.0, LAVENDER).font(SEMIBOLD),
        txt(title, 30.0, CREAM).font(BOLD),
        txt(subtitle, 14.0, TEXT_MUTED),
    ]
    .spacing(6)
    .into()
}

fn labeled<'a>(label: &'a str, control: El<'a>) -> El<'a> {
    row![txt(label, 12.5, TEXT_MUTED).font(SEMIBOLD), control]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn path_row<'a>(label: &'a str, path: &'a str) -> El<'a> {
    row![
        txt(label, 12.5, TEXT_MUTED).width(90.0),
        container(txt(path, 12.5, LILAC).font(Font::MONOSPACE))
            .padding([5, 10])
            .width(Length::Fill)
            .style(|_| surface(INPUT_BG, SUBTLE_LINE, 6.0)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn badge<'a>(label: impl text::IntoFragment<'a>, accent: Color) -> El<'a> {
    container(txt(label, 11.5, accent).font(SEMIBOLD))
        .padding([3, 9])
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(accent, 0.14))),
            border: Border {
                color: with_alpha(accent, 0.55),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn pill<'a>(
    label: impl text::IntoFragment<'a>,
    active: bool,
    accent: Color,
    message: Message,
) -> El<'a> {
    button(txt(label, 12.5, if active { CREAM } else { TEXT_BODY }).font(SEMIBOLD))
        .padding([6, 12])
        .style(pill_button(active, accent))
        .on_press(message)
        .into()
}

fn record_button<'a>(label: String, recording: bool, target: HotkeyTarget) -> El<'a> {
    let style: ButtonStyle = if recording {
        gold_button
    } else {
        secondary_button
    };
    button(
        txt(label, 13.0, if recording { PANEL_BG } else { TEXT_BODY }).font(SEMIBOLD),
    )
    .padding([8, 14])
    .style(style)
    .on_press(Message::RecordHotkey(target))
    .into()
}

fn styled_toggler<'a>(
    is_on: bool,
    label: impl text::IntoFragment<'a>,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> El<'a> {
    toggler(is_on)
        .label(label)
        .on_toggle(on_toggle)
        .size(20.0)
        .spacing(10)
        .text_size(13.5)
        .text_shaping(Shaping::Advanced)
        .style(toggler_style)
        .into()
}

fn card<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(card_style)
        .into()
}

fn sub_panel(content: El<'_>) -> El<'_> {
    container(content)
        .padding([10, 12])
        .width(Length::Fill)
        .style(|_| surface(SECTION_BG, SUBTLE_LINE, 10.0))
        .into()
}

fn banner<'a>(content: impl Into<El<'a>>, accent: Color) -> El<'a> {
    container(content)
        .padding(14)
        .width(Length::Fill)
        .style(move |_| surface(mix_color(CARD_BG, accent, 0.10), with_alpha(accent, 0.55), 12.0))
        .into()
}

fn hero_card<'a>(content: impl Into<El<'a>>, width: f32) -> Container<'a, Message> {
    container(content)
        .padding([32, 40])
        .width(width)
        .style(|_| container::Style {
            shadow: Shadow {
                color: with_alpha(ROYAL, 0.35),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 40.0,
            },
            ..surface(CARD_BG, with_alpha(AMETHYST, 0.45), 20.0)
        })
}

/// Centers an onboarding card over the deep obsidian-violet backdrop.
fn backdrop<'a>(card: Container<'a, Message>) -> El<'a> {
    center(card)
        .padding(20)
        .style(|_| surface(PANEL_BG, PANEL_BG, 0.0))
        .into()
}

// ---------------------------------------------------------------------------
// Styles
// ---------------------------------------------------------------------------

type ButtonStyle = fn(&Theme, button::Status) -> button::Style;

fn surface(background: Color, border: Color, radius: f32) -> container::Style {
    container::Style {
        text_color: Some(TEXT_BODY),
        background: Some(Background::Color(background)),
        border: Border {
            color: border,
            width: if radius > 0.0 { 1.0 } else { 0.0 },
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

fn card_style(_: &Theme) -> container::Style {
    surface(CARD_BG, SUBTLE_LINE, 12.0)
}

fn button_look(
    status: button::Status,
    base: Color,
    hover: Color,
    text_color: Color,
    border: Color,
    radius: f32,
) -> button::Style {
    let background = match status {
        button::Status::Active => base,
        button::Status::Hovered => hover,
        button::Status::Pressed => mix_color(hover, Color::BLACK, 0.18),
        button::Status::Disabled => with_alpha(base, base.a * 0.4),
    };
    let disabled = status == button::Status::Disabled;
    button::Style {
        background: Some(Background::Color(background)),
        text_color: if disabled {
            with_alpha(text_color, 0.45)
        } else {
            text_color
        },
        border: Border {
            color: if disabled {
                with_alpha(border, 0.3)
            } else {
                border
            },
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

fn primary_button(_: &Theme, status: button::Status) -> button::Style {
    let mut style = button_look(
        status,
        ROYAL,
        AMETHYST,
        CREAM,
        with_alpha(LAVENDER, 0.6),
        10.0,
    );
    if matches!(status, button::Status::Active | button::Status::Hovered) {
        style.shadow = Shadow {
            color: with_alpha(ROYAL, 0.35),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 12.0,
        };
    }
    style
}

fn secondary_button(_: &Theme, status: button::Status) -> button::Style {
    button_look(
        status,
        MOD_FILL,
        CARD_ELEVATED,
        TEXT_BODY,
        if status == button::Status::Hovered {
            with_alpha(LAVENDER, 0.6)
        } else {
            SUBTLE_LINE
        },
        10.0,
    )
}

fn danger_button(_: &Theme, status: button::Status) -> button::Style {
    button_look(
        status,
        with_alpha(CORAL, 0.12),
        with_alpha(CORAL, 0.26),
        CORAL,
        with_alpha(CORAL, 0.6),
        10.0,
    )
}

fn danger_solid_button(_: &Theme, status: button::Status) -> button::Style {
    button_look(
        status,
        mix_color(CORAL, Color::BLACK, 0.15),
        CORAL,
        CREAM,
        CORAL,
        10.0,
    )
}

fn gold_button(_: &Theme, status: button::Status) -> button::Style {
    button_look(status, GOLD, AMBER, PANEL_BG, AMBER, 10.0)
}

fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (base, border) = if active {
            (with_alpha(AMETHYST, 0.22), with_alpha(AMETHYST, 0.65))
        } else {
            (Color::TRANSPARENT, Color::TRANSPARENT)
        };
        let hover = if active {
            with_alpha(AMETHYST, 0.3)
        } else {
            with_alpha(AMETHYST, 0.10)
        };
        button_look(status, base, hover, TEXT_BODY, border, 10.0)
    }
}

fn segment_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if active {
            button_look(status, ROYAL, AMETHYST, CREAM, with_alpha(LAVENDER, 0.5), 8.0)
        } else {
            button_look(
                status,
                Color::TRANSPARENT,
                with_alpha(AMETHYST, 0.14),
                TEXT_MUTED,
                Color::TRANSPARENT,
                8.0,
            )
        }
    }
}

fn pill_button(active: bool, accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if active {
            button_look(
                status,
                with_alpha(accent, 0.28),
                with_alpha(accent, 0.38),
                CREAM,
                accent,
                999.0,
            )
        } else {
            button_look(
                status,
                MOD_FILL,
                mix_color(MOD_FILL, accent, 0.18),
                TEXT_BODY,
                SUBTLE_LINE,
                999.0,
            )
        }
    }
}

fn tile_button(selected: bool, accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut style = if selected {
            button_look(
                status,
                mix_color(CARD_ELEVATED, accent, 0.30),
                mix_color(CARD_ELEVATED, accent, 0.40),
                CREAM,
                accent,
                10.0,
            )
        } else {
            button_look(
                status,
                MOD_FILL,
                mix_color(MOD_FILL, accent, 0.14),
                TEXT_BODY,
                if status == button::Status::Hovered {
                    with_alpha(accent, 0.7)
                } else {
                    SUBTLE_LINE
                },
                10.0,
            )
        };
        if selected {
            style.border.width = 1.5;
            style.shadow = Shadow {
                color: with_alpha(accent, 0.3),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            };
        }
        style
    }
}

fn toggler_style(_: &Theme, status: toggler::Status) -> toggler::Style {
    let (on, hovered, disabled) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
        toggler::Status::Disabled => (false, false, true),
    };
    let background = match (on, hovered) {
        (true, false) => ROYAL,
        (true, true) => AMETHYST,
        (false, false) => MOD_FILL,
        (false, true) => mix_color(MOD_FILL, AMETHYST, 0.25),
    };
    toggler::Style {
        background: if disabled {
            with_alpha(MOD_FILL, 0.5)
        } else {
            background
        },
        background_border_width: 1.0,
        background_border_color: if on { LAVENDER } else { SUBTLE_LINE },
        foreground: if on { CREAM } else { TEXT_MUTED },
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fn_check_rejects_regular_typing_keys() {
        for vk in [
            VK_A, VK_Z, VK_1, VK_0, VK_SPACE, VK_CAPITAL, VK_RETURN, VK_TAB, VK_BACK, VK_ESCAPE,
            VK_LSHIFT, VK_RMENU, VK_OEM_1, VK_OEM_7, VK_OEM_102, VK_LEFT, VK_NUMPAD5,
        ] {
            assert!(is_regular_typing_key(vk), "0x{vk:02X} should be rejected");
        }
        for vk in [VK_HARDWARE_FN, 0x87 /* F24 */, 0xAD /* mute */, 0xE8] {
            assert!(!is_regular_typing_key(vk), "0x{vk:02X} should be accepted");
        }
    }

    #[test]
    fn palette_tiles_cover_every_category() {
        let app = BindrApp::new(
            BindrConfig::default(),
            HookRuntimeState::new(BindrConfig::default()),
        );
        let count = |category| app.palette_tiles(category).len();
        assert_eq!(count(PaletteCategory::Media), 9);
        assert_eq!(count(PaletteCategory::Navigation), 13);
        assert_eq!(count(PaletteCategory::FunctionKeys), 13);
        assert_eq!(count(PaletteCategory::Modifiers), 15);
        assert_eq!(count(PaletteCategory::Alphas), 26 + 10 + 12);
        assert_eq!(count(PaletteCategory::Chords), 9);
    }

    #[test]
    fn trigger_names_are_friendly() {
        assert_eq!(trigger_name(VK_CAPITAL), "CapsLock");
        assert_eq!(trigger_name(VK_RMENU), "Right Alt");
        assert_eq!(trigger_name(VK_HARDWARE_FN), "Fn");
    }
}
