//! Interactive visual keyboard and onboarding design previews drawn on an
//! `iced` canvas.
//!
//! [`KeyboardCanvasProgram`] renders the configured board (Regular or Minimal
//! style), hit-tests keycaps including the L-shaped ISO Enter, and turns mouse
//! input into [`KeyboardCanvasEvent`]s: hover, click-to-select and
//! drag-and-drop key swapping. [`MiniDesignPreviewProgram`] draws the small
//! five-key cluster shown on the design cards of the setup flow.

use crate::languages::{find_language_pack, lookup_language_output, LanguagePack};
use crate::layout::{
    build_keyboard_layout_with_fn, vk_friendly_name, KeyCapDef, VK_APPS, VK_BACK, VK_CAPITAL,
    VK_ESCAPE, VK_HARDWARE_FN, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RETURN,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_TAB,
};
use crate::models::{BindrConfig, LayerView, RemapAction, UiMode};
use iced::alignment::{Horizontal, Vertical};
use iced::font::Weight;
use iced::mouse;
use iced::widget::canvas::{
    self, event::Status, Event, Frame, Geometry, LineDash, Path, Stroke, Text,
};
use iced::widget::text::Shaping;
use iced::{Color, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::collections::HashSet;

/// Cohesive purple color-theory palette shared by the canvas and the panels around it.
pub mod palette {
    use iced::Color;

    /// Opaque color from 8-bit sRGB channels, usable in `const` items.
    pub const fn hex(r: u8, g: u8, b: u8) -> Color {
        rgba_const(r, g, b, 1.0)
    }

    /// Color from 8-bit sRGB channels plus a `0.0..=1.0` alpha, usable in `const` items.
    pub const fn rgba_const(r: u8, g: u8, b: u8, a: f32) -> Color {
        Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
    }

    // Deep violet surfaces
    pub const PANEL_BG: Color = hex(0x12, 0x0E, 0x1D);
    pub const WINDOW_BG: Color = hex(0x18, 0x12, 0x29);
    pub const CARD_BG: Color = hex(0x1A, 0x14, 0x29);
    pub const CARD_ELEVATED: Color = hex(0x21, 0x19, 0x36);
    pub const SECTION_BG: Color = hex(0x14, 0x0F, 0x22);
    pub const INPUT_BG: Color = hex(0x0D, 0x0A, 0x16);
    pub const SUBTLE_LINE: Color = hex(0x3A, 0x2E, 0x5C);

    // Keyboard case & keycaps
    pub const CASE_BG: Color = hex(0x1B, 0x15, 0x2C);
    pub const CASE_BORDER: Color = hex(0x4D, 0x3C, 0x7A);
    pub const SKIRT: Color = hex(0x22, 0x1A, 0x38);
    pub const KEYCAP_FILL: Color = hex(0x31, 0x26, 0x50);
    pub const MOD_FILL: Color = hex(0x27, 0x1E, 0x40);
    pub const KEY_BORDER: Color = hex(0x55, 0x42, 0x84);
    pub const KEY_TOP_EDGE: Color = hex(0x6B, 0x55, 0xA0);
    pub const KEY_HOVER: Color = hex(0xB9, 0xA8, 0xE8);

    // Amethyst primary accent
    pub const AMETHYST: Color = hex(0x8B, 0x5C, 0xF6);
    pub const LAVENDER: Color = hex(0xA7, 0x8B, 0xFA);
    pub const ROYAL: Color = hex(0x7C, 0x3A, 0xED);
    pub const LILAC: Color = hex(0xC4, 0xB5, 0xFD);

    // Complementary / split-complementary accents
    pub const GOLD: Color = hex(0xFB, 0xBF, 0x24);
    pub const AMBER: Color = hex(0xF5, 0x9E, 0x0B);
    pub const EMERALD: Color = hex(0x34, 0xD3, 0x99);
    pub const CORAL: Color = hex(0xFB, 0x71, 0x85);

    // Text
    pub const CREAM: Color = hex(0xFA, 0xF5, 0xEE);
    pub const TEXT_BODY: Color = hex(0xE6, 0xDF, 0xF5);
    pub const TEXT_MUTED: Color = hex(0xB8, 0xAE, 0xD0);

    /// Linear blend from `a` (`t = 0`) to `b` (`t = 1`), alpha included.
    pub fn mix_color(a: Color, b: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        Color::from_rgba(
            lerp(a.r, b.r),
            lerp(a.g, b.g),
            lerp(a.b, b.b),
            lerp(a.a, b.a),
        )
    }

    /// `c` with its alpha replaced by `alpha`.
    pub fn with_alpha(c: Color, alpha: f32) -> Color {
        Color {
            a: alpha.clamp(0.0, 1.0),
            ..c
        }
    }
}

use palette::*;

/// Distance the pointer must travel with the button held before a press becomes a drag.
const DRAG_THRESHOLD_PX: f32 = 6.0;
/// Largest key unit the board grows to when the canvas has room to spare.
const MAX_UNIT_PX: f32 = 56.0;

static DASH_PATTERN: [f32; 2] = [5.0, 3.0];

// ---------------------------------------------------------------------------
// Events, state and overlay queries
// ---------------------------------------------------------------------------

/// Messages produced by [`KeyboardCanvasProgram`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyboardCanvasEvent {
    /// A key was clicked (pressed and released without dragging).
    SelectKey(u16),
    /// The pointer moved onto another key, or off every key (`None`).
    HoverKey(Option<u16>),
    /// A key was dragged and dropped onto a different key.
    SwapKeys { src_vk: u16, dst_vk: u16 },
}

/// Per-widget interaction state kept by the canvas between events.
#[derive(Debug, Default)]
pub struct KeyboardCanvasState {
    pub hovered_vk: Option<u16>,
    /// Key under the pointer when the left button went down; the drag source once dragging.
    pub pressed_vk: Option<u16>,
    /// Canvas-local position of that press.
    pub press_pos: Option<Point>,
    /// Canvas-local pointer position, kept while the pointer is over the window.
    pub cursor_pos: Option<Point>,
    pub is_dragging: bool,
}

impl KeyboardCanvasState {
    /// Source key of the drag in progress, if any.
    pub fn drag_source_vk(&self) -> Option<u16> {
        if self.is_dragging {
            self.pressed_vk
        } else {
            None
        }
    }
}

