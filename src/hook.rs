use crate::languages::{find_language_pack, lookup_language_output_guarded, LanguageGuardModifiers};
use crate::layout::*;
use crate::models::{
    BindrConfig, GameModeBehavior, HotkeyChord, MediaAction, RemapAction, UiMode,
};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC,
};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK,
    KBDLLHOOKSTRUCT, MSG, SW_SHOWNORMAL, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

/// Magic value stamped into `KEYBDINPUT::dwExtraInfo` so Bindr ignores its own synthetic keys.
pub const BINDR_MAGIC_EXTRA: usize = 0xB14D_E201;

#[derive(Debug, Clone)]
enum ActiveDownKind {
    SingleVk(u16),
    SwallowOnly,
}

#[derive(Default)]
struct HookInternalState {
    lctrl: bool,
    rctrl: bool,
    lalt: bool,
    ralt: bool,
    lshift: bool,
    rshift: bool,
    lwin: bool,
    rwin: bool,
    capslock_down_at: Option<Instant>,
    capslock_used_as_fn: bool,
    active_remapped_downs: HashMap<u16, ActiveDownKind>,
}

impl HookInternalState {
    fn ctrl(&self) -> bool {
        self.lctrl || self.rctrl
    }

    fn alt(&self) -> bool {
        self.lalt || self.ralt
    }

    fn shift(&self) -> bool {
        self.lshift || self.rshift
    }

    fn win(&self) -> bool {
        self.lwin || self.rwin
    }

    fn update_modifier(&mut self, vk: u16, is_down: bool) -> bool {
        match vk {
            VK_LCONTROL => {
                self.lctrl = is_down;
                true
            }
            VK_RCONTROL => {
                self.rctrl = is_down;
                true
            }
            VK_LMENU => {
                self.lalt = is_down;
                true
            }
            VK_RMENU => {
                self.ralt = is_down;
                true
            }
            VK_LSHIFT => {
                self.lshift = is_down;
                true
            }
            VK_RSHIFT => {
                self.rshift = is_down;
                true
            }
            VK_LWIN => {
                self.lwin = is_down;
                true
            }
            VK_RWIN => {
                self.rwin = is_down;
                true
            }
            0x10..=0x12 => true, // Generic Shift/Ctrl/Alt
            _ => false,
        }
    }
}

/// Thread-safe shared state between the Win32 low-level keyboard hook and the UI.
pub struct HookRuntimeState {
    pub active_config: RwLock<BindrConfig>,
    pub paused_by_user: AtomicBool,
    pub panic_triggered: AtomicBool,
    pub language_swap_active: AtomicBool,
    pub active_language_index: AtomicUsize,
    pub capslock_fn_held: AtomicBool,
    pub detect_next_key_mode: AtomicBool,
    pub detected_vk: AtomicU16,
    pub record_hotkey_mode: AtomicBool,
    pub recorded_hotkey: Mutex<Option<HotkeyChord>>,
    pub last_pressed_vk: AtomicU16,
    pub total_remaps_fired: AtomicU64,
    pub held_physical_keys: Mutex<HashSet<u16>>,
    pub foreground_exe: RwLock<String>,
    pub auto_game_detected: AtomicBool,
    pub fn_test_mode: AtomicBool,
    pub detected_fn_vk: AtomicU16,
    /// Bumped whenever the UI has something new to draw.
    pub ui_revision: AtomicU64,
    pub window_hidden_to_tray: AtomicBool,
    pub tray_restore_requested: AtomicBool,
    internal: Mutex<HookInternalState>,
}

impl HookRuntimeState {
    pub fn new(config: BindrConfig) -> Arc<Self> {
        let lang_idx = config
            .enabled_languages
            .iter()
            .position(|id| id == &config.active_language_id)
            .unwrap_or(0);

        Arc::new(Self {
            active_config: RwLock::new(config),
            paused_by_user: AtomicBool::new(false),
            panic_triggered: AtomicBool::new(false),
            language_swap_active: AtomicBool::new(false),
            active_language_index: AtomicUsize::new(lang_idx),
            capslock_fn_held: AtomicBool::new(false),
            detect_next_key_mode: AtomicBool::new(false),
            detected_vk: AtomicU16::new(0),
            record_hotkey_mode: AtomicBool::new(false),
            recorded_hotkey: Mutex::new(None),
            last_pressed_vk: AtomicU16::new(0),
            total_remaps_fired: AtomicU64::new(0),
            held_physical_keys: Mutex::new(HashSet::new()),
            foreground_exe: RwLock::new(String::new()),
            auto_game_detected: AtomicBool::new(false),
            fn_test_mode: AtomicBool::new(false),
            detected_fn_vk: AtomicU16::new(0),
            ui_revision: AtomicU64::new(1),
            window_hidden_to_tray: AtomicBool::new(false),
            tray_restore_requested: AtomicBool::new(false),
            internal: Mutex::new(HookInternalState::default()),
        })
    }

