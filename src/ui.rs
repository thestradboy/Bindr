use crate::hook::{
    is_running_as_admin, relaunch_as_admin, trigger_media_action, HookRuntimeState,
};
use crate::languages::{builtin_language_packs, find_language_pack, lookup_language_output};
use crate::layout::{
    build_keyboard_layout_with_fn, selectable_vks, vk_friendly_name, KeyCapDef, VK_APPS,
    VK_CAPITAL, VK_HARDWARE_FN, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU,
    VK_RSHIFT, VK_RWIN,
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
use std::time::Instant;

/// Cohesive purple color-theory palette shared by panels, keycaps, badges and the setup flow.
mod palette {
    use eframe::egui::Color32;

    // Deep violet surfaces
    pub const PANEL_BG: Color32 = Color32::from_rgb(0x12, 0x0E, 0x1D);
    pub const WINDOW_BG: Color32 = Color32::from_rgb(0x18, 0x12, 0x29);
    pub const CARD_BG: Color32 = Color32::from_rgb(0x1A, 0x14, 0x29);
    pub const SECTION_BG: Color32 = Color32::from_rgb(0x14, 0x0F, 0x22);
    pub const INPUT_BG: Color32 = Color32::from_rgb(0x0D, 0x0A, 0x16);
    pub const SUBTLE_LINE: Color32 = Color32::from_rgb(0x3A, 0x2E, 0x5C);

    // Keyboard case & keycaps
    pub const CASE_BG: Color32 = Color32::from_rgb(0x1B, 0x15, 0x2C);
    pub const CASE_BORDER: Color32 = Color32::from_rgb(0x4D, 0x3C, 0x7A);
    pub const SKIRT: Color32 = Color32::from_rgb(0x22, 0x1A, 0x38);
    pub const KEYCAP_FILL: Color32 = Color32::from_rgb(0x31, 0x26, 0x50);
    pub const MOD_FILL: Color32 = Color32::from_rgb(0x27, 0x1E, 0x40);
    pub const KEY_BORDER: Color32 = Color32::from_rgb(0x55, 0x42, 0x84);
    pub const KEY_TOP_EDGE: Color32 = Color32::from_rgb(0x6B, 0x55, 0xA0);
    pub const KEY_HOVER: Color32 = Color32::from_rgb(0xB9, 0xA8, 0xE8);

    // Amethyst primary accent
    pub const AMETHYST: Color32 = Color32::from_rgb(0x8B, 0x5C, 0xF6);
    pub const LAVENDER: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);
    pub const ROYAL: Color32 = Color32::from_rgb(0x7C, 0x3A, 0xED);
    pub const LILAC: Color32 = Color32::from_rgb(0xC4, 0xB5, 0xFD);

    // Complementary / split-complementary accents
    pub const GOLD: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
    pub const AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
    pub const EMERALD: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
    pub const CORAL: Color32 = Color32::from_rgb(0xFB, 0x71, 0x85);

    // Text
    pub const CREAM: Color32 = Color32::from_rgb(0xFA, 0xF5, 0xEE);
    pub const TEXT_BODY: Color32 = Color32::from_rgb(0xE6, 0xDF, 0xF5);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xB8, 0xAE, 0xD0);
}

use palette::*;