/// Badge and accent tint shown on one keycap for the layer being viewed.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyOverlay {
    pub badge: Option<String>,
    pub badge_color: Color,
    pub tint: Option<Color>,
}

impl KeyOverlay {
    fn none() -> Self {
        Self {
            badge: None,
            badge_color: TEXT_MUTED,
            tint: None,
        }
    }

    fn accent(badge: String, color: Color) -> Self {
        Self {
            badge: Some(badge),
            badge_color: color,
            tint: Some(color),
        }
    }
}

/// Everything a key does across layers, for hover tooltips and detail strips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyOverlaySummary {
    pub vk: u16,
    /// Legend of the physical key under the configured layout.
    pub key_name: String,
    /// Base-layer remap, if the key is remapped.
    pub base: Option<String>,
    /// Fn-layer binding, or `"FN KEY"` for the key that activates the layer.
    pub fn_layer: Option<String>,
    /// Character the active language pack types on this key.
    pub language: Option<String>,
    /// Whether this key activates the Fn layer (CapsLock trigger or hardware Fn).
    pub is_fn_key: bool,
}

/// Virtual-Key code that activates the Fn layer, treating an unset trigger as CapsLock.
pub fn fn_trigger_vk(config: &BindrConfig) -> u16 {
    match config.capslock_fn.trigger_vk {
        0 => VK_CAPITAL,
        vk => vk,
    }
}

/// Whether `vk` acts as an Fn key: the configured trigger or a hardware Fn key.
pub fn is_fn_key(config: &BindrConfig, vk: u16) -> bool {
    vk == fn_trigger_vk(config) || (config.capslock_fn.has_hardware_fn && vk == VK_HARDWARE_FN)
}

/// Badge and tint for `vk` on `layer_view`. `active_pack` is only consulted in
/// [`LayerView::LanguagePreview`]; its custom overrides come from `config`.
pub fn compute_key_overlay(
    config: &BindrConfig,
    layer_view: LayerView,
    vk: u16,
    fn_held_now: bool,
    active_pack: Option<&LanguagePack>,
) -> KeyOverlay {
    let fn_cfg = &config.capslock_fn;
    let trigger_vk = fn_trigger_vk(config);
    let is_hardware_fn_cap = fn_cfg.has_hardware_fn && vk == VK_HARDWARE_FN;
    let is_fn = vk == trigger_vk || is_hardware_fn_cap;

    match layer_view {
        LayerView::Base => {
            if let Some(action) = config.base_remaps.get(&vk) {
                let color = if matches!(action, RemapAction::Media(_)) {
                    EMERALD
                } else {
                    LAVENDER
                };
                KeyOverlay::accent(action.short_summary(), color)
            } else if is_fn && (fn_cfg.enabled || is_hardware_fn_cap) {
                let label = if fn_cfg.enabled && vk == trigger_vk {
                    "FN HOLD"
                } else {
                    "FN KEY"
                };
                let color = if fn_held_now { GOLD } else { AMBER };
                KeyOverlay::accent(label.to_string(), color)
            } else {
                KeyOverlay::none()
            }
        }
        LayerView::FnCapsLock => {
            if is_fn {
                KeyOverlay::accent("FN KEY".to_string(), GOLD)
            } else if let Some(action) = fn_cfg.layer_binds.get(&vk) {
                let color = if matches!(action, RemapAction::Media(_)) {
                    EMERALD
                } else {
                    AMBER
                };
                KeyOverlay::accent(action.short_summary(), color)
            } else {
                KeyOverlay::none()
            }
        }
        LayerView::LanguagePreview => active_pack
            .and_then(|pack| {
                let custom = config.custom_language_overrides.get(&pack.id);
                lookup_language_output(pack, custom, vk, false)
            })
            .map(|out| KeyOverlay::accent(out, LILAC))
            .unwrap_or_else(KeyOverlay::none),
    }
}

/// Base, Fn and language details of `vk` for a hover tooltip.
pub fn key_overlay_summary(
    config: &BindrConfig,
    vk: u16,
    active_lang_id: &str,
) -> KeyOverlaySummary {
    let is_fn = is_fn_key(config, vk);
    let fn_layer = if is_fn {
        Some("FN KEY".to_string())
    } else {
        config
            .capslock_fn
            .layer_binds
            .get(&vk)
            .map(RemapAction::short_summary)
    };
    let language = find_language_pack(active_lang_id).and_then(|pack| {
        let custom = config.custom_language_overrides.get(&pack.id);
        lookup_language_output(&pack, custom, vk, false)
    });
    KeyOverlaySummary {
        vk,
        key_name: vk_friendly_name(vk, config.keyboard_layout),
        base: config.base_remaps.get(&vk).map(RemapAction::short_summary),
        fn_layer,
        language,
        is_fn_key: is_fn,
    }
}

// ---------------------------------------------------------------------------
// Keyboard program
// ---------------------------------------------------------------------------

/// Canvas program for the interactive keyboard. Build one per `view` call; the
/// keycap geometry it holds is reused by every `update` and `draw`.
#[derive(Debug, Clone)]
pub struct KeyboardCanvasProgram<'a> {
    pub config: &'a BindrConfig,
    /// Keys physically held right now (lit and pressed down in Regular mode).
    pub held_keys: &'a HashSet<u16>,
    pub layer_view: LayerView,
    pub selected_vk: u16,
    pub fn_held_now: bool,
    pub active_lang_id: &'a str,
    pub keycaps: Vec<KeyCapDef>,
    /// Board width in key units.
    pub board_w: f32,
    /// Board height in key units.
    pub board_h: f32,
}

/// Pixel placement of the board inside the canvas bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BoardMetrics {
    /// Keyboard case, canvas-local.
    case_rect: Rectangle,
    /// Top-left of key unit `(0, 0)`, canvas-local.
    origin: Point,
    unit_px: f32,
    gap: f32,
}

impl<'a> KeyboardCanvasProgram<'a> {
    /// Builds the keycap geometry for the configured size, layout and Fn key.
    pub fn new(
        config: &'a BindrConfig,
        held_keys: &'a HashSet<u16>,
        layer_view: LayerView,
        selected_vk: u16,
        fn_held_now: bool,
        active_lang_id: &'a str,
    ) -> Self {
        let (keycaps, board_w, board_h) = build_keyboard_layout_with_fn(
            config.keyboard_size,
            config.keyboard_layout,
            config.capslock_fn.has_hardware_fn,
            config.capslock_fn.trigger_vk,
        );
        Self {
            config,
            held_keys,
            layer_view,
            selected_vk,
            fn_held_now,
            active_lang_id,
            keycaps,
            board_w,
            board_h,
        }
    }