    pub fn request_ui_repaint(&self) {
        self.ui_revision.fetch_add(1, Ordering::Relaxed);
    }

    pub fn ui_revision(&self) -> u64 {
        self.ui_revision.load(Ordering::Relaxed)
    }

    pub fn sync_config(&self, config: BindrConfig) {
        let idx = config
            .enabled_languages
            .iter()
            .position(|id| id == &config.active_language_id)
            .unwrap_or(0);
        self.active_language_index.store(idx, Ordering::Relaxed);
        if let Ok(mut guard) = self.active_config.write() {
            *guard = config;
        }
    }

    pub fn current_active_language_id(&self) -> String {
        if let Ok(cfg) = self.active_config.read() {
            if cfg.enabled_languages.is_empty() {
                return cfg.active_language_id.clone();
            }
            let idx = self.active_language_index.load(Ordering::Relaxed) % cfg.enabled_languages.len();
            return cfg.enabled_languages[idx].clone();
        }
        "bn".to_string()
    }

    pub fn cycle_language(&self) -> Option<String> {
        let new_id = {
            let mut cfg = self.active_config.write().ok()?;
            if cfg.enabled_languages.is_empty() {
                return None;
            }
            let next = (self.active_language_index.load(Ordering::Relaxed) + 1)
                % cfg.enabled_languages.len();
            self.active_language_index.store(next, Ordering::Relaxed);
            let id = cfg.enabled_languages[next].clone();
            cfg.active_language_id = id.clone();
            let _ = cfg.save();
            id
        };
        self.request_ui_repaint();
        Some(new_id)
    }

    pub fn effective_game_mode(&self) -> GameModeBehavior {
        let manual = self
            .active_config
            .read()
            .map(|c| c.game_mode)
            .unwrap_or(GameModeBehavior::Normal);
        if manual != GameModeBehavior::Normal {
            return manual;
        }
        if self.auto_game_detected.load(Ordering::Relaxed) {
            GameModeBehavior::GamingSafe
        } else {
            GameModeBehavior::Normal
        }
    }

    pub fn release_active_remaps(&self) {
        if let Ok(mut internal) = self.internal.lock() {
            let keys: Vec<(u16, ActiveDownKind)> = internal.active_remapped_downs.drain().collect();
            for (_, kind) in keys {
                if let ActiveDownKind::SingleVk(out_vk) = kind {
                    unsafe { send_vk(out_vk, false) };
                }
            }
            internal.capslock_down_at = None;
            internal.capslock_used_as_fn = false;
        }
        self.capslock_fn_held.store(false, Ordering::Relaxed);
    }

    pub fn clear_panic(&self) {
        self.panic_triggered.store(false, Ordering::Relaxed);
        self.paused_by_user.store(false, Ordering::Relaxed);
        self.request_ui_repaint();
    }
}

static GLOBAL_RUNTIME: OnceLock<Arc<HookRuntimeState>> = OnceLock::new();