/// Length of the startup brand splash, in seconds.
const INTRO_SPLASH_SECS: f32 = 1.6;
/// Window during which the physical Fn compatibility check listens for a key, in seconds.
const FN_CHECK_SECS: f32 = 3.0;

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
    brand_logo_tex: Option<egui::TextureHandle>,
    show_intro_splash: bool,
    intro_started_at: Instant,
    show_setup_modal: bool,
    fn_check_started_at: Option<Instant>,
    fn_check_feedback: Option<String>,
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
        let show_setup_modal = !config.has_completed_setup;

        let brand_logo_tex = eframe::icon_data::from_png_bytes(include_bytes!(
            "../assets/brand_logo/bindr_brand_logo_512x512.png"
        ))
        .ok()
        .map(|icon| {
            let color_img = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            cc.egui_ctx
                .load_texture("bindr_brand_logo", color_img, egui::TextureOptions::LINEAR)
        });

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
            brand_logo_tex,
            show_intro_splash: true,
            intro_started_at: Instant::now(),
            show_setup_modal,
            fn_check_started_at: None,
            fn_check_feedback: None,
        }
    }

    /// Effective Virtual Fn trigger key (falls back to CapsLock when unset).
    fn fn_trigger_vk(&self) -> u16 {
        match self.config.capslock_fn.trigger_vk {
            0 => VK_CAPITAL,
            vk => vk,
        }
    }

    /// Updates the Virtual Fn trigger and keeps a default quick-tap binding in sync
    /// so switching away from CapsLock won't accidentally toggle CapsLock on quick taps.
    fn set_fn_trigger(&mut self, new_trigger: u16) {
        let prev_trigger = self.fn_trigger_vk();
        self.config.capslock_fn.trigger_vk = new_trigger;
        if self.config.capslock_fn.tap_action == RemapAction::Key(prev_trigger) {
            self.config.capslock_fn.tap_action = if new_trigger == VK_HARDWARE_FN {
                RemapAction::Disabled
            } else {
                RemapAction::Key(new_trigger)
            };
        }
    }

    fn start_fn_check(&mut self) {
        self.fn_check_started_at = Some(Instant::now());
        self.fn_check_feedback = None;
        self.runtime.detected_fn_vk.store(0, Ordering::Relaxed);
        self.runtime.fn_test_mode.store(true, Ordering::Relaxed);
    }

    /// Advances a running Fn compatibility check: applies a detected signal or times out.
    fn poll_fn_check(&mut self, ctx: &egui::Context) {
        let Some(started) = self.fn_check_started_at else {
            return;
        };
        let vk = self.runtime.detected_fn_vk.swap(0, Ordering::Relaxed);
        if vk != 0 {
            self.finish_fn_check(ctx, Some(vk));
        } else if started.elapsed().as_secs_f32() >= FN_CHECK_SECS {
            self.finish_fn_check(ctx, None);
        } else {
            ctx.request_repaint();
        }
    }

    /// Stores the Fn check result. `None` means no hardware Fn signal reached Windows.
    fn finish_fn_check(&mut self, ctx: &egui::Context, detected: Option<u16>) {
        self.runtime.fn_test_mode.store(false, Ordering::Relaxed);
        self.fn_check_started_at = None;

        let feedback = match detected {
            Some(vk) if !is_regular_typing_key(vk) => {
                self.config.capslock_fn.has_hardware_fn = true;
                self.set_fn_trigger(vk);
                "Detected physical Fn signal! Fn key added to your on-screen layout.".to_string()
            }
            other => {
                self.config.capslock_fn.has_hardware_fn = false;
                self.set_fn_trigger(VK_CAPITAL);
                match other {
                    Some(vk) => format!(
                        "{} is a regular key, not an Fn signal — using CapsLock Virtual Fn (Fn key hidden from layout).",
                        vk_friendly_name(vk, self.config.keyboard_layout)
                    ),
                    None => "Fn hidden by hardware — using CapsLock Virtual Fn (Fn key hidden from layout).".to_string(),
                }
            }
        };
        self.config.has_checked_fn = true;
        self.status_message = Some(feedback.clone());
        self.fn_check_feedback = Some(feedback);
        self.commit_config(ctx);
    }

    fn complete_setup(&mut self, ctx: &egui::Context) {
        if self.fn_check_started_at.take().is_some() {
            self.runtime.fn_test_mode.store(false, Ordering::Relaxed);
        }
        self.config.has_completed_setup = true;
        self.show_setup_modal = false;
        self.status_message = Some(format!(
            "Setup saved. Settings live in {}",
            BindrConfig::options_txt_path().display()
        ));
        self.commit_config(ctx);
    }

    /// Hardware-Fn visibility checkbox plus the Virtual Fn trigger selector.
    fn draw_fn_trigger_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, id_salt: &str) {
        let mut changed = ui
            .checkbox(
                &mut self.config.capslock_fn.has_hardware_fn,
                "Show Fn key on visual keyboard layout",
            )
            .changed();

        let current = self.fn_trigger_vk();
        let hardware_vk = if matches!(current, VK_CAPITAL | VK_RMENU | VK_APPS | VK_RCONTROL) {
            VK_HARDWARE_FN
        } else {
            current
        };
        ui.horizontal(|ui| {
            ui.label("Virtual Fn trigger:");
            egui::ComboBox::from_id_salt(id_salt)
                .selected_text(fn_trigger_label(current))
                .show_ui(ui, |ui| {
                    for vk in [VK_CAPITAL, VK_RMENU, VK_APPS, VK_RCONTROL, hardware_vk] {
                        if ui
                            .selectable_label(current == vk, fn_trigger_label(vk))
                            .clicked()
                            && current != vk
                        {
                            self.set_fn_trigger(vk);
                            if vk == hardware_vk {
                                self.config.capslock_fn.has_hardware_fn = true;
                            }
                            changed = true;
                        }
                    }
                });
        });

        if changed {
            self.config.has_checked_fn = true;
            self.commit_config(ctx);
        }
    }

    fn draw_intro_splash(&mut self, ctx: &egui::Context) {
        let elapsed = self.intro_started_at.elapsed().as_secs_f32();
        let skipped = ctx.input(|i| {
            i.pointer.any_click()
                || i.key_pressed(egui::Key::Enter)
                || i.key_pressed(egui::Key::Space)
                || i.key_pressed(egui::Key::Escape)
        });
        if skipped || elapsed >= INTRO_SPLASH_SECS {
            self.show_intro_splash = false;
            ctx.request_repaint();
            return;
        }
        ctx.request_repaint();

        let fade = (elapsed / 0.35).clamp(0.0, 1.0);
        let progress = (elapsed / INTRO_SPLASH_SECS).clamp(0.0, 1.0);
        let logo_id = self.brand_logo_tex.as_ref().map(|t| t.id());

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(PANEL_BG))
            .show(ctx, |ui| {
                let painter = ui.painter();
                let center = ui.max_rect().center();
                let logo_rect =
                    Rect::from_center_size(Pos2::new(center.x, center.y - 80.0), Vec2::splat(220.0));

                painter.circle_filled(
                    logo_rect.center(),
                    150.0,
                    Color32::from_rgba_unmultiplied(0x8B, 0x5C, 0xF6, (26.0 * fade) as u8),
                );
                if let Some(id) = logo_id {
                    painter.image(
                        id,
                        logo_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE.gamma_multiply(fade),
                    );
                }
                painter.text(
                    Pos2::new(center.x, logo_rect.max.y + 14.0),
                    egui::Align2::CENTER_TOP,
                    "BINDR",
                    FontId::proportional(34.0),
                    CREAM.gamma_multiply(fade),
                );
                painter.text(
                    Pos2::new(center.x, logo_rect.max.y + 58.0),
                    egui::Align2::CENTER_TOP,
                    "Remap any key • 60% Virtual Fn • Instant Unicode",
                    FontId::proportional(15.0),
                    TEXT_MUTED.gamma_multiply(fade),
                );

                // Amethyst-to-gold progress bar
                let track = Rect::from_center_size(
                    Pos2::new(center.x, logo_rect.max.y + 102.0),
                    Vec2::new(260.0, 6.0),
                );
                painter.rect_filled(track, Rounding::same(3.0), SKIRT);
                let fill = Rect::from_min_size(
                    track.min,
                    Vec2::new(track.width() * progress, track.height()),
                );
                let end_color = lerp_color(AMETHYST, GOLD, progress);
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(fill.left_top(), AMETHYST);
                mesh.colored_vertex(fill.right_top(), end_color);
                mesh.colored_vertex(fill.right_bottom(), end_color);
                mesh.colored_vertex(fill.left_bottom(), AMETHYST);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(egui::Shape::mesh(mesh));
            });
    }

    fn draw_setup_modal(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        // Dim everything behind the card (panels sit below this layer, windows above it).
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::PanelResizeLine,
            egui::Id::new("bindr_setup_backdrop"),
        ))
        .rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(185));

        let logo_id = self.brand_logo_tex.as_ref().map(|t| t.id());
        let body_max_h = (screen.height() - 80.0).max(240.0);

        egui::Window::new("bindr_discord_setup_modal")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .movable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(490.0)
            .max_width(490.0)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.5_f32, AMETHYST))
                    .rounding(12.0)
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("setup_modal_scroll")
                    .max_height(body_max_h)
                    .show(ui, |ui| self.draw_setup_modal_body(ui, ctx, logo_id));
            });
    }

    fn draw_setup_modal_body(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        logo_id: Option<egui::TextureId>,
    ) {
        ui.set_width(490.0);

        // Header
        ui.vertical_centered(|ui| {
            if let Some(id) = logo_id {
                ui.add(egui::Image::new((id, Vec2::splat(96.0))));
            }
            ui.add_space(6.0);
            draw_pill(ui, "WELCOME TO BINDR", LAVENDER);
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Choose Your Layout & UI Design")
                    .heading()
                    .strong()
                    .color(CREAM),
            );
        });
        ui.add_space(12.0);

        // Section 1: physical Fn key check
        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("1 · Physical Fn Key Check").strong().color(CREAM));
            ui.label(
                egui::RichText::new(
                    "Some keyboards hide Fn from Windows, while others expose it. Checking sets the right layout on screen.",
                )
                .small()
                .color(TEXT_MUTED),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(started) = self.fn_check_started_at {
                    let remaining = (FN_CHECK_SECS - started.elapsed().as_secs_f32()).max(0.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Press your physical Fn key now... ({remaining:.1}s)"
                        ))
                        .strong()
                        .color(GOLD),
                    );
                } else if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Test My Physical Fn Key (3s Check)")
                                .strong()
                                .color(CREAM),
                        )
                        .fill(ROYAL),
                    )
                    .clicked()
                {
                    self.start_fn_check();
                }
                if ui.button("No Fn Signal / Use CapsLock").clicked() {
                    self.finish_fn_check(ctx, None);
                }
            });
            if let Some(msg) = &self.fn_check_feedback {
                let col = if self.config.capslock_fn.has_hardware_fn {
                    EMERALD
                } else {
                    GOLD
                };
                ui.label(egui::RichText::new(msg).small().color(col));
            }
            ui.add_space(6.0);
            self.draw_fn_trigger_controls(ui, ctx, "setup_fn_trigger_combo");
        });
        ui.add_space(10.0);

        // Section 2: UI design choice
        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("2 · UI Design").strong().color(CREAM));
            ui.add_space(6.0);
            let current = self.config.ui_mode;
            let mut picked: Option<UiMode> = None;
            ui.columns(2, |cols| {
                if design_card(
                    &mut cols[0],
                    "Minimalistic",
                    "Flat 2D schematic • Zero extra repaints • Best for older/low-spec PCs",
                    current == UiMode::Minimalistic,
                ) {
                    picked = Some(UiMode::Minimalistic);
                }
                if design_card(
                    &mut cols[1],
                    "Rich Native",
                    "3D Amethyst keycaps • Dual legends • Live keypress glow",
                    current == UiMode::RichNative,
                ) {
                    picked = Some(UiMode::RichNative);
                }
            });
            if let Some(mode) = picked.filter(|m| *m != current) {
                self.config.ui_mode = mode;
                self.commit_config(ctx);
            }
        });
        ui.add_space(14.0);

        // Action footer
        let cta = egui::Button::new(
            egui::RichText::new("Save & Enter Bindr")
                .strong()
                .size(15.0)
                .color(CREAM),
        )
        .fill(ROYAL)
        .stroke(Stroke::new(1.0_f32, LAVENDER))
        .rounding(8.0);
        if ui.add_sized([ui.available_width(), 40.0], cta).clicked() {
            self.complete_setup(ctx);
        }
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Saved to {}",
                    BindrConfig::options_txt_path().display()
                ))
                .small()
                .color(TEXT_MUTED),
            );
        });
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
            ui.heading(egui::RichText::new("BINDR").strong().color(CREAM));
            if self.is_admin {
                ui.label(egui::RichText::new("[Administrator]").small().color(GOLD));
            } else {
                ui.label(egui::RichText::new("[Standard User]").small().color(EMERALD));
            }

            ui.separator();

            // Engine status pill & Pause toggle
            let (status_text, status_color) = if panic {
                ("PAUSED (PANIC)", CORAL)
            } else if paused {
                ("PAUSED", AMBER)
            } else {
                match game_mode {
                    GameModeBehavior::Normal => ("ACTIVE", EMERALD),
                    GameModeBehavior::GamingSafe => ("GAMING SAFE", CORAL),
                    GameModeBehavior::FullPause => ("PAUSED (GAME)", TEXT_MUTED),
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
            let lang_color = if lang_on { LAVENDER } else { TEXT_MUTED };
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

                if ui
                    .button(egui::RichText::new("Setup / Fn Check").color(LILAC))
                    .on_hover_text("Reopen the layout, Fn key and UI design setup")
                    .clicked()
                {
                    self.show_setup_modal = true;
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
                        GOLD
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

    fn draw_visual_keyboard(&mut self, ui: &mut egui::Ui) {
        let (keycaps, board_w, board_h) = build_keyboard_layout_with_fn(
            self.config.keyboard_size,
            self.config.keyboard_layout,
            self.config.capslock_fn.has_hardware_fn,
            self.config.capslock_fn.trigger_vk,
        );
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
        let case_border = Stroke::new(if is_rich { 1.5_f32 } else { 1.0_f32 }, CASE_BORDER);
        painter.rect(
            canvas_rect,
            Rounding::same(if is_rich { 10.0 } else { 3.0 }),
            CASE_BG,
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
        let fn_trigger_vk = self.fn_trigger_vk();
        let fn_cfg = &self.config.capslock_fn;
        let is_hardware_fn_cap = fn_cfg.has_hardware_fn && cap.vk == VK_HARDWARE_FN;
        let is_fn_key = cap.vk == fn_trigger_vk || is_hardware_fn_cap;
        let fn_color = if fn_held_now { GOLD } else { AMBER };

        match self.layer_view {
            LayerView::Base => {
                if let Some(action) = self.config.base_remaps.get(&cap.vk) {
                    let col = if matches!(action, RemapAction::Media(_)) {
                        EMERALD
                    } else {
                        LAVENDER
                    };
                    (Some(action.short_summary()), col, Some(col))
                } else if is_fn_key && (fn_cfg.enabled || is_hardware_fn_cap) {
                    let label = if fn_cfg.enabled && cap.vk == fn_trigger_vk {
                        "FN HOLD"
                    } else {
                        "FN KEY"
                    };
                    (Some(label.to_string()), fn_color, Some(fn_color))
                } else {
                    (None, TEXT_MUTED, None)
                }
            }
            LayerView::FnCapsLock => {
                if is_fn_key {
                    (Some("FN KEY".to_string()), GOLD, Some(GOLD))
                } else if let Some(action) = fn_cfg.layer_binds.get(&cap.vk) {
                    let col = if matches!(action, RemapAction::Media(_)) {
                        EMERALD
                    } else {
                        AMBER
                    };
                    (Some(action.short_summary()), col, Some(col))
                } else {
                    (None, TEXT_MUTED, None)
                }
            }
            LayerView::LanguagePreview => {
                if let Some(pack) = active_pack {
                    if let Some(out) = lookup_language_output(pack, custom_lang_map, cap.vk, false) {
                        return (Some(out), LILAC, Some(LILAC));
                    }
                }
                (None, TEXT_MUTED, None)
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
            let fn_layer_label = format!(
                "Fn Layer (Hold {})",
                fn_trigger_label(self.fn_trigger_vk())
            );
            if ui
                .selectable_label(is_fn_layer, fn_layer_label)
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
                if self.layer_view == LayerView::FnCapsLock {
                    ui.strong(format!(
                        "Action while holding {} + this key",
                        fn_trigger_label(self.fn_trigger_vk())
                    ));
                } else {
                    ui.strong("Base Layer Key Remap");
                }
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

                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Virtual Fn Trigger & Hardware Fn")
                        .strong()
                        .color(GOLD),
                );
                self.draw_fn_trigger_controls(ui, ctx, "inspector_fn_trigger_combo");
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
                ui.colored_label(EMERALD, sc.action.short_summary());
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
                ui.colored_label(CORAL, "Press Left Ctrl + Left Alt + Backspace anytime");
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
                        GOLD,
                        "Running as Administrator: Can remap keys inside elevated apps & terminals.",
                    );
                } else {
                    ui.colored_label(
                        EMERALD,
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

                ui.separator();
                ui.strong("Persistent Settings Storage");
                ui.label(
                    egui::RichText::new(format!(
                        "All settings are saved to: {}",
                        BindrConfig::options_txt_path().display()
                    ))
                    .small()
                    .color(TEXT_MUTED),
                );
            });
        });
    }
}