    fn is_rich(&self) -> bool {
        self.config.ui_mode == UiMode::RichNative
    }

    fn case_padding(&self) -> f32 {
        if self.is_rich() {
            14.0
        } else {
            8.0
        }
    }

    /// Canvas size that shows the board at a comfortable key unit for
    /// `available_width`. Use it to size the canvas widget.
    pub fn preferred_size(&self, available_width: f32) -> Size {
        let pad = self.case_padding();
        let board_w = self.board_w.max(1.0);
        let unit = ((available_width.max(320.0) - pad * 2.0) / board_w).clamp(22.0, 50.0);
        Size::new(
            board_w * unit + pad * 2.0,
            self.board_h.max(1.0) * unit + pad * 2.0,
        )
    }

    /// Largest key unit that fits `size`, with the case centered in it.
    fn metrics(&self, size: Size) -> BoardMetrics {
        let pad = self.case_padding();
        let board_w = self.board_w.max(1.0);
        let board_h = self.board_h.max(1.0);
        let unit_px = ((size.width - pad * 2.0) / board_w)
            .min((size.height - pad * 2.0) / board_h)
            .clamp(1.0, MAX_UNIT_PX);
        let case_size = Size::new(board_w * unit_px + pad * 2.0, board_h * unit_px + pad * 2.0);
        let case_pos = Point::new(
            ((size.width - case_size.width) * 0.5).max(0.0),
            ((size.height - case_size.height) * 0.5).max(0.0),
        );
        BoardMetrics {
            case_rect: Rectangle::new(case_pos, case_size),
            origin: Point::new(case_pos.x + pad, case_pos.y + pad),
            unit_px,
            gap: (unit_px * 0.08).clamp(2.0, 4.0),
        }
    }

    /// Key whose outline contains the canvas-local `point`.
    fn hit_test(&self, metrics: &BoardMetrics, point: Point) -> Option<u16> {
        self.keycaps
            .iter()
            .find(|cap| cap_shape(cap, metrics).contains(point))
            .map(|cap| cap.vk)
    }

    fn cap_by_vk(&self, vk: u16) -> Option<&KeyCapDef> {
        self.keycaps.iter().find(|cap| cap.vk == vk)
    }

    /// Short legend used in the drag badge.
    fn short_name(&self, vk: u16) -> String {
        self.cap_by_vk(vk)
            .map(|cap| cap.primary_label.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| vk_friendly_name(vk, self.config.keyboard_layout))
    }

    fn draw_board(&self, frame: &mut Frame, state: &KeyboardCanvasState, metrics: &BoardMetrics) {
        let rich = self.is_rich();
        draw_chassis(frame, metrics.case_rect, rich);

        let active_pack = match self.layer_view {
            LayerView::LanguagePreview => find_language_pack(self.active_lang_id),
            _ => None,
        };
        let drag_src = state.drag_source_vk();

        for cap in &self.keycaps {
            let overlay = compute_key_overlay(
                self.config,
                self.layer_view,
                cap.vk,
                self.fn_held_now,
                active_pack.as_ref(),
            );
            let hovered = state.hovered_vk == Some(cap.vk);
            let interaction = KeyInteraction {
                selected: self.selected_vk == cap.vk,
                hovered,
                held: self.held_keys.contains(&cap.vk),
                drag_source: drag_src == Some(cap.vk),
                drop_target: drag_src.is_some_and(|src| src != cap.vk) && hovered,
            };
            let legends = Legends {
                primary: &cap.primary_label,
                shift: cap.shift_label.as_deref(),
                badge: overlay.badge.as_deref().map(|b| (b, overlay.badge_color)),
            };
            draw_keycap(
                frame,
                cap_shape(cap, metrics),
                KeyStyle {
                    rich,
                    unit_px: metrics.unit_px,
                    base_fill: base_fill_for(cap.vk, overlay.tint, rich),
                    tint: overlay.tint,
                    interaction,
                    legend_color: None,
                },
                &legends,
            );
        }

        if let (Some(src), Some(cursor)) = (drag_src, state.cursor_pos) {
            let src_name = self.short_name(src);
            let label = match state.hovered_vk {
                Some(dst) if dst != src => format!("Swap {src_name} → {}", self.short_name(dst)),
                _ => format!("Drag {src_name} onto target key"),
            };
            draw_drag_badge(frame, cursor, &label, rich);
        }
    }
}

impl canvas::Program<KeyboardCanvasEvent> for KeyboardCanvasProgram<'_> {
    type State = KeyboardCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (Status, Option<KeyboardCanvasEvent>) {
        let Event::Mouse(mouse_event) = event else {
            return (Status::Ignored, None);
        };
        let metrics = self.metrics(bounds.size());
        let local_hit = |cursor: mouse::Cursor| {
            cursor
                .position_in(bounds)
                .and_then(|p| self.hit_test(&metrics, p))
        };

        match mouse_event {
            mouse::Event::CursorMoved { .. } => {
                let position = cursor.position_from(bounds.position());
                state.cursor_pos = position;

                let mut drag_changed = false;
                if let (Some(_), Some(press), Some(pos), false) = (
                    state.pressed_vk,
                    state.press_pos,
                    position,
                    state.is_dragging,
                ) {
                    if press.distance(pos) > DRAG_THRESHOLD_PX {
                        state.is_dragging = true;
                        drag_changed = true;
                    }
                }

                let new_hover = local_hit(cursor);
                if new_hover != state.hovered_vk {
                    state.hovered_vk = new_hover;
                    (
                        Status::Captured,
                        Some(KeyboardCanvasEvent::HoverKey(new_hover)),
                    )
                } else if state.is_dragging || drag_changed {
                    // The drag ghost follows the pointer.
                    (Status::Captured, None)
                } else {
                    (Status::Ignored, None)
                }
            }
            mouse::Event::ButtonPressed(mouse::Button::Left) => match local_hit(cursor) {
                Some(vk) => {
                    state.pressed_vk = Some(vk);
                    state.press_pos = cursor.position_in(bounds);
                    state.is_dragging = false;
                    (Status::Captured, None)
                }
                None => (Status::Ignored, None),
            },
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                let Some(src_vk) = state.pressed_vk.take() else {
                    return (Status::Ignored, None);
                };
                state.press_pos = None;
                let was_dragging = std::mem::take(&mut state.is_dragging);
                let message = match local_hit(cursor) {
                    Some(dst_vk) if was_dragging && dst_vk != src_vk => {
                        KeyboardCanvasEvent::SwapKeys { src_vk, dst_vk }
                    }
                    // A drag released outside the board cancels.
                    None if was_dragging => return (Status::Captured, None),
                    _ => KeyboardCanvasEvent::SelectKey(src_vk),
                };
                (Status::Captured, Some(message))
            }
            mouse::Event::CursorLeft => {
                state.cursor_pos = None;
                match state.hovered_vk.take() {
                    Some(_) => (Status::Captured, Some(KeyboardCanvasEvent::HoverKey(None))),
                    None => (Status::Ignored, None),
                }
            }
            _ => (Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let metrics = self.metrics(bounds.size());
        self.draw_board(&mut frame, state, &metrics);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.is_dragging {
            return mouse::Interaction::Grabbing;
        }
        let metrics = self.metrics(bounds.size());
        let over_key = cursor
            .position_in(bounds)
            .and_then(|p| self.hit_test(&metrics, p))
            .is_some();
        if over_key {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Idle
        }
    }
}