/// Starts the Win32 `WH_KEYBOARD_LL` hook thread and foreground game detector thread.
pub fn start_hook_engine(state: Arc<HookRuntimeState>) {
    let _ = GLOBAL_RUNTIME.set(Arc::clone(&state));

    // Low-level keyboard hook thread (must run its own GetMessage loop)
    thread::Builder::new()
        .name("bindr-keyboard-hook".to_string())
        .spawn(|| unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let hook: HHOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod, 0);
            if hook.is_null() {
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            UnhookWindowsHookEx(hook);
        })
        .ok();

    // Foreground window monitor for auto game detection
    thread::Builder::new()
        .name("bindr-game-monitor".to_string())
        .spawn(move || loop {
            thread::sleep(Duration::from_millis(750));
            let exe_name = unsafe { get_foreground_process_exe() }.unwrap_or_default();
            let prev_exe = state
                .foreground_exe
                .read()
                .map(|s| s.clone())
                .unwrap_or_default();
            if exe_name != prev_exe {
                if let Ok(mut guard) = state.foreground_exe.write() {
                    *guard = exe_name.clone();
                }
                let matched = if let Ok(cfg) = state.active_config.read() {
                    cfg.auto_detect_games
                        && !exe_name.is_empty()
                        && cfg.watched_game_exes.contains(&exe_name)
                } else {
                    false
                };
                let prev_auto = state.auto_game_detected.swap(matched, Ordering::Relaxed);
                if prev_auto != matched {
                    if matched {
                        state.language_swap_active.store(false, Ordering::Relaxed);
                        state.release_active_remaps();
                    }
                    state.request_ui_repaint();
                }
            }
        })
        .ok();
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code < 0 {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    let Some(state) = GLOBAL_RUNTIME.get() else {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    };

    let kb = &*(l_param as *const KBDLLHOOKSTRUCT);
    if kb.dwExtraInfo == BINDR_MAGIC_EXTRA {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    let wp = w_param as u32;
    let is_down = wp == WM_KEYDOWN || wp == WM_SYSKEYDOWN;
    let is_up = wp == WM_KEYUP || wp == WM_SYSKEYUP;
    if !is_down && !is_up {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    let vk = kb.vkCode as u16;

    // Update held keys tracking for UI feedback
    if let Ok(mut held) = state.held_physical_keys.lock() {
        if is_down {
            held.insert(vk);
        } else {
            held.remove(&vk);
        }
    }
    if is_down {
        state.last_pressed_vk.store(vk, Ordering::Relaxed);
    }

    let (ui_mode, cfg) = {
        let guard = match state.active_config.read() {
            Ok(g) => g,
            Err(_) => return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param),
        };
        (guard.ui_mode, guard.clone())
    };

    // Only repaint UI per keystroke in Rich Native mode (Minimalistic mode stays ultra-lightweight).
    if ui_mode == UiMode::RichNative {
        state.request_ui_repaint();
    }

    let (ctrl, alt, ralt, shift, win, lctrl, lalt, is_modifier) = {
        let mut internal = match state.internal.lock() {
            Ok(g) => g,
            Err(_) => return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param),
        };
        let is_mod = internal.update_modifier(vk, is_down);
        (
            internal.ctrl(),
            internal.alt(),
            internal.ralt,
            internal.shift(),
            internal.win(),
            internal.lctrl,
            internal.lalt,
            is_mod,
        )
    };

    // 1. Hardcoded Panic Chord: Left Ctrl + Left Alt + Backspace
    if is_down && lctrl && lalt && vk == VK_BACK {
        state.panic_triggered.store(true, Ordering::Relaxed);
        state.paused_by_user.store(true, Ordering::Relaxed);
        state.language_swap_active.store(false, Ordering::Relaxed);
        state.release_active_remaps();
        state.request_ui_repaint();
        return 1;
    }

    // 1b. Physical Fn Key Compatibility Test mode
    if is_down && state.fn_test_mode.load(Ordering::Relaxed) {
        state.detected_fn_vk.store(vk, Ordering::Relaxed);
        state.fn_test_mode.store(false, Ordering::Relaxed);
        state.request_ui_repaint();
        return 1;
    }

    // 2. Physical Key Detect mode (for visual keyboard key selection)
    if is_down && state.detect_next_key_mode.load(Ordering::Relaxed) {
        state.detected_vk.store(vk, Ordering::Relaxed);
        state.detect_next_key_mode.store(false, Ordering::Relaxed);
        state.request_ui_repaint();
        return 1;
    }

    // 3. Hotkey Chord Recording mode (ignore bare modifier press until non-modifier key)
    if is_down && state.record_hotkey_mode.load(Ordering::Relaxed) && !is_modifier {
        if let Ok(mut rec) = state.recorded_hotkey.lock() {
            *rec = Some(HotkeyChord::new(ctrl, alt, shift, win, vk));
        }
        state.record_hotkey_mode.store(false, Ordering::Relaxed);
        state.request_ui_repaint();
        return 1;
    }

    let effective_game = state.effective_game_mode();
    if state.paused_by_user.load(Ordering::Relaxed) || effective_game == GameModeBehavior::FullPause {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    // 4. Language Swap Hotkeys (Toggle ON/OFF and Cycle Language)
    if is_down && !is_modifier {
        if cfg.language_toggle_hotkey.matches(ctrl, alt, shift, win, vk) {
            let prev = state.language_swap_active.load(Ordering::Relaxed);
            state.language_swap_active.store(!prev, Ordering::Relaxed);
            state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
            state.request_ui_repaint();
            return 1;
        }
        if cfg.language_cycle_hotkey.matches(ctrl, alt, shift, win, vk) {
            state.cycle_language();
            state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
            return 1;
        }
    }

    // 5. Global Shortcuts (Spotify / System Media & Custom Chords)
    if is_down && !is_modifier {
        for binding in &cfg.shortcuts {
            if binding.enabled && binding.trigger.matches(ctrl, alt, shift, win, vk) {
                execute_action_tap(&binding.action, (ctrl, alt, shift, win));
                state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
                return 1;
            }
        }
    }

    // 6. 60% CapsLock Virtual Fn Layer (Tap-Hold) on the configured trigger key
    let fn_trigger_vk = if cfg.capslock_fn.trigger_vk != 0 {
        cfg.capslock_fn.trigger_vk
    } else {
        VK_CAPITAL
    };
    if cfg.capslock_fn.enabled {
        if vk == fn_trigger_vk {
            if is_down {
                if let Ok(mut internal) = state.internal.lock() {
                    if internal.capslock_down_at.is_none() {
                        internal.capslock_down_at = Some(Instant::now());
                        internal.capslock_used_as_fn = false;
                    }
                }
                // Key auto-repeat lands here too, so only signal the actual transition.
                if !state.capslock_fn_held.swap(true, Ordering::Relaxed) {
                    state.request_ui_repaint();
                }
                return 1;
            } else if is_up {
                let should_tap = if let Ok(mut internal) = state.internal.lock() {
                    let down_at = internal.capslock_down_at.take();
                    let used = internal.capslock_used_as_fn;
                    internal.capslock_used_as_fn = false;
                    !used
                        && down_at
                            .map(|t| t.elapsed() < Duration::from_millis(400))
                            .unwrap_or(false)
                } else {
                    false
                };
                if state.capslock_fn_held.swap(false, Ordering::Relaxed) {
                    state.request_ui_repaint();
                }
                if should_tap {
                    execute_action_tap(&cfg.capslock_fn.tap_action, (false, false, false, false));
                    state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
                }
                return 1;
            }
        }

        // Handle key presses while CapsLock Fn is held, or releasing keys started in Fn layer
        if is_up {
            if let Ok(mut internal) = state.internal.lock() {
                if let Some(active) = internal.active_remapped_downs.remove(&vk) {
                    if let ActiveDownKind::SingleVk(out_vk) = active {
                        send_vk(out_vk, false);
                    }
                    return 1;
                }
            }
        }

        if is_down && state.capslock_fn_held.load(Ordering::Relaxed) {
            if let Some(action) = cfg.capslock_fn.layer_binds.get(&vk) {
                if let Ok(mut internal) = state.internal.lock() {
                    internal.capslock_used_as_fn = true;
                }
                handle_remapped_key_down(state, vk, action, (ctrl, alt, shift, win));
                state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
                return 1;
            }
        }
    } else if is_up {
        // Still cleanly release any active remaps even if CapsLock Fn was toggled off mid-hold
        if let Ok(mut internal) = state.internal.lock() {
            if let Some(active) = internal.active_remapped_downs.remove(&vk) {
                if let ActiveDownKind::SingleVk(out_vk) = active {
                    send_vk(out_vk, false);
                }
                return 1;
            }
        }
    }

    // If Gaming Safe mode is active, bypass base single-key remaps and Language Swap
    if effective_game == GameModeBehavior::GamingSafe {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    // 7. Base Layer Single-Key Remaps
    if is_down {
        if let Some(action) = cfg.base_remaps.get(&vk) {
            handle_remapped_key_down(state, vk, action, (ctrl, alt, shift, win));
            state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
            return 1;
        }
    }

    // 8. Zero-Install Language Swap (Direct Unicode SendInput)
    if is_down && state.language_swap_active.load(Ordering::Relaxed) && !is_modifier {
        let lang_id = state.current_active_language_id();
        if let Some(pack) = find_language_pack(&lang_id) {
            let caps_on = (GetKeyState(VK_CAPITAL as i32) & 1) != 0;
            let effective_shift = shift ^ caps_on;
            let custom_overrides = cfg.custom_language_overrides.get(&lang_id);
            if let Some(unicode_str) = lookup_language_output_guarded(
                &pack,
                custom_overrides,
                vk,
                LanguageGuardModifiers {
                    shift: effective_shift,
                    ctrl,
                    alt,
                    ralt,
                    win,
                },
            ) {
                send_unicode_text(&unicode_str);
                state.total_remaps_fired.fetch_add(1, Ordering::Relaxed);
                return 1;
            }
        }
    }

    CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param)
}

fn handle_remapped_key_down(
    state: &HookRuntimeState,
    phys_vk: u16,
    action: &RemapAction,
    held_mods: (bool, bool, bool, bool),
) {
    match action {
        RemapAction::Key(out_vk) => {
            unsafe { send_vk(*out_vk, true) };
            if let Ok(mut internal) = state.internal.lock() {
                internal
                    .active_remapped_downs
                    .insert(phys_vk, ActiveDownKind::SingleVk(*out_vk));
            }
        }
        RemapAction::Media(m) => {
            unsafe { send_vk(m.vk_code(), true) };
            if let Ok(mut internal) = state.internal.lock() {
                internal
                    .active_remapped_downs
                    .insert(phys_vk, ActiveDownKind::SingleVk(m.vk_code()));
            }
        }
        RemapAction::Chord { .. } | RemapAction::Text(_) => {
            execute_action_tap(action, held_mods);
            if let Ok(mut internal) = state.internal.lock() {
                internal
                    .active_remapped_downs
                    .insert(phys_vk, ActiveDownKind::SwallowOnly);
            }
        }
        RemapAction::ToggleLanguageSwap => {
            let prev = state.language_swap_active.load(Ordering::Relaxed);
            state.language_swap_active.store(!prev, Ordering::Relaxed);
            state.request_ui_repaint();
            if let Ok(mut internal) = state.internal.lock() {
                internal
                    .active_remapped_downs
                    .insert(phys_vk, ActiveDownKind::SwallowOnly);
            }
        }
        RemapAction::CycleLanguage => {
            state.cycle_language();
            if let Ok(mut internal) = state.internal.lock() {
                internal
                    .active_remapped_downs
                    .insert(phys_vk, ActiveDownKind::SwallowOnly);
            }
        }
        RemapAction::Disabled => {
            if let Ok(mut internal) = state.internal.lock() {
                internal
                    .active_remapped_downs
                    .insert(phys_vk, ActiveDownKind::SwallowOnly);
            }
        }
    }
}

/// Immediately executes an action as a complete press+release tap (used for shortcuts, tap-hold, and UI test buttons).
pub fn execute_action_tap(action: &RemapAction, held_mods: (bool, bool, bool, bool)) {
    unsafe {
        match action {
            RemapAction::Key(vk) => {
                send_vk(*vk, true);
                send_vk(*vk, false);
            }
            RemapAction::Media(m) => {
                let media_vk = m.vk_code();
                send_vk(media_vk, true);
                send_vk(media_vk, false);
            }
            RemapAction::Chord {
                ctrl,
                alt,
                shift,
                win,
                key,
            } => {
                let (h_ctrl, h_alt, h_shift, h_win) = held_mods;
                // Temporarily release physically held modifiers that aren't in the target chord
                if h_ctrl && !*ctrl {
                    send_vk(VK_LCONTROL, false);
                    send_vk(VK_RCONTROL, false);
                }
                if h_alt && !*alt {
                    send_vk(VK_LMENU, false);
                    send_vk(VK_RMENU, false);
                }
                if h_shift && !*shift {
                    send_vk(VK_LSHIFT, false);
                    send_vk(VK_RSHIFT, false);
                }
                if h_win && !*win {
                    send_vk(VK_LWIN, false);
                }

                // Press missing target modifiers
                if *ctrl && !h_ctrl {
                    send_vk(VK_LCONTROL, true);
                }
                if *alt && !h_alt {
                    send_vk(VK_LMENU, true);
                }
                if *shift && !h_shift {
                    send_vk(VK_LSHIFT, true);
                }
                if *win && !h_win {
                    send_vk(VK_LWIN, true);
                }

                send_vk(*key, true);
                send_vk(*key, false);

                if *win && !h_win {
                    send_vk(VK_LWIN, false);
                }
                if *shift && !h_shift {
                    send_vk(VK_LSHIFT, false);
                }
                if *alt && !h_alt {
                    send_vk(VK_LMENU, false);
                }
                if *ctrl && !h_ctrl {
                    send_vk(VK_LCONTROL, false);
                }

                // Restore physically held modifiers
                if h_ctrl && !*ctrl {
                    send_vk(VK_LCONTROL, true);
                }
                if h_alt && !*alt {
                    send_vk(VK_LMENU, true);
                }
                if h_shift && !*shift {
                    send_vk(VK_LSHIFT, true);
                }
                if h_win && !*win {
                    send_vk(VK_LWIN, true);
                }
            }
            RemapAction::Text(text) => send_unicode_text(text),
            RemapAction::ToggleLanguageSwap => {
                if let Some(state) = GLOBAL_RUNTIME.get() {
                    let prev = state.language_swap_active.load(Ordering::Relaxed);
                    state.language_swap_active.store(!prev, Ordering::Relaxed);
                    state.request_ui_repaint();
                }
            }
            RemapAction::CycleLanguage => {
                if let Some(state) = GLOBAL_RUNTIME.get() {
                    state.cycle_language();
                }
            }
            RemapAction::Disabled => {}
        }
    }
}

pub fn trigger_media_action(action: MediaAction) {
    execute_action_tap(&RemapAction::Media(action), (false, false, false, false));
}

fn is_extended_vk(vk: u16) -> bool {
    matches!(
        vk,
        VK_PRIOR
            | VK_NEXT
            | VK_END
            | VK_HOME
            | VK_LEFT
            | VK_UP
            | VK_RIGHT
            | VK_DOWN
            | VK_INSERT
            | VK_DELETE
            | VK_LWIN
            | VK_RWIN
            | VK_APPS
            | VK_RCONTROL
            | VK_RMENU
            | VK_DIVIDE
            | VK_NUMLOCK
            | VK_SNAPSHOT
            | 0xAD..=0xB3 // Volume & Media keys
    )
}

unsafe fn send_vk(vk: u16, is_down: bool) {
    let mut flags = 0u32;
    if !is_down {
        flags |= KEYEVENTF_KEYUP;
    }
    if is_extended_vk(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16;
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: BINDR_MAGIC_EXTRA,
            },
        },
    };
    SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
}

