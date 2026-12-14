use crate::hook::{
    is_running_as_admin, relaunch_as_admin, trigger_media_action, HookRuntimeState,
};
use crate::languages::{builtin_language_packs, find_language_pack, lookup_language_output};
use crate::layout::{
    build_keyboard_layout, selectable_vks, vk_friendly_name, KeyCapDef, VK_CAPITAL, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
};
use crate::models::{
    default_fn_layer_binds, format_vk_short, BindrConfig, GameModeBehavior, HotkeyChord,
    KeyboardLayoutKind, KeyboardSize, LayerView, MediaAction, RemapAction, ShortcutBinding,
    UiMode,
};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceTab {
    KeyInspector,
    Shortcuts,
    Languages,
    Safety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionKindChoice {
    DefaultUnmapped,
    RemapKey,
    Media,
    Chord,
    UnicodeText,
    ToggleLanguageSwap,
    CycleLanguage,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeyCaptureTarget {
    None,
    LangToggle,
    LangCycle,
    NewShortcut,
}

struct ActionDraft {
    kind: ActionKindChoice,
    target_vk: u16,
    media: MediaAction,
    chord_ctrl: bool,
    chord_alt: bool,
    chord_shift: bool,
    chord_win: bool,
    chord_vk: u16,
    text: String,
}

impl ActionDraft {
    fn from_action(action: Option<&RemapAction>) -> Self {
        match action {
            None => Self {
                kind: ActionKindChoice::DefaultUnmapped,
                target_vk: 0x1B,
                media: MediaAction::PlayPause,
                chord_ctrl: true,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: b'C' as u16,
                text: String::new(),
            },
            Some(RemapAction::Key(vk)) => Self {
                kind: ActionKindChoice::RemapKey,
                target_vk: *vk,
                media: MediaAction::PlayPause,
                chord_ctrl: true,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: *vk,
                text: String::new(),
            },
            Some(RemapAction::Media(m)) => Self {
                kind: ActionKindChoice::Media,
                target_vk: m.vk_code(),
                media: *m,
                chord_ctrl: false,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: 0x1B,
                text: String::new(),
            },
            Some(RemapAction::Chord {
                ctrl,
                alt,
                shift,
                win,
                key,
            }) => Self {
                kind: ActionKindChoice::Chord,
                target_vk: *key,
                media: MediaAction::PlayPause,
                chord_ctrl: *ctrl,
                chord_alt: *alt,
                chord_shift: *shift,
                chord_win: *win,
                chord_vk: *key,
                text: String::new(),
            },
            Some(RemapAction::Text(s)) => Self {
                kind: ActionKindChoice::UnicodeText,
                target_vk: 0x1B,
                media: MediaAction::PlayPause,
                chord_ctrl: false,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: 0x1B,
                text: s.clone(),
            },
            Some(RemapAction::ToggleLanguageSwap) => Self {
                kind: ActionKindChoice::ToggleLanguageSwap,
                target_vk: 0x1B,
                media: MediaAction::PlayPause,
                chord_ctrl: false,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: 0x1B,
                text: String::new(),
            },
            Some(RemapAction::CycleLanguage) => Self {
                kind: ActionKindChoice::CycleLanguage,
                target_vk: 0x1B,
                media: MediaAction::PlayPause,
                chord_ctrl: false,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: 0x1B,
                text: String::new(),
            },
            Some(RemapAction::Disabled) => Self {
                kind: ActionKindChoice::Disabled,
                target_vk: 0x1B,
                media: MediaAction::PlayPause,
                chord_ctrl: false,
                chord_alt: false,
                chord_shift: false,
                chord_win: false,
                chord_vk: 0x1B,
                text: String::new(),
            },
        }
    }

    fn to_action(&self) -> Option<RemapAction> {
        match self.kind {
            ActionKindChoice::DefaultUnmapped => None,
            ActionKindChoice::RemapKey => Some(RemapAction::Key(self.target_vk)),
            ActionKindChoice::Media => Some(RemapAction::Media(self.media)),
            ActionKindChoice::Chord => Some(RemapAction::Chord {
                ctrl: self.chord_ctrl,
                alt: self.chord_alt,
                shift: self.chord_shift,
                win: self.chord_win,
                key: self.chord_vk,
            }),
            ActionKindChoice::UnicodeText => Some(RemapAction::Text(self.text.clone())),
            ActionKindChoice::ToggleLanguageSwap => Some(RemapAction::ToggleLanguageSwap),
            ActionKindChoice::CycleLanguage => Some(RemapAction::CycleLanguage),
            ActionKindChoice::Disabled => Some(RemapAction::Disabled),
        }
    }
}

pub struct BindrApp {
    config: BindrConfig,
    runtime: Arc<HookRuntimeState>,
    is_admin: bool,
    active_tab: WorkspaceTab,
    layer_view: LayerView,
    selected_vk: u16,
    draft: ActionDraft,
    capture_target: HotkeyCaptureTarget,
    new_shortcut_name: String,
    new_shortcut_trigger: HotkeyChord,
    new_shortcut_media: MediaAction,
    new_game_exe_input: String,
    lang_test_buffer: String,
    status_message: Option<String>,
}

impl BindrApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: BindrConfig,
        runtime: Arc<HookRuntimeState>,
    ) -> Self {
        runtime.set_ui_context(cc.egui_ctx.clone());
        apply_ui_visuals(&cc.egui_ctx, config.ui_mode);

        let selected_vk = VK_CAPITAL;
        let draft = ActionDraft::from_action(config.base_remaps.get(&selected_vk));

        Self {
            config,
            runtime,
            is_admin: is_running_as_admin(),
            active_tab: WorkspaceTab::KeyInspector,
            layer_view: LayerView::Base,
            selected_vk,
            draft,
            capture_target: HotkeyCaptureTarget::None,
            new_shortcut_name: "Media Quick Action".to_string(),
            new_shortcut_trigger: HotkeyChord::new(true, false, true, false, 0x26),
            new_shortcut_media: MediaAction::PlayPause,
            new_game_exe_input: String::new(),
            lang_test_buffer: String::from(
                "Type here! Press your Language Toggle hotkey (default Ctrl+Shift+L) to test Bangla (বাংলা) or other languages.",
            ),
            status_message: None,
        }
    }

    fn commit_config(&mut self, ctx: &egui::Context) {
        self.runtime.sync_config(self.config.clone());
        apply_ui_visuals(ctx, self.config.ui_mode);
        if let Err(err) = self.config.save() {
            self.status_message = Some(format!("Failed to save config: {err}"));
        }
    }

    fn select_key(&mut self, vk: u16) {
        self.selected_vk = vk;
        let existing = match self.layer_view {
            LayerView::FnCapsLock => self.config.capslock_fn.layer_binds.get(&vk),
            LayerView::Base | LayerView::LanguagePreview => self.config.base_remaps.get(&vk),
        };
        self.draft = ActionDraft::from_action(existing);
    }

    fn poll_hook_captures(&mut self, ctx: &egui::Context) {
        // Check if physical key detection completed
        let detected = self.runtime.detected_vk.swap(0, Ordering::Relaxed);
        if detected != 0 {
            self.select_key(detected);
            self.active_tab = WorkspaceTab::KeyInspector;
            self.status_message = Some(format!(
                "Selected physical key: {}",
                vk_friendly_name(detected, self.config.keyboard_layout)
            ));
        }

        // Check if hotkey recording completed
        if self.capture_target != HotkeyCaptureTarget::None
            && !self.runtime.record_hotkey_mode.load(Ordering::Relaxed)
        {
            let captured = self
                .runtime
                .recorded_hotkey
                .lock()
                .ok()
                .and_then(|mut guard| guard.take());
            if let Some(chord) = captured {
                match self.capture_target {
                    HotkeyCaptureTarget::LangToggle => {
                        self.config.language_toggle_hotkey = chord.clone();
                        self.status_message =
                            Some(format!("Language toggle hotkey set to {}", chord.display()));
                        self.commit_config(ctx);
                    }
                    HotkeyCaptureTarget::LangCycle => {
                        self.config.language_cycle_hotkey = chord.clone();
                        self.status_message =
                            Some(format!("Language cycle hotkey set to {}", chord.display()));
                        self.commit_config(ctx);
                    }
                    HotkeyCaptureTarget::NewShortcut => {
                        self.new_shortcut_trigger = chord.clone();
                        self.status_message = Some(format!("Captured trigger {}", chord.display()));
                    }
                    HotkeyCaptureTarget::None => {}
                }
                self.capture_target = HotkeyCaptureTarget::None;
            }
        }
    }

    fn draw_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let is_rich = self.config.ui_mode == UiMode::RichNative;
        let paused = self.runtime.paused_by_user.load(Ordering::Relaxed);
        let panic = self.runtime.panic_triggered.load(Ordering::Relaxed);
        let game_mode = self.runtime.effective_game_mode();
        let lang_on = self.runtime.language_swap_active.load(Ordering::Relaxed);
        let active_lang_id = self.runtime.current_active_language_id();
        let active_pack = find_language_pack(&active_lang_id);

        ui.horizontal_wrapped(|ui| {
            ui.heading(egui::RichText::new("BINDR").strong());
            if self.is_admin {
                ui.label(
                    egui::RichText::new("[Administrator]")
                        .small()
                        .color(Color32::from_rgb(245, 175, 65)),
                );
            } else {
                ui.label(
                    egui::RichText::new("[Standard User]")
                        .small()
                        .color(Color32::from_rgb(130, 195, 145)),
                );
            }

            ui.separator();

            // Engine status pill & Pause toggle
            let (status_text, status_color) = if panic {
                ("PAUSED (PANIC)", Color32::from_rgb(220, 65, 65))
            } else if paused {
                ("PAUSED", Color32::from_rgb(215, 160, 55))
            } else {
                match game_mode {
                    GameModeBehavior::Normal => ("ACTIVE", Color32::from_rgb(65, 190, 115)),
                    GameModeBehavior::GamingSafe => {
                        ("GAMING SAFE", Color32::from_rgb(235, 140, 50))
                    }
                    GameModeBehavior::FullPause => {
                        ("PAUSED (GAME)", Color32::from_rgb(150, 150, 160))
                    }
                }
            };

            ui.colored_label(status_color, egui::RichText::new(format!("● {status_text}")).strong());
            if panic {
                if ui.button("Clear Panic & Resume").clicked() {
                    self.runtime.clear_panic();
                }
            } else if ui
                .button(if paused { "Resume" } else { "Pause" })
                .clicked()
            {
                let next = !paused;
                self.runtime.paused_by_user.store(next, Ordering::Relaxed);
                if next {
                    self.runtime.release_active_remaps();
                }
            }

            ui.separator();

            // Language Swap status badge + quick click toggle
            let lang_label = if let Some(pack) = &active_pack {
                if lang_on {
                    format!("LANG: {} ({}) ON", pack.native_name, pack.badge)
                } else {
                    format!("LANG: {} OFF", pack.badge)
                }
            } else {
                "LANG: OFF".to_string()
            };
            let lang_color = if lang_on {
                Color32::from_rgb(80, 185, 250)
            } else {
                Color32::GRAY
            };
            if ui
                .button(egui::RichText::new(lang_label).color(lang_color))
                .on_hover_text(format!(
                    "Toggle hotkey: {} | Cycle: {}",
                    self.config.language_toggle_hotkey.display(),
                    self.config.language_cycle_hotkey.display()
                ))
                .clicked()
            {
                self.runtime
                    .language_swap_active
                    .store(!lang_on, Ordering::Relaxed);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // UI Performance Mode Switcher
                let next_mode = if is_rich {
                    UiMode::Minimalistic
                } else {
                    UiMode::RichNative
                };
                if ui
                    .button(format!("UI: {}", self.config.ui_mode.label()))
                    .on_hover_text("Click to switch between Minimalistic (low-spec) and Rich Native UI")
                    .clicked()
                {
                    self.config.ui_mode = next_mode;
                    self.config.has_completed_setup = true;
                    self.commit_config(ctx);
                }

                let remaps_count = self.runtime.total_remaps_fired.load(Ordering::Relaxed);
                ui.label(
                    egui::RichText::new(format!("Events: {remaps_count}"))
                        .small()
                        .weak(),
                );
            });
        });

        ui.add_space(4.0);

        // Row 2: Size Dropdown, Layout Dropdown, Layer View, Detect Physical Key
        ui.horizontal_wrapped(|ui| {
            ui.label("Size:");
            let prev_size = self.config.keyboard_size;
            egui::ComboBox::from_id_salt("kb_size_combo")
                .selected_text(self.config.keyboard_size.label())
                .width(210.0)
                .show_ui(ui, |ui| {
                    for sz in KeyboardSize::ALL {
                        ui.selectable_value(&mut self.config.keyboard_size, sz, sz.label())
                            .on_hover_text(sz.description());
                    }
                });
            if self.config.keyboard_size != prev_size {
                self.commit_config(ctx);
            }

            ui.add_space(6.0);
            ui.label("Layout:");
            let prev_layout = self.config.keyboard_layout;
            egui::ComboBox::from_id_salt("kb_layout_combo")
                .selected_text(self.config.keyboard_layout.label())
                .width(190.0)
                .show_ui(ui, |ui| {
                    for l in KeyboardLayoutKind::ALL {
                        ui.selectable_value(&mut self.config.keyboard_layout, l, l.label());
                    }
                });
            if self.config.keyboard_layout != prev_layout {
                self.commit_config(ctx);
            }

            ui.separator();

            // Layer View Switcher
            for view in [LayerView::Base, LayerView::FnCapsLock, LayerView::LanguagePreview] {
                let selected = self.layer_view == view;
                if ui.selectable_label(selected, view.label()).clicked() {
                    self.layer_view = view;
                    let vk = self.selected_vk;
                    self.select_key(vk);
                }
            }

            ui.separator();

            let detecting = self.runtime.detect_next_key_mode.load(Ordering::Relaxed);
            let detect_label = if detecting {
                "Press any key on keyboard..."
            } else {
                "Detect Physical Key"
            };
            if ui
                .button(
                    egui::RichText::new(detect_label).color(if detecting {
                        Color32::from_rgb(245, 190, 65)
                    } else {
                        ui.visuals().text_color()
                    }),
                )
                .clicked()
            {
                self.runtime
                    .detect_next_key_mode
                    .store(!detecting, Ordering::Relaxed);
            }
        });
    }

    fn draw_setup_banner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.config.has_completed_setup {
            return;
        }
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(28, 34, 46))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(75, 140, 220)))
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong("Welcome to Bindr — Choose Your UI Performance Profile (you can switch anytime)");
                        ui.label("Select Minimalistic Mode for maximum speed on older/low-spec hardware, or Rich Native for mechanical keycap styling and live key illumination.");
                    });
                });
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.strong("Minimalistic Mode (Recommended for Older PCs)");
                        ui.label("Flat 2D schematic, zero glow effects, event-driven repaints only (~2 MB RAM).");
                        if ui.button("Use Minimalistic Mode").clicked() {
                            self.config.ui_mode = UiMode::Minimalistic;
                            self.config.has_completed_setup = true;
                            self.commit_config(ctx);
                        }
                    });
                    cols[1].group(|ui| {
                        ui.strong("Rich Native Mode (Modern Desktop)");
                        ui.label("Styled 3D mechanical keycaps, dual-legend overlays, and live key-press illumination.");
                        if ui.button("Use Rich Native Mode").clicked() {
                            self.config.ui_mode = UiMode::RichNative;
                            self.config.has_completed_setup = true;
                            self.commit_config(ctx);
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    fn draw_visual_keyboard(&mut self, ui: &mut egui::Ui) {
        let (keycaps, board_w, board_h) =
            build_keyboard_layout(self.config.keyboard_size, self.config.keyboard_layout);
        let is_rich = self.config.ui_mode == UiMode::RichNative;

        let avail_w = ui.available_width().max(320.0);
        let pad = if is_rich { 14.0 } else { 8.0 };
        let unit_px = ((avail_w - pad * 2.0) / board_w).clamp(22.0, 50.0);
        let total_px_w = board_w * unit_px + pad * 2.0;
        let total_px_h = board_h * unit_px + pad * 2.0;

        let held_keys: HashSet<u16> = if is_rich {
            self.runtime
                .held_physical_keys
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default()
        } else {
            HashSet::new()
        };
        let fn_held_now = self.runtime.capslock_fn_held.load(Ordering::Relaxed);
        let active_lang_id = self.runtime.current_active_language_id();
        let active_pack = find_language_pack(&active_lang_id);
        let custom_lang_map = self.config.custom_language_overrides.get(&active_lang_id);

        let (canvas_rect, response) =
            ui.allocate_exact_size(Vec2::new(total_px_w, total_px_h), Sense::click());
        let painter = ui.painter_at(canvas_rect);

        // Keyboard case background
        let case_bg = if is_rich {
            Color32::from_rgb(22, 25, 33)
        } else {
            Color32::from_rgb(24, 24, 26)
        };
        let case_border = if is_rich {
            Stroke::new(1.5_f32, Color32::from_rgb(60, 70, 92))
        } else {
            Stroke::new(1.0_f32, Color32::from_rgb(70, 70, 75))
        };
        painter.rect(
            canvas_rect,
            Rounding::same(if is_rich { 10.0 } else { 3.0 }),
            case_bg,
            case_border,
        );

        let origin = Pos2::new(canvas_rect.min.x + pad, canvas_rect.min.y + pad);
        let gap = (unit_px * 0.08).clamp(2.0, 4.0);
        let pointer_pos = response.hover_pos();
        let clicked_pos = if response.clicked() {
            response.interact_pointer_pos()
        } else {
            None
        };

        let mut clicked_vk: Option<u16> = None;

        for cap in &keycaps {
            let hit = is_pointer_over_key(cap, origin, unit_px, gap, clicked_pos);
            if hit {
                clicked_vk = Some(cap.vk);
            }
            let hovered = is_pointer_over_key(cap, origin, unit_px, gap, pointer_pos);
            let selected = self.selected_vk == cap.vk;
            let physically_held = is_rich && held_keys.contains(&cap.vk);

            let (badge_text, badge_color, key_tint) =
                self.compute_key_overlay(cap, active_pack.as_ref(), custom_lang_map, fn_held_now);

            draw_single_keycap(
                &painter,
                cap,
                KeycapDrawStyle {
                    origin,
                    unit_px,
                    gap,
                    is_rich,
                    selected,
                    hovered,
                    physically_held,
                    badge: badge_text.as_deref(),
                    badge_color,
                    tint: key_tint,
                },
            );
        }

        if let Some(vk) = clicked_vk {
            self.select_key(vk);
        }
    }

    fn compute_key_overlay(
        &self,
        cap: &KeyCapDef,
        active_pack: Option<&crate::languages::LanguagePack>,
        custom_lang_map: Option<&std::collections::BTreeMap<u16, String>>,
        fn_held_now: bool,
    ) -> (Option<String>, Color32, Option<Color32>) {
        match self.layer_view {
            LayerView::Base => {
                if let Some(action) = self.config.base_remaps.get(&cap.vk) {
                    let is_media = matches!(action, RemapAction::Media(_));
                    let col = if is_media {
                        Color32::from_rgb(75, 210, 140)
                    } else {
                        Color32::from_rgb(80, 195, 255)
                    };
                    (Some(action.short_summary()), col, Some(col))
                } else if cap.vk == VK_CAPITAL && self.config.capslock_fn.enabled {
                    let col = if fn_held_now {
                        Color32::from_rgb(255, 195, 70)
                    } else {
                        Color32::from_rgb(235, 165, 60)
                    };
                    (Some("FN HOLD".to_string()), col, Some(col))
                } else {
                    (None, Color32::GRAY, None)
                }
            }
            LayerView::FnCapsLock => {
                if cap.vk == VK_CAPITAL {
                    let col = Color32::from_rgb(245, 175, 55);
                    (Some("FN KEY".to_string()), col, Some(col))
                } else if let Some(action) = self.config.capslock_fn.layer_binds.get(&cap.vk) {
                    let is_media = matches!(action, RemapAction::Media(_));
                    let col = if is_media {
                        Color32::from_rgb(75, 210, 140)
                    } else {
                        Color32::from_rgb(245, 180, 75)
                    };
                    (Some(action.short_summary()), col, Some(col))
                } else {
                    (None, Color32::GRAY, None)
                }
            }
            LayerView::LanguagePreview => {
                if let Some(pack) = active_pack {
                    if let Some(out) = lookup_language_output(pack, custom_lang_map, cap.vk, false) {
                        let col = Color32::from_rgb(130, 200, 255);
                        return (Some(out), col, Some(col));
                    }
                }
                (None, Color32::GRAY, None)
            }
        }
    }

    fn draw_workspace_tabs(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            for (tab, label) in [
                (WorkspaceTab::KeyInspector, "1. Key & 60% Fn Inspector"),
                (WorkspaceTab::Shortcuts, "2. Spotify / Media Shortcuts"),
                (WorkspaceTab::Languages, "3. Zero-Install Language Swap"),
                (WorkspaceTab::Safety, "4. Gaming, Admin & Panic"),
            ] {
                if ui.selectable_label(self.active_tab == tab, label).clicked() {
                    self.active_tab = tab;
                }
            }
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match self.active_tab {
                WorkspaceTab::KeyInspector => self.draw_key_inspector_tab(ui, ctx),
                WorkspaceTab::Shortcuts => self.draw_shortcuts_tab(ui, ctx),
                WorkspaceTab::Languages => self.draw_languages_tab(ui, ctx),
                WorkspaceTab::Safety => self.draw_safety_tab(ui, ctx),
            });
    }

    fn draw_key_inspector_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let key_name = vk_friendly_name(self.selected_vk, self.config.keyboard_layout);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Selected Key: {key_name}"));
            ui.label(
                egui::RichText::new(format!("(VK 0x{:02X})", self.selected_vk))
                    .small()
                    .weak(),
            );
            ui.separator();
            ui.label("Editing Target Layer:");
            let is_fn_layer = self.layer_view == LayerView::FnCapsLock;
            if ui.selectable_label(!is_fn_layer, "Base Layer").clicked() {
                self.layer_view = LayerView::Base;
                self.select_key(self.selected_vk);
            }
            if ui
                .selectable_label(is_fn_layer, "Fn Layer (Hold CapsLock)")
                .clicked()
            {
                self.layer_view = LayerView::FnCapsLock;
                self.select_key(self.selected_vk);
            }
        });

        ui.add_space(6.0);

        ui.columns(2, |cols| {
            // Left column: Selected key binding editor
            cols[0].group(|ui| {
                ui.strong(if self.layer_view == LayerView::FnCapsLock {
                    "Action while holding CapsLock + this key"
                } else {
                    "Base Layer Key Remap"
                });
                ui.add_space(4.0);

                render_action_draft_editor(ui, &mut self.draft, self.config.keyboard_layout);

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Apply Binding").clicked() {
                        let new_action = self.draft.to_action();
                        if self.layer_view == LayerView::FnCapsLock {
                            match new_action {
                                Some(act) => {
                                    self.config
                                        .capslock_fn
                                        .layer_binds
                                        .insert(self.selected_vk, act);
                                }
                                None => {
                                    self.config
                                        .capslock_fn
                                        .layer_binds
                                        .remove(&self.selected_vk);
                                }
                            }
                        } else {
                            match new_action {
                                Some(act) => {
                                    self.config.base_remaps.insert(self.selected_vk, act);
                                }
                                None => {
                                    self.config.base_remaps.remove(&self.selected_vk);
                                }
                            }
                        }
                        self.status_message = Some(format!("Updated binding for {key_name}."));
                        self.commit_config(ctx);
                    }

                    if ui.button("Reset This Key").clicked() {
                        if self.layer_view == LayerView::FnCapsLock {
                            self.config
                                .capslock_fn
                                .layer_binds
                                .remove(&self.selected_vk);
                        } else {
                            self.config.base_remaps.remove(&self.selected_vk);
                        }
                        self.draft = ActionDraft::from_action(None);
                        self.status_message = Some(format!("Cleared binding on {key_name}."));
                        self.commit_config(ctx);
                    }
                });
            });

            // Right column: 60% CapsLock Virtual Fn settings & Survival Preset
            cols[1].group(|ui| {
                ui.strong("60% CapsLock Virtual Fn Layer (Tap-Hold)");
                let mut fn_enabled = self.config.capslock_fn.enabled;
                if ui
                    .checkbox(
                        &mut fn_enabled,
                        "Enable Hold CapsLock as Virtual Fn Key",
                    )
                    .changed()
                {
                    self.config.capslock_fn.enabled = fn_enabled;
                    self.commit_config(ctx);
                }

                ui.horizontal(|ui| {
                    ui.label("Quick Tap CapsLock alone:");
                    let tap_label = self.config.capslock_fn.tap_action.short_summary();
                    egui::ComboBox::from_id_salt("capslock_tap_combo")
                        .selected_text(tap_label)
                        .show_ui(ui, |ui| {
                            let choices = [
                                ("Normal CapsLock", RemapAction::Key(VK_CAPITAL)),
                                ("Escape (60% Favorite)", RemapAction::Key(0x1B)),
                                (
                                    "Spotify / Media Play-Pause",
                                    RemapAction::Media(MediaAction::PlayPause),
                                ),
                                ("Toggle Language Swap", RemapAction::ToggleLanguageSwap),
                            ];
                            for (lbl, act) in choices {
                                if ui
                                    .selectable_label(self.config.capslock_fn.tap_action == act, lbl)
                                    .clicked()
                                {
                                    self.config.capslock_fn.tap_action = act;
                                    self.commit_config(ctx);
                                }
                            }
                        });
                });

                ui.add_space(4.0);
                ui.label("Built-in Fn Layer includes: IJKL/WASD Arrows, 1-= as F1-F12, Backspace->Del, P/Space=Play/Pause, N/]=Next Track, B/[=Prev Track, U/O/M=Volume.");

                ui.add_space(4.0);
                if ui
                    .button("Apply 60% CapsLock Survival Preset")
                    .clicked()
                {
                    self.config.capslock_fn.enabled = true;
                    self.config.capslock_fn.layer_binds = default_fn_layer_binds();
                    self.layer_view = LayerView::FnCapsLock;
                    self.select_key(self.selected_vk);
                    self.status_message =
                        Some("Restored default 60% CapsLock Virtual Fn preset.".to_string());
                    self.commit_config(ctx);
                }
            });
        });
    }

    fn draw_shortcuts_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.strong("Global Media & Shortcut Remapping (Works while Spotify / Media Apps are in Background)");
        ui.label("Test sending OS-level media keys directly right now:");
        ui.horizontal_wrapped(|ui| {
            for media in MediaAction::ALL {
                if ui.button(media.short_badge()).clicked() {
                    trigger_media_action(media);
                    self.status_message = Some(format!("Sent {}", media.label()));
                }
            }
        });

        ui.separator();
        ui.strong("Active Global Shortcuts");

        let mut remove_idx: Option<usize> = None;
        let mut changed = false;

        for (idx, sc) in self.config.shortcuts.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui.checkbox(&mut sc.enabled, "").changed() {
                    changed = true;
                }
                ui.strong(&sc.name);
                ui.label(format!("[{}]", sc.trigger.display()));
                ui.label("->");
                ui.colored_label(Color32::from_rgb(80, 210, 145), sc.action.short_summary());
                if ui.button("Remove").clicked() {
                    remove_idx = Some(idx);
                }
            });
        }
        if let Some(idx) = remove_idx {
            self.config.shortcuts.remove(idx);
            changed = true;
        }
        if changed {
            self.commit_config(ctx);
        }

        ui.separator();
        ui.group(|ui| {
            ui.strong("Add New Global Shortcut");
            ui.horizontal_wrapped(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut self.new_shortcut_name);

                let capturing = self.capture_target == HotkeyCaptureTarget::NewShortcut
                    && self.runtime.record_hotkey_mode.load(Ordering::Relaxed);
                let btn_text = if capturing {
                    "Press shortcut chord now..."
                } else {
                    "Record Trigger Hotkey"
                };
                if ui.button(btn_text).clicked() {
                    self.capture_target = HotkeyCaptureTarget::NewShortcut;
                    self.runtime
                        .record_hotkey_mode
                        .store(true, Ordering::Relaxed);
                }
                ui.label(format!("Trigger: [{}]", self.new_shortcut_trigger.display()));
            });

            ui.horizontal_wrapped(|ui| {
                ui.label("Target Media Action:");
                egui::ComboBox::from_id_salt("new_shortcut_media_combo")
                    .selected_text(self.new_shortcut_media.label())
                    .show_ui(ui, |ui| {
                        for m in MediaAction::ALL {
                            ui.selectable_value(&mut self.new_shortcut_media, m, m.label());
                        }
                    });

                if ui.button("Add Shortcut").clicked() {
                    let id = format!("custom_{}", self.config.shortcuts.len() + 1);
                    self.config.shortcuts.push(ShortcutBinding {
                        id,
                        name: if self.new_shortcut_name.trim().is_empty() {
                            self.new_shortcut_media.label().to_string()
                        } else {
                            self.new_shortcut_name.trim().to_string()
                        },
                        trigger: self.new_shortcut_trigger.clone(),
                        action: RemapAction::Media(self.new_shortcut_media),
                        enabled: true,
                    });
                    self.commit_config(ctx);
                }
            });
        });
    }

    fn draw_languages_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang_on = self.runtime.language_swap_active.load(Ordering::Relaxed);
        let active_id = self.runtime.current_active_language_id();

        ui.horizontal_wrapped(|ui| {
            ui.strong("Zero-Install Language Swap (Direct Unicode Injection)");
            ui.separator();
            if ui
                .button(if lang_on {
                    "Language Swap: ON (Click to Turn Off)"
                } else {
                    "Language Swap: OFF (Click to Turn On)"
                })
                .clicked()
            {
                self.runtime
                    .language_swap_active
                    .store(!lang_on, Ordering::Relaxed);
            }
        });

        ui.label("Language Swap only activates via your configured hotkey chord so regular keys like 'B' never switch languages accidentally. Shortcuts like Ctrl+C / Ctrl+V / Alt+Tab always pass through.");

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "Toggle Hotkey: [{}]",
                self.config.language_toggle_hotkey.display()
            ));
            let rec_toggle = self.capture_target == HotkeyCaptureTarget::LangToggle
                && self.runtime.record_hotkey_mode.load(Ordering::Relaxed);
            if ui
                .button(if rec_toggle {
                    "Press Toggle Hotkey..."
                } else {
                    "Record Toggle Hotkey"
                })
                .clicked()
            {
                self.capture_target = HotkeyCaptureTarget::LangToggle;
                self.runtime
                    .record_hotkey_mode
                    .store(true, Ordering::Relaxed);
            }

            ui.separator();

            ui.label(format!(
                "Cycle Language Hotkey: [{}]",
                self.config.language_cycle_hotkey.display()
            ));
            let rec_cycle = self.capture_target == HotkeyCaptureTarget::LangCycle
                && self.runtime.record_hotkey_mode.load(Ordering::Relaxed);
            if ui
                .button(if rec_cycle {
                    "Press Cycle Hotkey..."
                } else {
                    "Record Cycle Hotkey"
                })
                .clicked()
            {
                self.capture_target = HotkeyCaptureTarget::LangCycle;
                self.runtime
                    .record_hotkey_mode
                    .store(true, Ordering::Relaxed);
            }
        });

        ui.separator();

        let packs = builtin_language_packs();
        ui.columns(2, |cols| {
            cols[0].group(|ui| {
                ui.strong("Available Languages");
                for pack in &packs {
                    let mut in_cycle = self.config.enabled_languages.contains(&pack.id);
                    let is_active = active_id == pack.id;
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut in_cycle, "").changed() {
                            if in_cycle {
                                if !self.config.enabled_languages.contains(&pack.id) {
                                    self.config.enabled_languages.push(pack.id.clone());
                                }
                            } else if self.config.enabled_languages.len() > 1 {
                                self.config.enabled_languages.retain(|id| id != &pack.id);
                                if self.config.active_language_id == pack.id {
                                    if let Some(first) = self.config.enabled_languages.first() {
                                        self.config.active_language_id = first.clone();
                                    }
                                }
                            }
                            self.commit_config(ctx);
                        }
                        if ui
                            .selectable_label(
                                is_active,
                                format!("{} — {} ({})", pack.name, pack.native_name, pack.badge),
                            )
                            .clicked()
                        {
                            if !self.config.enabled_languages.contains(&pack.id) {
                                self.config.enabled_languages.push(pack.id.clone());
                            }
                            self.config.active_language_id = pack.id.clone();
                            self.layer_view = LayerView::LanguagePreview;
                            self.commit_config(ctx);
                        }
                    });
                }
            });

            cols[1].group(|ui| {
                if let Some(pack) = find_language_pack(&active_id) {
                    ui.strong(format!("{} ({}) Key Map & Test Box", pack.name, pack.native_name));
                    ui.label(&pack.description);
                    ui.add_space(4.0);
                    ui.label("Live Typing Test Area:");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.lang_test_buffer)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    ui.label("Key Mappings (customize any unshifted key override):");

                    let mut edited_override: Option<(u16, String)> = None;
                    egui::ScrollArea::vertical()
                        .id_salt("lang_map_scroll")
                        .max_height(140.0)
                        .show(ui, |ui| {
                            egui::Grid::new("lang_map_grid")
                                .num_columns(4)
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.strong("Key");
                                    ui.strong("Normal");
                                    ui.strong("Shift");
                                    ui.strong("Custom Override");
                                    ui.end_row();

                                    for (vk, default_out) in &pack.unshifted {
                                        let key_lbl = format_vk_short(*vk);
                                        let shift_out = pack
                                            .shifted
                                            .get(vk)
                                            .map(|s| s.as_str())
                                            .unwrap_or("-");
                                        let mut override_val = self
                                            .config
                                            .custom_language_overrides
                                            .get(&pack.id)
                                            .and_then(|m| m.get(vk))
                                            .cloned()
                                            .unwrap_or_default();

                                        ui.label(key_lbl);
                                        ui.label(default_out);
                                        ui.label(shift_out);
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut override_val)
                                                    .desired_width(55.0),
                                            )
                                            .changed()
                                        {
                                            edited_override = Some((*vk, override_val));
                                        }
                                        ui.end_row();
                                    }
                                });
                        });

                    if let Some((vk, val)) = edited_override {
                        let map = self
                            .config
                            .custom_language_overrides
                            .entry(pack.id)
                            .or_default();
                        if val.trim().is_empty() {
                            map.remove(&vk);
                        } else {
                            map.insert(vk, val);
                        }
                        self.commit_config(ctx);
                    }
                }
            });
        });
    }

    fn draw_safety_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.columns(2, |cols| {
            // Left: Gaming Mode & Auto-Detection
            cols[0].group(|ui| {
                ui.strong("Gaming & Anti-Cheat Protection");
                ui.label("Choose how Bindr behaves during games:");
                for mode in GameModeBehavior::ALL {
                    if ui
                        .radio_value(&mut self.config.game_mode, mode, mode.label())
                        .changed()
                    {
                        if mode != GameModeBehavior::Normal {
                            self.runtime.language_swap_active.store(false, Ordering::Relaxed);
                            self.runtime.release_active_remaps();
                        }
                        self.commit_config(ctx);
                    }
                }

                ui.add_space(4.0);
                if ui
                    .checkbox(
                        &mut self.config.auto_detect_games,
                        "Auto-switch to Gaming Safe when a watched game is focused",
                    )
                    .changed()
                {
                    self.commit_config(ctx);
                }

                let fg = self
                    .runtime
                    .foreground_exe
                    .read()
                    .map(|s| s.clone())
                    .unwrap_or_default();
                let auto_on = self.runtime.auto_game_detected.load(Ordering::Relaxed);
                ui.label(format!(
                    "Foreground Process: {} {}",
                    if fg.is_empty() { "<unknown>" } else { &fg },
                    if auto_on { "(Game Detected)" } else { "" }
                ));

                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.new_game_exe_input);
                    if ui.button("Add Game .exe").clicked() {
                        let cleaned = self.new_game_exe_input.trim().to_ascii_lowercase();
                        if !cleaned.is_empty() {
                            self.config.watched_game_exes.insert(cleaned);
                            self.new_game_exe_input.clear();
                            self.commit_config(ctx);
                        }
                    }
                });

                let mut remove_exe: Option<String> = None;
                egui::ScrollArea::vertical()
                    .id_salt("watched_games_scroll")
                    .max_height(100.0)
                    .show(ui, |ui| {
                        for exe in &self.config.watched_game_exes {
                            ui.horizontal(|ui| {
                                ui.label(exe);
                                if ui.small_button("x").clicked() {
                                    remove_exe = Some(exe.clone());
                                }
                            });
                        }
                    });
                if let Some(exe) = remove_exe {
                    self.config.watched_game_exes.remove(&exe);
                    self.commit_config(ctx);
                }
            });

            // Right: Panic Kill-Switch & Administrator Elevation
            cols[1].group(|ui| {
                ui.strong("Emergency Panic Kill-Switch");
                ui.label("Hardcoded & un-remappable safety shortcut:");
                ui.colored_label(
                    Color32::from_rgb(245, 130, 120),
                    "Press Left Ctrl + Left Alt + Backspace anytime",
                );
                ui.label("Immediately pauses all remapping, turns off Language Swap, and releases held keys.");

                if self.runtime.panic_triggered.load(Ordering::Relaxed)
                    && ui.button("Panic Active — Click to Resume Bindr").clicked()
                {
                    self.runtime.clear_panic();
                }

                ui.separator();

                ui.strong("Windows Privileges (Admin vs Standard User)");
                if self.is_admin {
                    ui.colored_label(
                        Color32::from_rgb(245, 175, 65),
                        "Running as Administrator: Can remap keys inside elevated apps & terminals.",
                    );
                } else {
                    ui.colored_label(
                        Color32::from_rgb(130, 200, 145),
                        "Running as Standard User (Recommended): No UAC prompts and friendlier for anti-cheat games.",
                    );
                    ui.label("If you need remaps inside Run-as-Administrator apps, elevate on demand:");
                    if ui.button("Restart Bindr as Administrator").clicked() {
                        let _ = self.config.save();
                        match relaunch_as_admin() {
                            Ok(()) => std::process::exit(0),
                            Err(err) => self.status_message = Some(err),
                        }
                    }
                }
            });
        });
    }
}