impl eframe::App for BindrApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_hook_captures(ctx);
        self.poll_fn_check(ctx);

        if self.show_intro_splash {
            self.draw_intro_splash(ctx);
            return;
        }

        let modal_open = self.show_setup_modal;

        egui::TopBottomPanel::top("bindr_top_bar").show(ctx, |ui| {
            ui.add_enabled_ui(!modal_open, |ui| self.draw_top_bar(ui, ctx));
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
            ui.add_enabled_ui(!modal_open, |ui| {
                self.draw_visual_keyboard(ui);
                ui.add_space(6.0);
                self.draw_workspace_tabs(ui, ctx);
            });
        });

        if modal_open {
            self.draw_setup_modal(ctx);
        }
    }
}

/// Human-readable name for a Virtual Fn trigger key.
fn fn_trigger_label(vk: u16) -> String {
    match vk {
        0 | VK_CAPITAL => "CapsLock".to_string(),
        VK_RMENU => "Right Alt".to_string(),
        VK_APPS => "Menu".to_string(),
        VK_RCONTROL => "Right Ctrl".to_string(),
        other => format!("Hardware Fn (VK 0x{other:02X})"),
    }
}

/// Keys that produce normal typing input and must never be adopted as an Fn trigger.
fn is_regular_typing_key(vk: u16) -> bool {
    matches!(
        vk,
        0x08 | 0x09
            | 0x0D
            | 0x1B
            | 0x20
            | VK_CAPITAL
            | 0x30..=0x39
            | 0x41..=0x5A
            | 0x60..=0x6F
            | 0xBA..=0xC0
            | 0xDB..=0xDF
    )
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn section_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(SECTION_BG)
        .stroke(Stroke::new(1.0_f32, SUBTLE_LINE))
        .rounding(10.0)
        .inner_margin(egui::Margin::same(12.0))
}