unsafe fn send_unicode_text(text: &str) {
    let mut inputs: Vec<INPUT> = Vec::new();
    for code_unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: code_unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: BINDR_MAGIC_EXTRA,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: code_unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: BINDR_MAGIC_EXTRA,
                },
            },
        });
    }
    if !inputs.is_empty() {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

unsafe fn get_foreground_process_exe() -> Option<String> {
    let hwnd: HWND = GetForegroundWindow();
    if hwnd.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(handle);
    if ok == 0 || len == 0 {
        return None;
    }
    let path = OsString::from_wide(&buf[..len as usize]);
    let path_str = path.to_string_lossy();
    let file_name = path_str.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    Some(file_name)
}

/// Returns `true` if Bindr is currently running with Windows Administrator privileges.
pub fn is_running_as_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Relaunches Bindr with an Administrator UAC prompt (`runas`) and exits the standard instance if launched.
pub fn relaunch_as_admin() -> Result<(), String> {
    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_wide: Vec<u16> = exe_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let verb_wide: Vec<u16> = "runas\0".encode_utf16().collect();

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb_wide.as_ptr(),
            exe_wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res as isize) <= 32 {
        return Err(format!(
            "Elevation cancelled or failed (ShellExecuteW code {})",
            res as isize
        ));
    }
    Ok(())
}