impl eframe::App for BindrApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_hook_captures(ctx);

        egui::TopBottomPanel::top("bindr_top_bar").show(ctx, |ui| {
            self.draw_top_bar(ui, ctx);
        });

        egui::TopBottomPanel::bottom("bindr_status_footer").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(
                        "Panic Kill-Switch: Left Ctrl + Left Alt + Backspace",
                    )
                    .small()
                    .weak(),
                );
                if let Some(msg) = &self.status_message {
                    ui.separator();
                    ui.label(egui::RichText::new(msg).small());
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.draw_setup_banner(ui, ctx);
            self.draw_visual_keyboard(ui);
            ui.add_space(6.0);
            self.draw_workspace_tabs(ui, ctx);
        });
    }
}

fn render_action_draft_editor(
    ui: &mut egui::Ui,
    draft: &mut ActionDraft,
    layout: KeyboardLayoutKind,
) {
    ui.horizontal(|ui| {
        ui.label("Action Type:");
        let kind_label = match draft.kind {
            ActionKindChoice::DefaultUnmapped => "Unmodified / Default",
            ActionKindChoice::RemapKey => "Remap to Key",
            ActionKindChoice::Media => "Spotify / Media Control",
            ActionKindChoice::Chord => "Shortcut Chord",
            ActionKindChoice::UnicodeText => "Type Unicode Text",
            ActionKindChoice::ToggleLanguageSwap => "Toggle Language Swap",
            ActionKindChoice::CycleLanguage => "Cycle Language",
            ActionKindChoice::Disabled => "Disable Key",
        };
        egui::ComboBox::from_id_salt("action_kind_combo")
            .selected_text(kind_label)
            .show_ui(ui, |ui| {
                for (k, lbl) in [
                    (ActionKindChoice::DefaultUnmapped, "Unmodified / Default"),
                    (ActionKindChoice::RemapKey, "Remap to Key"),
                    (ActionKindChoice::Media, "Spotify / Media Control"),
                    (ActionKindChoice::Chord, "Shortcut Chord"),
                    (ActionKindChoice::UnicodeText, "Type Unicode Text"),
                    (ActionKindChoice::ToggleLanguageSwap, "Toggle Language Swap"),
                    (ActionKindChoice::CycleLanguage, "Cycle Language"),
                    (ActionKindChoice::Disabled, "Disable Key"),
                ] {
                    ui.selectable_value(&mut draft.kind, k, lbl);
                }
            });
    });

    match draft.kind {
        ActionKindChoice::RemapKey => {
            ui.horizontal(|ui| {
                ui.label("Output Key:");
                egui::ComboBox::from_id_salt("target_vk_combo")
                    .selected_text(vk_friendly_name(draft.target_vk, layout))
                    .show_ui(ui, |ui| {
                        for (vk, lbl) in selectable_vks() {
                            ui.selectable_value(&mut draft.target_vk, vk, lbl);
                        }
                    });
            });
        }
        ActionKindChoice::Media => {
            ui.horizontal(|ui| {
                ui.label("Media Action:");
                egui::ComboBox::from_id_salt("target_media_combo")
                    .selected_text(draft.media.label())
                    .show_ui(ui, |ui| {
                        for m in MediaAction::ALL {
                            ui.selectable_value(&mut draft.media, m, m.label());
                        }
                    });
            });
        }
        ActionKindChoice::Chord => {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut draft.chord_ctrl, "Ctrl");
                ui.checkbox(&mut draft.chord_alt, "Alt");
                ui.checkbox(&mut draft.chord_shift, "Shift");
                ui.checkbox(&mut draft.chord_win, "Win");
                egui::ComboBox::from_id_salt("chord_vk_combo")
                    .selected_text(vk_friendly_name(draft.chord_vk, layout))
                    .show_ui(ui, |ui| {
                        for (vk, lbl) in selectable_vks() {
                            ui.selectable_value(&mut draft.chord_vk, vk, lbl);
                        }
                    });
            });
        }
        ActionKindChoice::UnicodeText => {
            ui.horizontal(|ui| {
                ui.label("Text:");
                ui.text_edit_singleline(&mut draft.text);
            });
        }
        ActionKindChoice::DefaultUnmapped
        | ActionKindChoice::ToggleLanguageSwap
        | ActionKindChoice::CycleLanguage
        | ActionKindChoice::Disabled => {}
    }
}