// ---------------------------------------------------------------------------
// Onboarding design preview
// ---------------------------------------------------------------------------

/// Five-key miniature keyboard shown on the Minimal / Regular design cards.
#[derive(Debug, Clone, Copy)]
pub struct MiniDesignPreviewProgram {
    pub mode: UiMode,
}

impl MiniDesignPreviewProgram {
    pub fn new(mode: UiMode) -> Self {
        Self { mode }
    }

    fn draw_cluster(&self, frame: &mut Frame, size: Size) {
        let rich = self.mode == UiMode::RichNative;
        // Cluster is 4u x 2u: [Esc][Q][W][E] over [Caps / FN][Space].
        const COLS: f32 = 4.0;
        const ROWS: f32 = 2.0;
        let margin = if rich { 12.0 } else { 6.0 };
        let pad = if rich { 10.0 } else { 7.0 };
        let unit_px = ((size.width - (margin + pad) * 2.0) / COLS)
            .min((size.height - (margin + pad) * 2.0) / ROWS)
            .max(4.0);
        let case_size = Size::new(COLS * unit_px + pad * 2.0, ROWS * unit_px + pad * 2.0);
        let case_rect = Rectangle::new(
            Point::new(
                ((size.width - case_size.width) * 0.5).max(0.0),
                ((size.height - case_size.height) * 0.5).max(0.0),
            ),
            case_size,
        );
        let metrics = BoardMetrics {
            case_rect,
            origin: Point::new(case_rect.x + pad, case_rect.y + pad),
            unit_px,
            gap: (unit_px * 0.08).clamp(2.0, 4.0),
        };

        if rich {
            // Soft amethyst halo behind the chassis.
            for (i, alpha) in [0.05_f32, 0.07, 0.09, 0.12].iter().enumerate() {
                let spread = (4 - i) as f32 * 2.5;
                let halo = expand(case_rect, spread);
                frame.fill(
                    &rounded_rect_path(halo, 12.0 + spread),
                    with_alpha(AMETHYST, *alpha),
                );
            }
        }
        draw_chassis(frame, case_rect, rich);

        let fn_gold = mix_color(AMBER, GOLD, 0.45);
        // Fn-layer badges on W and the FN cap; Regular also shows E's media binding.
        let (w_badge, e_badge, fn_badge) = if rich {
            (("↑", GOLD), Some(("Play", EMERALD)), ("FN", INPUT_BG))
        } else {
            (("↑", AMBER), None, ("FN", AMBER))
        };
        let keys = [
            PreviewKey::new(VK_ESCAPE, 0.0, 0.0, 1.0, "Esc", None),
            PreviewKey::new(u16::from(b'Q'), 1.0, 0.0, 1.0, "Q", None),
            PreviewKey::new(u16::from(b'W'), 2.0, 0.0, 1.0, "W", Some(w_badge)),
            PreviewKey::new(u16::from(b'E'), 3.0, 0.0, 1.0, "E", e_badge),
            PreviewKey::new(VK_CAPITAL, 0.0, 1.0, 1.75, "Caps", Some(fn_badge)),
            PreviewKey::new(0x20, 1.75, 1.0, 2.25, "", None),
        ];

        for PreviewKey {
            vk,
            x,
            y,
            w,
            label,
            badge,
        } in keys
        {
            let cap = KeyCapDef {
                vk,
                x,
                y,
                w,
                h: 1.0,
                is_iso_enter: false,
                primary_label: label.to_string(),
                shift_label: None,
            };
            let is_fn = vk == VK_CAPITAL;
            let (base_fill, tint) = match (is_fn, rich) {
                (true, true) => (fn_gold, Some(GOLD)),
                (true, false) => (MOD_FILL, Some(AMBER)),
                (false, true) if vk == u16::from(b'E') => {
                    (mix_color(KEYCAP_FILL, EMERALD, 0.18), Some(EMERALD))
                }
                _ => (base_fill_for(vk, None, rich), None),
            };
            let legends = Legends {
                primary: &cap.primary_label,
                shift: None,
                badge,
            };
            let style = KeyStyle {
                rich,
                unit_px,
                base_fill,
                tint,
                interaction: KeyInteraction::default(),
                // Dark legends read best on the golden cap.
                legend_color: (is_fn && rich).then_some(INPUT_BG),
            };
            draw_keycap(frame, cap_shape(&cap, &metrics), style, &legends);
        }
    }
}