/// Small rounded label pill, centered by the surrounding layout.
fn draw_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(11.0), color);
    let (rect, _) = ui.allocate_exact_size(galley.size() + Vec2::new(22.0, 8.0), Sense::hover());
    ui.painter().rect(
        rect,
        Rounding::same(rect.height() * 0.5),
        Color32::from_rgba_unmultiplied(0x8B, 0x5C, 0xF6, 40),
        Stroke::new(1.0_f32, AMETHYST),
    );
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);
}

/// Selectable UI-design card used in the setup modal. Returns `true` when clicked.
fn design_card(ui: &mut egui::Ui, title: &str, desc: &str, selected: bool) -> bool {
    let (fill, stroke, dot) = if selected {
        (
            Color32::from_rgba_unmultiplied(0x7C, 0x3A, 0xED, 60),
            Stroke::new(2.0_f32, AMETHYST),
            LAVENDER,
        )
    } else {
        (SECTION_BG, Stroke::new(1.0_f32, KEY_BORDER), TEXT_MUTED)
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(10.0)
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("●").color(dot));
                ui.label(egui::RichText::new(title).strong().color(CREAM));
            });
            ui.label(egui::RichText::new(desc).small().color(TEXT_MUTED));
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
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
        ROYAL
    } else if let Some(t) = tint {
        if is_rich {
            lerp_color(KEYCAP_FILL, t, 0.22)
        } else {
            MOD_FILL
        }
    } else if is_mod {
        MOD_FILL
    } else {
        KEYCAP_FILL
    };

    let border_stroke = if selected {
        Stroke::new(2.0_f32, LAVENDER)
    } else if physically_held {
        Stroke::new(1.8_f32, LILAC)
    } else if hovered {
        Stroke::new(1.4_f32, KEY_HOVER)
    } else if let Some(t) = tint {
        Stroke::new(1.2_f32, t)
    } else {
        Stroke::new(1.0_f32, KEY_BORDER)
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
            painter.rect(outer, Rounding::same(6.0), SKIRT, border_stroke);
            let inner = outer.shrink2(Vec2::new(3.0, 2.5)).translate(Vec2::new(0.0, -1.5));
            let top_edge = if physically_held { LILAC } else { KEY_TOP_EDGE };
            painter.rect(
                inner,
                Rounding::same(4.0),
                base_fill,
                Stroke::new(0.8_f32, top_edge),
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
        CREAM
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
            TEXT_MUTED,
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
            TEXT_MUTED,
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
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = WINDOW_BG;
    visuals.window_stroke = Stroke::new(1.0_f32, CASE_BORDER);
    visuals.faint_bg_color = Color32::from_rgb(0x1E, 0x17, 0x31);
    visuals.extreme_bg_color = INPUT_BG;
    visuals.hyperlink_color = LAVENDER;
    visuals.selection.bg_fill = ROYAL;
    visuals.selection.stroke = Stroke::new(1.0_f32, LILAC);

    let radius = match mode {
        UiMode::Minimalistic => 2.0,
        UiMode::RichNative => 6.0,
    };
    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = WINDOW_BG;
    w.noninteractive.weak_bg_fill = WINDOW_BG;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, SUBTLE_LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_BODY);
    w.inactive.bg_fill = MOD_FILL;
    w.inactive.weak_bg_fill = Color32::from_rgb(0x2A, 0x20, 0x45);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_BODY);
    w.hovered.bg_fill = Color32::from_rgb(0x3A, 0x2C, 0x60);
    w.hovered.weak_bg_fill = Color32::from_rgb(0x3A, 0x2C, 0x60);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, AMETHYST);
    w.hovered.fg_stroke = Stroke::new(1.5_f32, CREAM);
    w.active.bg_fill = ROYAL;
    w.active.weak_bg_fill = ROYAL;
    w.active.bg_stroke = Stroke::new(1.0_f32, LILAC);
    w.active.fg_stroke = Stroke::new(2.0_f32, CREAM);
    w.open.weak_bg_fill = Color32::from_rgb(0x2E, 0x23, 0x4D);
    for wv in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        wv.rounding = Rounding::same(radius);
    }
    ctx.set_visuals(visuals);
}