fn is_pointer_over_key(
    cap: &KeyCapDef,
    origin: Pos2,
    unit_px: f32,
    gap: f32,
    pos: Option<Pos2>,
) -> bool {
    let Some(p) = pos else {
        return false;
    };
    if cap.is_iso_enter {
        let top = Rect::from_min_max(
            Pos2::new(origin.x + cap.x * unit_px + gap * 0.5, origin.y + cap.y * unit_px + gap * 0.5),
            Pos2::new(
                origin.x + (cap.x + cap.w) * unit_px - gap * 0.5,
                origin.y + (cap.y + 1.0) * unit_px - gap * 0.5,
            ),
        );
        let bottom = Rect::from_min_max(
            Pos2::new(
                origin.x + (cap.x + 0.25) * unit_px + gap * 0.5,
                origin.y + (cap.y + 1.0) * unit_px - gap,
            ),
            Pos2::new(
                origin.x + (cap.x + cap.w) * unit_px - gap * 0.5,
                origin.y + (cap.y + cap.h) * unit_px - gap * 0.5,
            ),
        );
        top.contains(p) || bottom.contains(p)
    } else {
        let rect = Rect::from_min_max(
            Pos2::new(origin.x + cap.x * unit_px + gap * 0.5, origin.y + cap.y * unit_px + gap * 0.5),
            Pos2::new(
                origin.x + (cap.x + cap.w) * unit_px - gap * 0.5,
                origin.y + (cap.y + cap.h) * unit_px - gap * 0.5,
            ),
        );
        rect.contains(p)
    }
}