/// One keycap of the design preview cluster, positioned in key units.
struct PreviewKey {
    vk: u16,
    x: f32,
    y: f32,
    w: f32,
    label: &'static str,
    badge: Option<(&'static str, Color)>,
}

impl PreviewKey {
    const fn new(
        vk: u16,
        x: f32,
        y: f32,
        w: f32,
        label: &'static str,
        badge: Option<(&'static str, Color)>,
    ) -> Self {
        Self {
            vk,
            x,
            y,
            w,
            label,
            badge,
        }
    }
}

impl<M> canvas::Program<M> for MiniDesignPreviewProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.draw_cluster(&mut frame, bounds.size());
        vec![frame.into_geometry()]
    }
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

/// Outline of the two-row ISO Enter: a full-width top wing over a narrower
/// bottom wing that shares the right edge.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LShape {
    x0: f32,
    x1: f32,
    y0: f32,
    /// Bottom edge of the top wing, where the bottom wing begins.
    ymid: f32,
    /// Left edge of the bottom wing.
    bx: f32,
    y1: f32,
}

impl LShape {
    fn top_wing(&self) -> Rectangle {
        Rectangle::new(
            Point::new(self.x0, self.y0),
            Size::new(self.x1 - self.x0, self.ymid - self.y0),
        )
    }

    fn bottom_wing(&self) -> Rectangle {
        Rectangle::new(
            Point::new(self.bx, self.ymid),
            Size::new(self.x1 - self.bx, self.y1 - self.ymid),
        )
    }

    /// Shrinks every edge inward; the inner corner moves right and up.
    fn inset(self, dx: f32, dy: f32) -> Self {
        Self {
            x0: self.x0 + dx,
            x1: self.x1 - dx,
            y0: self.y0 + dy,
            ymid: self.ymid - dy,
            bx: self.bx + dx,
            y1: self.y1 - dy,
        }
    }

    fn translate(self, v: Vector) -> Self {
        Self {
            x0: self.x0 + v.x,
            x1: self.x1 + v.x,
            y0: self.y0 + v.y,
            ymid: self.ymid + v.y,
            bx: self.bx + v.x,
            y1: self.y1 + v.y,
        }
    }

    /// Single closed outline with every corner (the inner one included) rounded.
    fn path(&self, radius: f32) -> Path {
        let shortest = [
            self.x1 - self.x0,
            self.ymid - self.y0,
            self.x1 - self.bx,
            self.y1 - self.ymid,
            self.bx - self.x0,
        ]
        .into_iter()
        .fold(f32::INFINITY, f32::min);
        let r = radius.min(shortest * 0.5).max(0.0);
        let Self {
            x0,
            x1,
            y0,
            ymid,
            bx,
            y1,
        } = *self;
        Path::new(|b| {
            b.move_to(Point::new((x0 + x1) * 0.5, y0));
            b.arc_to(Point::new(x1, y0), Point::new(x1, y1), r);
            b.arc_to(Point::new(x1, y1), Point::new(bx, y1), r);
            b.arc_to(Point::new(bx, y1), Point::new(bx, ymid), r);
            b.arc_to(Point::new(bx, ymid), Point::new(x0, ymid), r);
            b.arc_to(Point::new(x0, ymid), Point::new(x0, y0), r);
            b.arc_to(Point::new(x0, y0), Point::new(x1, y0), r);
            b.close();
        })
    }