struct KeycapDrawStyle<'a> {
    origin: Pos2,
    unit_px: f32,
    gap: f32,
    is_rich: bool,
    selected: bool,
    hovered: bool,
    physically_held: bool,
    badge: Option<&'a str>,
    badge_color: Color32,
    tint: Option<Color32>,
}

fn draw_single_keycap(painter: &egui::Painter, cap: &KeyCapDef, style: KeycapDrawStyle<'_>) {
    let KeycapDrawStyle {
        origin,
        unit_px,
        gap,
        is_rich,
        selected,
        hovered,
        physically_held,
        badge,
        badge_color,
        tint,
    } = style;
    let is_mod = matches!(
        cap.vk,
        VK_LCONTROL
            | VK_RCONTROL
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
            | VK_CAPITAL
            | 0x08
            | 0x09
            | 0x0D
            | 0x1B
            | 0x5D
    );

    let base_fill = if physically_held {
        Color32::from_rgb(56, 128, 220)
    } else if let Some(t) = tint {
        if is_rich {
            Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 45)
        } else {
            Color32::from_rgb(38, 46, 56)
        }
    } else if is_mod {
        Color32::from_rgb(36, 40, 50)
    } else {
        Color32::from_rgb(46, 51, 63)
    };

    let border_stroke = if selected {
        Stroke::new(2.0_f32, Color32::from_rgb(95, 185, 255))
    } else if physically_held {
        Stroke::new(1.8_f32, Color32::from_rgb(140, 210, 255))
    } else if hovered {
        Stroke::new(1.4_f32, Color32::from_rgb(170, 185, 210))
    } else if let Some(t) = tint {
        Stroke::new(1.2_f32, t)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(76, 84, 102))
    };

    let label_rect = if cap.is_iso_enter {
        let top = Rect::from_min_max(
            Pos2::new(origin.x + cap.x * unit_px + gap * 0.5, origin.y + cap.y * unit_px + gap * 0.5),
            Pos2::new(
                origin.x + (cap.x + cap.w) * unit_px - gap * 0.5,
                origin.y + (cap.y + 1.0) * unit_px - gap * 0.5,
            ),
        );
        let bottom = Rect::from_min_max(
            Pos2::new(
                origin.x + (cap.x + 0.25) * unit_px + gap * 0.5,
                origin.y + (cap.y + 1.0) * unit_px - gap,
            ),
            Pos2::new(
                origin.x + (cap.x + cap.w) * unit_px - gap * 0.5,
                origin.y + (cap.y + cap.h) * unit_px - gap * 0.5,
            ),
        );
        let r = Rounding::same(if is_rich { 5.0 } else { 2.0 });
        painter.rect(top, r, base_fill, border_stroke);
        painter.rect(bottom, r, base_fill, border_stroke);
        // Cover interior seam between top and bottom halves
        let seam = Rect::from_min_max(
            Pos2::new(bottom.min.x + 1.5, top.max.y - 2.5),
            Pos2::new(bottom.max.x - 1.5, bottom.min.y + 3.0),
        );
        painter.rect_filled(seam, Rounding::ZERO, base_fill);
        bottom
    } else {
        let outer = Rect::from_min_max(
            Pos2::new(origin.x + cap.x * unit_px + gap * 0.5, origin.y + cap.y * unit_px + gap * 0.5),
            Pos2::new(
                origin.x + (cap.x + cap.w) * unit_px - gap * 0.5,
                origin.y + (cap.y + cap.h) * unit_px - gap * 0.5,
            ),
        );

        if is_rich {
            // Outer keycap skirt + raised mechanical inner top face
            let skirt = Color32::from_rgb(27, 31, 40);
            painter.rect(
                outer,
                Rounding::same(6.0),
                skirt,
                border_stroke,
            );
            let inner = outer.shrink2(Vec2::new(3.0, 2.5)).translate(Vec2::new(0.0, -1.5));
            let top_fill = if physically_held {
                Color32::from_rgb(80, 155, 245)
            } else {
                base_fill
            };
            painter.rect(
                inner,
                Rounding::same(4.0),
                top_fill,
                Stroke::new(0.8_f32, Color32::from_rgb(95, 105, 125)),
            );
            inner
        } else {
            painter.rect(
                outer,
                Rounding::same(2.0),
                base_fill,
                border_stroke,
            );
            outer
        }
    };

    let text_color = if physically_held {
        Color32::WHITE
    } else {
        Color32::from_rgb(232, 236, 245)
    };
    let font_main = FontId::proportional((unit_px * 0.27).clamp(9.0, 13.5));
    let font_small = FontId::proportional((unit_px * 0.21).clamp(7.5, 10.5));

    if let Some(badge_txt) = badge {
        // Dual legend: native label at top-left, active remap / Fn / language character larger
        painter.text(
            Pos2::new(label_rect.min.x + 4.0, label_rect.min.y + 3.0),
            egui::Align2::LEFT_TOP,
            &cap.primary_label,
            font_small.clone(),
            Color32::from_rgb(165, 175, 195),
        );
        let badge_font = if badge_txt.chars().count() <= 2 {
            FontId::proportional((unit_px * 0.34).clamp(10.0, 16.0))
        } else {
            font_small
        };
        painter.text(
            Pos2::new(label_rect.center().x, label_rect.max.y - 4.0),
            egui::Align2::CENTER_BOTTOM,
            badge_txt,
            badge_font,
            badge_color,
        );
    } else if let Some(shift_lbl) = &cap.shift_label {
        painter.text(
            Pos2::new(label_rect.min.x + 4.0, label_rect.min.y + 3.0),
            egui::Align2::LEFT_TOP,
            shift_lbl,
            font_small,
            Color32::from_rgb(160, 170, 190),
        );
        painter.text(
            Pos2::new(label_rect.min.x + 4.0, label_rect.max.y - 3.0),
            egui::Align2::LEFT_BOTTOM,
            &cap.primary_label,
            font_main,
            text_color,
        );
    } else {
        painter.text(
            label_rect.center(),
            egui::Align2::CENTER_CENTER,
            &cap.primary_label,
            font_main,
            text_color,
        );
    }
}

fn apply_ui_visuals(ctx: &egui::Context, mode: UiMode) {
    let mut visuals = egui::Visuals::dark();
    match mode {
        UiMode::Minimalistic => {
            visuals.panel_fill = Color32::from_rgb(20, 20, 22);
            visuals.window_fill = Color32::from_rgb(22, 22, 25);
            visuals.widgets.noninteractive.rounding = Rounding::same(2.0);
            visuals.widgets.inactive.rounding = Rounding::same(2.0);
            visuals.widgets.hovered.rounding = Rounding::same(2.0);
            visuals.widgets.active.rounding = Rounding::same(2.0);
        }
        UiMode::RichNative => {
            visuals.panel_fill = Color32::from_rgb(17, 20, 27);
            visuals.window_fill = Color32::from_rgb(22, 26, 35);
            visuals.widgets.noninteractive.rounding = Rounding::same(6.0);
            visuals.widgets.inactive.rounding = Rounding::same(6.0);
            visuals.widgets.hovered.rounding = Rounding::same(6.0);
            visuals.widgets.active.rounding = Rounding::same(6.0);
        }
    }
    ctx.set_visuals(visuals);
}