    fn contains(&self, p: Point) -> bool {
        self.top_wing().contains(p) || self.bottom_wing().contains(p)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum CapShape {
    Rect(Rectangle),
    IsoEnter(LShape),
}

impl CapShape {
    fn path(&self, radius: f32) -> Path {
        match self {
            Self::Rect(r) => rounded_rect_path(*r, radius),
            Self::IsoEnter(l) => l.path(radius),
        }
    }

    fn inset(self, dx: f32, dy: f32) -> Self {
        match self {
            Self::Rect(r) => Self::Rect(shrink(r, dx, dy)),
            Self::IsoEnter(l) => Self::IsoEnter(l.inset(dx, dy)),
        }
    }

    fn translate(self, v: Vector) -> Self {
        match self {
            Self::Rect(r) => Self::Rect(r + v),
            Self::IsoEnter(l) => Self::IsoEnter(l.translate(v)),
        }
    }

    fn contains(&self, p: Point) -> bool {
        match self {
            Self::Rect(r) => r.contains(p),
            Self::IsoEnter(l) => l.contains(p),
        }
    }

    /// Area legends are laid out in; the top wing for ISO Enter.
    fn label_rect(&self) -> Rectangle {
        match self {
            Self::Rect(r) => *r,
            Self::IsoEnter(l) => l.top_wing(),
        }
    }
}

/// Canvas-local outline of `cap`, inset by half the key gap on every side.
fn cap_shape(cap: &KeyCapDef, m: &BoardMetrics) -> CapShape {
    let half_gap = m.gap * 0.5;
    let x0 = m.origin.x + cap.x * m.unit_px + half_gap;
    let x1 = m.origin.x + (cap.x + cap.w) * m.unit_px - half_gap;
    let y0 = m.origin.y + cap.y * m.unit_px + half_gap;
    let y1 = m.origin.y + (cap.y + cap.h) * m.unit_px - half_gap;
    if cap.is_iso_enter {
        CapShape::IsoEnter(LShape {
            x0,
            x1,
            y0,
            ymid: m.origin.y + (cap.y + 1.0) * m.unit_px - half_gap,
            bx: m.origin.x + (cap.x + 0.25) * m.unit_px + half_gap,
            y1,
        })
    } else {
        CapShape::Rect(Rectangle::new(
            Point::new(x0, y0),
            Size::new((x1 - x0).max(0.0), (y1 - y0).max(0.0)),
        ))
    }
}

fn rounded_rect_path(r: Rectangle, radius: f32) -> Path {
    let radius = radius.min(r.width * 0.5).min(r.height * 0.5).max(0.0);
    Path::rounded_rectangle(r.position(), r.size(), radius.into())
}

fn shrink(r: Rectangle, dx: f32, dy: f32) -> Rectangle {
    Rectangle::new(
        Point::new(r.x + dx, r.y + dy),
        Size::new(
            (r.width - dx * 2.0).max(0.0),
            (r.height - dy * 2.0).max(0.0),
        ),
    )
}

fn expand(r: Rectangle, d: f32) -> Rectangle {
    Rectangle::new(
        Point::new(r.x - d, r.y - d),
        Size::new(r.width + d * 2.0, r.height + d * 2.0),
    )
}

fn solid(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default().with_color(color).with_width(width)
}

fn dashed(color: Color, width: f32) -> Stroke<'static> {
    Stroke {
        line_dash: LineDash {
            segments: &DASH_PATTERN,
            offset: 0,
        },
        ..solid(color, width)
    }
}

// ---------------------------------------------------------------------------
// Painting
// ---------------------------------------------------------------------------

fn draw_chassis(frame: &mut Frame, case_rect: Rectangle, rich: bool) {
    if rich {
        // Faint outer glow, body, then an inner rim highlight.
        let glow = expand(case_rect, 2.0);
        frame.stroke(
            &rounded_rect_path(glow, 14.0),
            solid(with_alpha(AMETHYST, 0.18), 3.0),
        );
        let body = rounded_rect_path(case_rect, 12.0);
        frame.fill(&body, CASE_BG);
        frame.stroke(&body, solid(CASE_BORDER, 1.5));
        let rim = shrink(case_rect, 3.0, 3.0);
        frame.stroke(
            &rounded_rect_path(rim, 9.5),
            solid(with_alpha(KEY_TOP_EDGE, 0.22), 1.0),
        );
    } else {
        let body = rounded_rect_path(case_rect, 4.0);
        frame.fill(&body, CASE_BG);
        frame.stroke(&body, solid(CASE_BORDER, 1.0));
    }
}

/// Pointer and selection state of one keycap.
#[derive(Debug, Clone, Copy, Default)]
struct KeyInteraction {
    selected: bool,
    hovered: bool,
    held: bool,
    drag_source: bool,
    drop_target: bool,
}

struct KeyStyle {
    rich: bool,
    unit_px: f32,
    base_fill: Color,
    tint: Option<Color>,
    interaction: KeyInteraction,
    /// Replaces the cream / muted legend colors, for caps with a light fill.
    legend_color: Option<Color>,
}

struct Legends<'a> {
    primary: &'a str,
    shift: Option<&'a str>,
    badge: Option<(&'a str, Color)>,
}

fn is_modifier(vk: u16) -> bool {
    matches!(
        vk,
        VK_LCONTROL
            | VK_RCONTROL
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
            | VK_CAPITAL
            | VK_BACK
            | VK_TAB
            | VK_RETURN
            | VK_ESCAPE
            | VK_APPS
    )
}

fn base_fill_for(vk: u16, tint: Option<Color>, rich: bool) -> Color {
    match tint {
        Some(t) if rich => mix_color(KEYCAP_FILL, t, 0.22),
        Some(_) => MOD_FILL,
        None if is_modifier(vk) => MOD_FILL,
        None => KEYCAP_FILL,
    }
}

fn draw_keycap(frame: &mut Frame, shape: CapShape, style: KeyStyle, legends: &Legends<'_>) {
    let KeyStyle {
        rich,
        unit_px,
        base_fill,
        tint,
        interaction: ix,
        legend_color,
    } = style;

    let mut fill = if ix.held { ROYAL } else { base_fill };
    if ix.drop_target {
        fill = mix_color(fill, EMERALD, 0.18);
    }
    if ix.drag_source {
        fill = mix_color(fill, CASE_BG, 0.55);
    }

    let border = if ix.drop_target {
        solid(EMERALD, 2.2)
    } else if ix.drag_source {
        dashed(GOLD, 1.8)
    } else if ix.selected {
        solid(LAVENDER, 2.0)
    } else if ix.held {
        solid(LILAC, 1.8)
    } else if ix.hovered {
        solid(KEY_HOVER, 1.4)
    } else if let Some(t) = tint {
        solid(t, 1.2)
    } else {
        solid(KEY_BORDER, 1.0)
    };

    let label_rect = if rich {
        // Drop shadow, then halo for selection / drag states.
        frame.fill(
            &shape.translate(Vector::new(0.0, 2.0)).path(6.0),
            with_alpha(Color::BLACK, 0.35),
        );
        let halo = if ix.drop_target {
            Some(EMERALD)
        } else if ix.drag_source {
            Some(GOLD)
        } else if ix.selected {
            Some(AMETHYST)
        } else if ix.held {
            Some(ROYAL)
        } else {
            None
        };
        if let Some(h) = halo {
            frame.stroke(
                &shape.inset(-1.5, -1.5).path(7.5),
                solid(with_alpha(h, 0.4), 3.0),
            );
        }

        // Skirt and raised top face; the face sinks when the key is held.
        let skirt = shape.path(6.0);
        frame.fill(&skirt, SKIRT);
        frame.stroke(&skirt, border);

        let lift = if ix.held { 1.5 } else { -1.5 };
        let face = shape.inset(3.0, 2.5).translate(Vector::new(0.0, lift));
        let face_path = face.path(4.0);
        frame.fill(&face_path, fill);
        let edge = if ix.held { LILAC } else { KEY_TOP_EDGE };
        frame.stroke(&face_path, solid(edge, 0.8));
        // Specular sheen along the upper part of the face.
        let sheen_rect = shrink(face.label_rect(), 2.0, 0.0);
        let sheen = Rectangle {
            height: (sheen_rect.height * 0.32).max(0.0),
            y: sheen_rect.y + 1.0,
            ..sheen_rect
        };
        frame.fill(
            &rounded_rect_path(sheen, 3.0),
            with_alpha(Color::WHITE, 0.04),
        );
        face.label_rect()
    } else {
        let path = shape.path(2.0);
        frame.fill(&path, fill);
        frame.stroke(&path, border);
        shape.label_rect()
    };

    let dim = if ix.drag_source { 0.5 } else { 1.0 };
    let (text_color, muted) = match legend_color {
        Some(c) => (with_alpha(c, dim), with_alpha(c, 0.72 * dim)),
        None => (
            with_alpha(if ix.held { Color::WHITE } else { CREAM }, dim),
            with_alpha(TEXT_MUTED, dim),
        ),
    };
    draw_legends(
        frame, label_rect, legends, unit_px, text_color, muted, dim, rich,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_legends(
    frame: &mut Frame,
    rect: Rectangle,
    legends: &Legends<'_>,
    unit_px: f32,
    text_color: Color,
    muted: Color,
    dim: f32,
    rich: bool,
) {
    let font_main = (unit_px * 0.27).clamp(9.0, 14.0);
    let font_small = (unit_px * 0.21).clamp(7.5, 11.0);
    let inner_w = (rect.width - 8.0).max(4.0);
    let main_font = if rich {
        Font {
            weight: Weight::Semibold,
            ..Font::DEFAULT
        }
    } else {
        Font::DEFAULT
    };

    if let Some((badge, badge_color)) = legends.badge {
        // Dual legend: native label top-left, active remap / Fn / language glyph below.
        if !legends.primary.is_empty() {
            let (label, size) = fit_text(legends.primary, inner_w, font_small, 6.5);
            put_text(
                frame,
                label,
                Point::new(rect.x + 4.0, rect.y + 3.0),
                size,
                muted,
                Font::DEFAULT,
                (Horizontal::Left, Vertical::Top),
            );
        }
        let wanted = if badge.chars().count() <= 2 {
            (unit_px * 0.34).clamp(10.0, 17.0)
        } else {
            font_small
        };
        let (badge, size) = fit_text(badge, inner_w, wanted, 6.5);
        let anchor = if legends.primary.is_empty() {
            (
                Point::new(rect.center_x(), rect.center_y()),
                Vertical::Center,
            )
        } else {
            (
                Point::new(rect.center_x(), rect.y + rect.height - 3.5),
                Vertical::Bottom,
            )
        };
        put_text(
            frame,
            badge,
            anchor.0,
            size,
            with_alpha(badge_color, badge_color.a * dim),
            main_font,
            (Horizontal::Center, anchor.1),
        );
    } else if let Some(shift) = legends.shift {
        let (shift, size) = fit_text(shift, inner_w, font_small, 6.5);
        put_text(
            frame,
            shift,
            Point::new(rect.x + 4.0, rect.y + 3.0),
            size,
            muted,
            Font::DEFAULT,
            (Horizontal::Left, Vertical::Top),
        );
        let (primary, size) = fit_text(legends.primary, inner_w, font_main, 7.0);
        put_text(
            frame,
            primary,
            Point::new(rect.x + 4.0, rect.y + rect.height - 3.0),
            size,
            text_color,
            main_font,
            (Horizontal::Left, Vertical::Bottom),
        );
    } else if !legends.primary.is_empty() {
        let (primary, size) = fit_text(legends.primary, inner_w, font_main, 7.0);
        put_text(
            frame,
            primary,
            rect.center(),
            size,
            text_color,
            main_font,
            (Horizontal::Center, Vertical::Center),
        );
    }
}

fn draw_drag_badge(frame: &mut Frame, cursor: Point, label: &str, rich: bool) {
    let size = 12.0;
    let pad_x = 10.0;
    let height = 24.0;
    let width = estimate_text_width(label, size) + pad_x * 2.0;
    let bounds = frame.size();
    // Sit below-right of the pointer, flipping inward near the canvas edges.
    let mut x = cursor.x + 14.0;
    if x + width > bounds.width - 2.0 {
        x = cursor.x - 14.0 - width;
    }
    let mut y = cursor.y + 16.0;
    if y + height > bounds.height - 2.0 {
        y = cursor.y - 16.0 - height;
    }
    let pill = Rectangle::new(Point::new(x.max(2.0), y.max(2.0)), Size::new(width, height));
    let radius = if rich { height * 0.5 } else { 4.0 };
    if rich {
        frame.fill(
            &rounded_rect_path(pill + Vector::new(0.0, 2.0), radius),
            with_alpha(Color::BLACK, 0.35),
        );
    }
    let path = rounded_rect_path(pill, radius);
    frame.fill(&path, with_alpha(ROYAL, 0.86));
    frame.stroke(&path, solid(LILAC, 1.0));
    put_text(
        frame,
        label.to_string(),
        pill.center(),
        size,
        CREAM,
        Font::DEFAULT,
        (Horizontal::Center, Vertical::Center),
    );
}

fn put_text(
    frame: &mut Frame,
    content: String,
    position: Point,
    size: f32,
    color: Color,
    font: Font,
    (horizontal, vertical): (Horizontal, Vertical),
) {
    frame.fill_text(Text {
        content,
        position,
        color,
        size: Pixels(size),
        font,
        horizontal_alignment: horizontal,
        vertical_alignment: vertical,
        // Advanced shaping lays out Bengali, Arabic, Devanagari and other complex scripts.
        shaping: Shaping::Advanced,
        ..Text::default()
    });
}

/// Rough rendered width; wide scripts count as nearly a full em per character.
fn estimate_text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| match c {
            ' ' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | 'i' | 'l' | 'I' => 0.32,
            c if c.is_ascii_uppercase() || c.is_ascii_digit() => 0.64,
            c if c.is_ascii() => 0.56,
            _ => 0.9,
        })
        .sum::<f32>()
        * size
}

/// Shrinks the font toward `min_size` to fit `max_width`, then truncates with an ellipsis.
fn fit_text(text: &str, max_width: f32, size: f32, min_size: f32) -> (String, f32) {
    let width = estimate_text_width(text, size);
    if width <= max_width {
        return (text.to_string(), size);
    }
    let scaled = (size * max_width / width).max(min_size.min(size));
    if estimate_text_width(text, scaled) <= max_width {
        return (text.to_string(), scaled);
    }
    let mut out = String::new();
    for c in text.chars() {
        out.push(c);
        if estimate_text_width(&out, scaled) + scaled * 0.6 > max_width {
            out.pop();
            break;
        }
    }
    out.push('…');
    (out, scaled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{VK_A, VK_S};
    use crate::models::{KeyboardLayoutKind, KeyboardSize};
    use canvas::Program;

    fn bounds() -> Rectangle {
        Rectangle::new(Point::new(100.0, 50.0), Size::new(900.0, 340.0))
    }

    fn center_of(program: &KeyboardCanvasProgram<'_>, vk: u16) -> Point {
        let m = program.metrics(bounds().size());
        let cap = program.cap_by_vk(vk).expect("key exists");
        let r = cap_shape(cap, &m).label_rect();
        Point::new(bounds().x + r.center_x(), bounds().y + r.center_y())
    }

    fn send(
        program: &KeyboardCanvasProgram<'_>,
        state: &mut KeyboardCanvasState,
        event: mouse::Event,
        at: Point,
    ) -> (Status, Option<KeyboardCanvasEvent>) {
        program.update(
            state,
            Event::Mouse(event),
            bounds(),
            mouse::Cursor::Available(at),
        )
    }

    #[test]
    fn click_selects_and_drag_swaps() {
        let config = BindrConfig::default();
        let held = HashSet::new();
        let program = KeyboardCanvasProgram::new(&config, &held, LayerView::Base, 0, false, "bn");
        let mut state = KeyboardCanvasState::default();
        let a = center_of(&program, VK_A);
        let s = center_of(&program, VK_S);

        let moved = send(
            &program,
            &mut state,
            mouse::Event::CursorMoved { position: a },
            a,
        );
        assert_eq!(moved.1, Some(KeyboardCanvasEvent::HoverKey(Some(VK_A))));
        send(
            &program,
            &mut state,
            mouse::Event::ButtonPressed(mouse::Button::Left),
            a,
        );
        let click = send(
            &program,
            &mut state,
            mouse::Event::ButtonReleased(mouse::Button::Left),
            a,
        );
        assert_eq!(
            click,
            (Status::Captured, Some(KeyboardCanvasEvent::SelectKey(VK_A)))
        );

        send(
            &program,
            &mut state,
            mouse::Event::ButtonPressed(mouse::Button::Left),
            a,
        );
        send(
            &program,
            &mut state,
            mouse::Event::CursorMoved { position: s },
            s,
        );
        assert!(state.is_dragging);
        assert_eq!(state.drag_source_vk(), Some(VK_A));
        assert_eq!(
            program.mouse_interaction(&state, bounds(), mouse::Cursor::Available(s)),
            mouse::Interaction::Grabbing
        );
        let drop = send(
            &program,
            &mut state,
            mouse::Event::ButtonReleased(mouse::Button::Left),
            s,
        );
        assert_eq!(
            drop.1,
            Some(KeyboardCanvasEvent::SwapKeys {
                src_vk: VK_A,
                dst_vk: VK_S
            })
        );
        assert!(!state.is_dragging && state.pressed_vk.is_none());
    }

    #[test]
    fn small_jitter_is_still_a_click() {
        let config = BindrConfig::default();
        let held = HashSet::new();
        let program = KeyboardCanvasProgram::new(&config, &held, LayerView::Base, 0, false, "bn");
        let mut state = KeyboardCanvasState::default();
        let a = center_of(&program, VK_A);
        let nudged = Point::new(a.x + 3.0, a.y + 2.0);
        send(
            &program,
            &mut state,
            mouse::Event::ButtonPressed(mouse::Button::Left),
            a,
        );
        send(
            &program,
            &mut state,
            mouse::Event::CursorMoved { position: nudged },
            nudged,
        );
        assert!(!state.is_dragging);
        let up = send(
            &program,
            &mut state,
            mouse::Event::ButtonReleased(mouse::Button::Left),
            nudged,
        );
        assert_eq!(up.1, Some(KeyboardCanvasEvent::SelectKey(VK_A)));
    }

    #[test]
    fn leaving_clears_hover() {
        let config = BindrConfig::default();
        let held = HashSet::new();
        let program = KeyboardCanvasProgram::new(&config, &held, LayerView::Base, 0, false, "bn");
        let mut state = KeyboardCanvasState::default();
        let a = center_of(&program, VK_A);
        send(
            &program,
            &mut state,
            mouse::Event::CursorMoved { position: a },
            a,
        );
        let left = program.update(
            &mut state,
            Event::Mouse(mouse::Event::CursorLeft),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(left.1, Some(KeyboardCanvasEvent::HoverKey(None)));
        assert_eq!(state.hovered_vk, None);
    }

    #[test]
    fn iso_enter_hit_test_follows_the_l_shape() {
        let config = BindrConfig {
            keyboard_size: KeyboardSize::Size60,
            keyboard_layout: KeyboardLayoutKind::QwertyIso,
            ..BindrConfig::default()
        };
        let held = HashSet::new();
        let program = KeyboardCanvasProgram::new(&config, &held, LayerView::Base, 0, false, "bn");
        let m = program.metrics(bounds().size());
        let cap = program.cap_by_vk(VK_RETURN).expect("ISO enter");
        assert!(cap.is_iso_enter);
        let u = m.unit_px;
        let at = |dx: f32, dy: f32| {
            Point::new(m.origin.x + (cap.x + dx) * u, m.origin.y + (cap.y + dy) * u)
        };
        assert_eq!(program.hit_test(&m, at(0.1, 0.5)), Some(VK_RETURN)); // top wing, left part
        assert_eq!(program.hit_test(&m, at(1.0, 1.5)), Some(VK_RETURN)); // bottom wing
        assert_ne!(program.hit_test(&m, at(0.1, 1.5)), Some(VK_RETURN)); // notch under the top wing
    }

    #[test]
    fn board_is_centered_and_fits() {
        let config = BindrConfig::default();
        let held = HashSet::new();
        let program = KeyboardCanvasProgram::new(&config, &held, LayerView::Base, 0, false, "bn");
        let size = Size::new(1200.0, 300.0);
        let m = program.metrics(size);
        assert!(m.case_rect.x >= 0.0 && m.case_rect.y >= 0.0);
        assert!(m.case_rect.x + m.case_rect.width <= size.width + 0.01);
        assert!(m.case_rect.y + m.case_rect.height <= size.height + 0.01);
        let left = m.case_rect.x;
        let right = size.width - (m.case_rect.x + m.case_rect.width);
        assert!((left - right).abs() < 0.01);
    }

    #[test]
    fn overlay_reports_each_layer() {
        let mut config = BindrConfig::default();
        config.base_remaps.insert(VK_A, RemapAction::Key(VK_S));
        let summary = key_overlay_summary(&config, VK_A, "bn");
        assert_eq!(
            summary.base.as_deref(),
            Some(RemapAction::Key(VK_S).short_summary().as_str())
        );
        assert!(summary.fn_layer.is_some()); // A is Left in the default Fn preset
        assert!(summary.language.is_some());
        assert!(key_overlay_summary(&config, VK_CAPITAL, "bn").is_fn_key);

        let fn_overlay =
            compute_key_overlay(&config, LayerView::FnCapsLock, VK_CAPITAL, false, None);
        assert_eq!(fn_overlay.badge.as_deref(), Some("FN KEY"));
    }

    #[test]
    fn fit_text_truncates_long_labels() {
        let (text, size) = fit_text("Play/Pause and more", 30.0, 11.0, 6.5);
        assert!(text.ends_with('…'));
        assert!(size >= 6.5);
        let (short, same) = fit_text("A", 30.0, 12.0, 6.5);
        assert_eq!((short.as_str(), same), ("A", 12.0));
    }
}
