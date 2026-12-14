use crate::models::{format_vk_short, KeyboardLayoutKind, KeyboardSize};

// Win32 Virtual-Key constants used across layout, hook, and UI.
pub const VK_BACK: u16 = 0x08;
pub const VK_TAB: u16 = 0x09;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_PAUSE: u16 = 0x13;
pub const VK_CAPITAL: u16 = 0x14;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_SPACE: u16 = 0x20;
pub const VK_PRIOR: u16 = 0x21; // Page Up
pub const VK_NEXT: u16 = 0x22; // Page Down
pub const VK_END: u16 = 0x23;
pub const VK_HOME: u16 = 0x24;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_SNAPSHOT: u16 = 0x2C; // Print Screen
pub const VK_INSERT: u16 = 0x2D;
pub const VK_DELETE: u16 = 0x2E;

pub const VK_0: u16 = 0x30;
pub const VK_1: u16 = 0x31;
pub const VK_2: u16 = 0x32;
pub const VK_3: u16 = 0x33;
pub const VK_4: u16 = 0x34;
pub const VK_5: u16 = 0x35;
pub const VK_6: u16 = 0x36;
pub const VK_7: u16 = 0x37;
pub const VK_8: u16 = 0x38;
pub const VK_9: u16 = 0x39;

pub const VK_A: u16 = 0x41;
pub const VK_B: u16 = 0x42;
pub const VK_C: u16 = 0x43;
pub const VK_D: u16 = 0x44;
pub const VK_E: u16 = 0x45;
pub const VK_F: u16 = 0x46;
pub const VK_G: u16 = 0x47;
pub const VK_H: u16 = 0x48;
pub const VK_I: u16 = 0x49;
pub const VK_J: u16 = 0x4A;
pub const VK_K: u16 = 0x4B;
pub const VK_L: u16 = 0x4C;
pub const VK_M: u16 = 0x4D;
pub const VK_N: u16 = 0x4E;
pub const VK_O: u16 = 0x4F;
pub const VK_P: u16 = 0x50;
pub const VK_Q: u16 = 0x51;
pub const VK_R: u16 = 0x52;
pub const VK_S: u16 = 0x53;
pub const VK_T: u16 = 0x54;
pub const VK_U: u16 = 0x55;
pub const VK_V: u16 = 0x56;
pub const VK_W: u16 = 0x57;
pub const VK_X: u16 = 0x58;
pub const VK_Y: u16 = 0x59;
pub const VK_Z: u16 = 0x5A;

pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;
pub const VK_APPS: u16 = 0x5D; // Menu

pub const VK_NUMPAD0: u16 = 0x60;
pub const VK_NUMPAD1: u16 = 0x61;
pub const VK_NUMPAD2: u16 = 0x62;
pub const VK_NUMPAD3: u16 = 0x63;
pub const VK_NUMPAD4: u16 = 0x64;
pub const VK_NUMPAD5: u16 = 0x65;
pub const VK_NUMPAD6: u16 = 0x66;
pub const VK_NUMPAD7: u16 = 0x67;
pub const VK_NUMPAD8: u16 = 0x68;
pub const VK_NUMPAD9: u16 = 0x69;
pub const VK_MULTIPLY: u16 = 0x6A;
pub const VK_ADD: u16 = 0x6B;
pub const VK_SUBTRACT: u16 = 0x6D;
pub const VK_DECIMAL: u16 = 0x6E;
pub const VK_DIVIDE: u16 = 0x6F;

pub const VK_F1: u16 = 0x70;
pub const VK_F2: u16 = 0x71;
pub const VK_F3: u16 = 0x72;
pub const VK_F4: u16 = 0x73;
pub const VK_F5: u16 = 0x74;
pub const VK_F6: u16 = 0x75;
pub const VK_F7: u16 = 0x76;
pub const VK_F8: u16 = 0x77;
pub const VK_F9: u16 = 0x78;
pub const VK_F10: u16 = 0x79;
pub const VK_F11: u16 = 0x7A;
pub const VK_F12: u16 = 0x7B;

pub const VK_NUMLOCK: u16 = 0x90;
pub const VK_SCROLL: u16 = 0x91;

pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RSHIFT: u16 = 0xA1;
pub const VK_LCONTROL: u16 = 0xA2;
pub const VK_RCONTROL: u16 = 0xA3;
pub const VK_LMENU: u16 = 0xA4;
pub const VK_RMENU: u16 = 0xA5;

pub const VK_OEM_1: u16 = 0xBA; // ;:
pub const VK_OEM_PLUS: u16 = 0xBB; // =+
pub const VK_OEM_COMMA: u16 = 0xBC; // ,<
pub const VK_OEM_MINUS: u16 = 0xBD; // -_
pub const VK_OEM_PERIOD: u16 = 0xBE; // .>
pub const VK_OEM_2: u16 = 0xBF; // /?
pub const VK_OEM_3: u16 = 0xC0; // `~
pub const VK_OEM_4: u16 = 0xDB; // [{
pub const VK_OEM_5: u16 = 0xDC; // \|
pub const VK_OEM_6: u16 = 0xDD; // ]}
pub const VK_OEM_7: u16 = 0xDE; // '"
pub const VK_OEM_102: u16 = 0xE2; // ISO extra key next to Left Shift
pub const VK_HARDWARE_FN: u16 = 0xFF; // Keyboard Fn key, where the firmware reports it

/// Visual and positional definition of a single keycap on the on-screen keyboard.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyCapDef {
    pub vk: u16,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub is_iso_enter: bool,
    pub primary_label: String,
    pub shift_label: Option<String>,
}

/// All commonly bindable target keys shown in UI dropdown selectors.
pub fn selectable_vks() -> Vec<(u16, &'static str)> {
    vec![
        (VK_ESCAPE, "Escape (Esc)"),
        (VK_CAPITAL, "CapsLock"),
        (VK_TAB, "Tab"),
        (VK_RETURN, "Enter"),
        (VK_BACK, "Backspace"),
        (VK_SPACE, "Spacebar"),
        (VK_DELETE, "Delete"),
        (VK_INSERT, "Insert"),
        (VK_HOME, "Home"),
        (VK_END, "End"),
        (VK_PRIOR, "Page Up"),
        (VK_NEXT, "Page Down"),
        (VK_UP, "Arrow Up"),
        (VK_DOWN, "Arrow Down"),
        (VK_LEFT, "Arrow Left"),
        (VK_RIGHT, "Arrow Right"),
        (VK_LCONTROL, "Left Ctrl"),
        (VK_RCONTROL, "Right Ctrl"),
        (VK_LSHIFT, "Left Shift"),
        (VK_RSHIFT, "Right Shift"),
        (VK_LMENU, "Left Alt"),
        (VK_RMENU, "Right Alt"),
        (VK_LWIN, "Left Win"),
        (VK_RWIN, "Right Win"),
        (VK_APPS, "Menu / App"),
        (VK_HARDWARE_FN, "Hardware Fn"),
        (VK_SNAPSHOT, "Print Screen"),
        (VK_SCROLL, "Scroll Lock"),
        (VK_PAUSE, "Pause / Break"),
        (VK_F1, "F1"),
        (VK_F2, "F2"),
        (VK_F3, "F3"),
        (VK_F4, "F4"),
        (VK_F5, "F5"),
        (VK_F6, "F6"),
        (VK_F7, "F7"),
        (VK_F8, "F8"),
        (VK_F9, "F9"),
        (VK_F10, "F10"),
        (VK_F11, "F11"),
        (VK_F12, "F12"),
        (b'A' as u16, "A"),
        (b'B' as u16, "B"),
        (b'C' as u16, "C"),
        (b'D' as u16, "D"),
        (b'E' as u16, "E"),
        (b'F' as u16, "F"),
        (b'G' as u16, "G"),
        (b'H' as u16, "H"),
        (b'I' as u16, "I"),
        (b'J' as u16, "J"),
        (b'K' as u16, "K"),
        (b'L' as u16, "L"),
        (b'M' as u16, "M"),
        (b'N' as u16, "N"),
        (b'O' as u16, "O"),
        (b'P' as u16, "P"),
        (b'Q' as u16, "Q"),
        (b'R' as u16, "R"),
        (b'S' as u16, "S"),
        (b'T' as u16, "T"),
        (b'U' as u16, "U"),
        (b'V' as u16, "V"),
        (b'W' as u16, "W"),
        (b'X' as u16, "X"),
        (b'Y' as u16, "Y"),
        (b'Z' as u16, "Z"),
        (b'1' as u16, "1"),
        (b'2' as u16, "2"),
        (b'3' as u16, "3"),
        (b'4' as u16, "4"),
        (b'5' as u16, "5"),
        (b'6' as u16, "6"),
        (b'7' as u16, "7"),
        (b'8' as u16, "8"),
        (b'9' as u16, "9"),
        (b'0' as u16, "0"),
        (VK_OEM_3, "` / ~"),
        (VK_OEM_MINUS, "- / _"),
        (VK_OEM_PLUS, "= / +"),
        (VK_OEM_4, "[ / {"),
        (VK_OEM_6, "] / }"),
        (VK_OEM_5, "\\ / |"),
        (VK_OEM_1, "; / :"),
        (VK_OEM_7, "' / \""),
        (VK_OEM_COMMA, ", / <"),
        (VK_OEM_PERIOD, ". / >"),
        (VK_OEM_2, "/ / ?"),
        (VK_OEM_102, "ISO <> / \\"),
    ]
}

/// Returns `(primary_legend, optional_shift_legend)` for a physical key slot
/// under the selected keyboard layout.
pub fn key_legends_for_layout(
    vk: u16,
    layout: KeyboardLayoutKind,
) -> (String, Option<String>) {
    match layout {
        KeyboardLayoutKind::QwertyAnsi => qwerty_ansi_legends(vk),
        KeyboardLayoutKind::QwertyIso => match vk {
            VK_2 => ("2".into(), Some("\"".into())),
            VK_3 => ("3".into(), Some("£".into())),
            VK_OEM_3 => ("`".into(), Some("¬".into())),
            VK_OEM_7 => ("'".into(), Some("@".into())),
            VK_OEM_5 => ("#".into(), Some("~".into())),
            VK_OEM_102 => ("\\".into(), Some("|".into())),
            _ => qwerty_ansi_legends(vk),
        },
        KeyboardLayoutKind::AzertyIso => azerty_legends(vk),
        KeyboardLayoutKind::QwertzIso => qwertz_legends(vk),
        KeyboardLayoutKind::Dvorak => dvorak_legends(vk),
        KeyboardLayoutKind::Colemak => colemak_legends(vk),
    }
}

pub fn vk_friendly_name(vk: u16, layout: KeyboardLayoutKind) -> String {
    let (primary, shift) = key_legends_for_layout(vk, layout);
    match shift {
        Some(s) if primary.chars().count() == 1 && !primary.chars().all(|c| c.is_ascii_alphabetic()) => {
            format!("{primary} ({s})")
        }
        _ if !primary.is_empty() => primary,
        _ => format_vk_short(vk),
    }
}

fn qwerty_ansi_legends(vk: u16) -> (String, Option<String>) {
    match vk {
        VK_OEM_3 => ("`".into(), Some("~".into())),
        VK_1 => ("1".into(), Some("!".into())),
        VK_2 => ("2".into(), Some("@".into())),
        VK_3 => ("3".into(), Some("#".into())),
        VK_4 => ("4".into(), Some("$".into())),
        VK_5 => ("5".into(), Some("%".into())),
        VK_6 => ("6".into(), Some("^".into())),
        VK_7 => ("7".into(), Some("&".into())),
        VK_8 => ("8".into(), Some("*".into())),
        VK_9 => ("9".into(), Some("(".into())),
        VK_0 => ("0".into(), Some(")".into())),
        VK_OEM_MINUS => ("-".into(), Some("_".into())),
        VK_OEM_PLUS => ("=".into(), Some("+".into())),
        VK_OEM_4 => ("[".into(), Some("{".into())),
        VK_OEM_6 => ("]".into(), Some("}".into())),
        VK_OEM_5 => ("\\".into(), Some("|".into())),
        VK_OEM_1 => (";".into(), Some(":".into())),
        VK_OEM_7 => ("'".into(), Some("\"".into())),
        VK_OEM_COMMA => (",".into(), Some("<".into())),
        VK_OEM_PERIOD => (".".into(), Some(">".into())),
        VK_OEM_2 => ("/".into(), Some("?".into())),
        VK_OEM_102 => ("\\".into(), Some("|".into())),
        VK_A..=VK_Z => (((vk as u8) as char).to_string(), None),
        VK_BACK => ("Back".into(), None),
        VK_TAB => ("Tab".into(), None),
        VK_CAPITAL => ("Caps".into(), None),
        VK_RETURN => ("Enter".into(), None),
        VK_LSHIFT | VK_RSHIFT => ("Shift".into(), None),
        VK_LCONTROL | VK_RCONTROL => ("Ctrl".into(), None),
        VK_LWIN | VK_RWIN => ("Win".into(), None),
        VK_LMENU => ("Alt".into(), None),
        VK_RMENU => ("Alt".into(), None),
        VK_SPACE => ("Space".into(), None),
        VK_APPS => ("Menu".into(), None),
        VK_HARDWARE_FN => ("Fn".into(), None),
        VK_ESCAPE => ("Esc".into(), None),
        VK_F1..=VK_F12 => (format!("F{}", vk - VK_F1 + 1), None),
        VK_SNAPSHOT => ("PrtSc".into(), None),
        VK_SCROLL => ("ScrLk".into(), None),
        VK_PAUSE => ("Pause".into(), None),
        VK_INSERT => ("Ins".into(), None),
        VK_HOME => ("Home".into(), None),
        VK_PRIOR => ("PgUp".into(), None),
        VK_DELETE => ("Del".into(), None),
        VK_END => ("End".into(), None),
        VK_NEXT => ("PgDn".into(), None),
        VK_UP => ("Up".into(), None),
        VK_DOWN => ("Down".into(), None),
        VK_LEFT => ("Left".into(), None),
        VK_RIGHT => ("Right".into(), None),
        VK_NUMLOCK => ("Num".into(), None),
        VK_DIVIDE => ("/".into(), None),
        VK_MULTIPLY => ("*".into(), None),
        VK_SUBTRACT => ("-".into(), None),
        VK_ADD => ("+".into(), None),
        VK_DECIMAL => (".".into(), None),
        VK_NUMPAD0..=VK_NUMPAD9 => (format!("{}", vk - VK_NUMPAD0), None),
        _ => (format_vk_short(vk), None),
    }
}

fn azerty_legends(vk: u16) -> (String, Option<String>) {
    match vk {
        VK_OEM_3 => ("²".into(), None),
        VK_1 => ("&".into(), Some("1".into())),
        VK_2 => ("é".into(), Some("2".into())),
        VK_3 => ("\"".into(), Some("3".into())),
        VK_4 => ("'".into(), Some("4".into())),
        VK_5 => ("(".into(), Some("5".into())),
        VK_6 => ("-".into(), Some("6".into())),
        VK_7 => ("è".into(), Some("7".into())),
        VK_8 => ("_".into(), Some("8".into())),
        VK_9 => ("ç".into(), Some("9".into())),
        VK_0 => ("à".into(), Some("0".into())),
        VK_OEM_MINUS => (")".into(), Some("°".into())),
        VK_OEM_PLUS => ("=".into(), Some("+".into())),
        VK_Q => ("A".into(), None),
        VK_W => ("Z".into(), None),
        VK_OEM_4 => ("^".into(), Some("¨".into())),
        VK_OEM_6 => ("$".into(), Some("£".into())),
        VK_A => ("Q".into(), None),
        VK_OEM_1 => ("M".into(), None),
        VK_OEM_7 => ("ù".into(), Some("%".into())),
        VK_OEM_5 => ("*".into(), Some("µ".into())),
        VK_OEM_102 => ("<".into(), Some(">".into())),
        VK_Z => ("W".into(), None),
        VK_M => (",".into(), Some("?".into())),
        VK_OEM_COMMA => (";".into(), Some(".".into())),
        VK_OEM_PERIOD => (":".into(), Some("/".into())),
        VK_OEM_2 => ("!".into(), Some("§".into())),
        VK_RMENU => ("AltGr".into(), None),
        _ => qwerty_ansi_legends(vk),
    }
}

fn qwertz_legends(vk: u16) -> (String, Option<String>) {
    match vk {
        VK_OEM_3 => ("^".into(), Some("°".into())),
        VK_2 => ("2".into(), Some("\"".into())),
        VK_3 => ("3".into(), Some("§".into())),
        VK_6 => ("6".into(), Some("&".into())),
        VK_7 => ("7".into(), Some("/".into())),
        VK_8 => ("8".into(), Some("(".into())),
        VK_9 => ("9".into(), Some(")".into())),
        VK_0 => ("0".into(), Some("=".into())),
        VK_OEM_MINUS => ("ß".into(), Some("?".into())),
        VK_OEM_PLUS => ("´".into(), Some("`".into())),
        VK_Y => ("Z".into(), None),
        VK_OEM_4 => ("Ü".into(), None),
        VK_OEM_6 => ("+".into(), Some("*".into())),
        VK_OEM_1 => ("Ö".into(), None),
        VK_OEM_7 => ("Ä".into(), None),
        VK_OEM_5 => ("#".into(), Some("'".into())),
        VK_OEM_102 => ("<".into(), Some(">".into())),
        VK_Z => ("Y".into(), None),
        VK_OEM_COMMA => (",".into(), Some(";".into())),
        VK_OEM_PERIOD => (".".into(), Some(":".into())),
        VK_OEM_2 => ("-".into(), Some("_".into())),
        VK_RMENU => ("AltGr".into(), None),
        _ => qwerty_ansi_legends(vk),
    }
}

fn dvorak_legends(vk: u16) -> (String, Option<String>) {
    match vk {
        VK_OEM_MINUS => ("[".into(), Some("{".into())),
        VK_OEM_PLUS => ("]".into(), Some("}".into())),
        VK_Q => ("'".into(), Some("\"".into())),
        VK_W => (",".into(), Some("<".into())),
        VK_E => (".".into(), Some(">".into())),
        VK_R => ("P".into(), None),
        VK_T => ("Y".into(), None),
        VK_Y => ("F".into(), None),
        VK_U => ("G".into(), None),
        VK_I => ("C".into(), None),
        VK_O => ("R".into(), None),
        VK_P => ("L".into(), None),
        VK_OEM_4 => ("/".into(), Some("?".into())),
        VK_OEM_6 => ("=".into(), Some("+".into())),
        VK_A => ("A".into(), None),
        VK_S => ("O".into(), None),
        VK_D => ("E".into(), None),
        VK_F => ("U".into(), None),
        VK_G => ("I".into(), None),
        VK_H => ("D".into(), None),
        VK_J => ("H".into(), None),
        VK_K => ("T".into(), None),
        VK_L => ("N".into(), None),
        VK_OEM_1 => ("S".into(), None),
        VK_OEM_7 => ("-".into(), Some("_".into())),
        VK_Z => (";".into(), Some(":".into())),
        VK_X => ("Q".into(), None),
        VK_C => ("J".into(), None),
        VK_V => ("K".into(), None),
        VK_B => ("X".into(), None),
        VK_N => ("B".into(), None),
        VK_M => ("M".into(), None),
        VK_OEM_COMMA => ("W".into(), None),
        VK_OEM_PERIOD => ("V".into(), None),
        VK_OEM_2 => ("Z".into(), None),
        _ => qwerty_ansi_legends(vk),
    }
}

fn colemak_legends(vk: u16) -> (String, Option<String>) {
    match vk {
        VK_E => ("F".into(), None),
        VK_R => ("P".into(), None),
        VK_T => ("G".into(), None),
        VK_Y => ("J".into(), None),
        VK_U => ("L".into(), None),
        VK_I => ("U".into(), None),
        VK_O => ("Y".into(), None),
        VK_P => (";".into(), Some(":".into())),
        VK_S => ("R".into(), None),
        VK_D => ("S".into(), None),
        VK_F => ("T".into(), None),
        VK_G => ("D".into(), None),
        VK_J => ("N".into(), None),
        VK_K => ("E".into(), None),
        VK_L => ("I".into(), None),
        VK_OEM_1 => ("O".into(), None),
        VK_N => ("K".into(), None),
        _ => qwerty_ansi_legends(vk),
    }
}

#[allow(clippy::too_many_arguments)]
fn push_key(
    keys: &mut Vec<KeyCapDef>,
    vk: u16,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    layout: KeyboardLayoutKind,
    is_iso_enter: bool,
) {
    let (primary_label, shift_label) = key_legends_for_layout(vk, layout);
    keys.push(KeyCapDef {
        vk,
        x,
        y,
        w,
        h,
        is_iso_enter,
        primary_label,
        shift_label,
    });
}

/// Builds the full keycap geometry and `(board_width_units, board_height_units)`
/// for any combination of keyboard size and layout.
#[cfg_attr(not(test), allow(dead_code))]
pub fn build_keyboard_layout(
    size: KeyboardSize,
    layout: KeyboardLayoutKind,
) -> (Vec<KeyCapDef>, f32, f32) {
    build_keyboard_layout_with_fn(size, layout, false, VK_HARDWARE_FN)
}

/// Same as [`build_keyboard_layout`], optionally placing a hardware Fn key on the
/// bottom row. `fn_vk` is the code that key reports.
pub fn build_keyboard_layout_with_fn(
    size: KeyboardSize,
    layout: KeyboardLayoutKind,
    has_hardware_fn: bool,
    fn_vk: u16,
) -> (Vec<KeyCapDef>, f32, f32) {
    let mut keys = Vec::with_capacity(110);
    let iso = layout.is_iso();

    let (alpha_y0, total_w, total_h) = match size {
        KeyboardSize::Size60 => (0.0_f32, 15.0_f32, 5.0_f32),
        KeyboardSize::Size65 => (0.0_f32, 16.0_f32, 5.0_f32),
        KeyboardSize::Size75 => (1.0_f32, 16.0_f32, 6.0_f32),
        KeyboardSize::SizeTkl => (1.25_f32, 18.25_f32, 6.25_f32),
        KeyboardSize::Size96 => (1.0_f32, 20.25_f32, 6.0_f32),
        KeyboardSize::SizeFull => (1.25_f32, 22.5_f32, 6.25_f32),
    };

    // 1. Optional F-Row (75%, TKL, 96%, Full-Size)
    match size {
        KeyboardSize::Size75 => {
            let mut row = vec![VK_ESCAPE];
            row.extend(VK_F1..=VK_F12);
            row.push(VK_SNAPSHOT);
            row.push(VK_HOME);
            row.push(VK_DELETE);
            for (i, vk) in row.into_iter().enumerate() {
                push_key(&mut keys, vk, i as f32, 0.0, 1.0, 1.0, layout, false);
            }
        }
        KeyboardSize::SizeTkl | KeyboardSize::SizeFull => {
            push_key(&mut keys, VK_ESCAPE, 0.0, 0.0, 1.0, 1.0, layout, false);
            for i in 0..4 {
                push_key(&mut keys, VK_F1 + i, 2.0 + i as f32, 0.0, 1.0, 1.0, layout, false);
            }
            for i in 0..4 {
                push_key(&mut keys, VK_F5 + i, 6.5 + i as f32, 0.0, 1.0, 1.0, layout, false);
            }
            for i in 0..4 {
                push_key(&mut keys, VK_F9 + i, 11.0 + i as f32, 0.0, 1.0, 1.0, layout, false);
            }
            push_key(&mut keys, VK_SNAPSHOT, 15.25, 0.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_SCROLL, 16.25, 0.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_PAUSE, 17.25, 0.0, 1.0, 1.0, layout, false);
        }
        KeyboardSize::Size96 => {
            let mut row = vec![VK_ESCAPE];
            row.extend(VK_F1..=VK_F12);
            row.push(VK_SNAPSHOT);
            row.push(VK_INSERT);
            row.push(VK_DELETE);
            for (i, vk) in row.into_iter().enumerate() {
                push_key(&mut keys, vk, i as f32, 0.0, 1.0, 1.0, layout, false);
            }
            // Top of Numpad region on 96%
            for (i, vk) in [VK_HOME, VK_END, VK_PRIOR, VK_NEXT].into_iter().enumerate() {
                push_key(
                    &mut keys,
                    vk,
                    16.25 + i as f32,
                    0.0,
                    1.0,
                    1.0,
                    layout,
                    false,
                );
            }
        }
        KeyboardSize::Size60 | KeyboardSize::Size65 => {}
    }

    // 2. Main Alpha Block — Number Row (Row 0 relative to alpha_y0)
    let first_key_vk = if size == KeyboardSize::Size65 {
        VK_ESCAPE
    } else {
        VK_OEM_3
    };
    let num_row_vks = [
        first_key_vk,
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
        VK_OEM_MINUS,
        VK_OEM_PLUS,
    ];
    for (i, vk) in num_row_vks.into_iter().enumerate() {
        push_key(
            &mut keys,
            vk,
            i as f32,
            alpha_y0,
            1.0,
            1.0,
            layout,
            false,
        );
    }
    push_key(
        &mut keys,
        VK_BACK,
        13.0,
        alpha_y0,
        2.0,
        1.0,
        layout,
        false,
    );

    // 3. QWERTY / Alpha Top Row (Row 1 relative to alpha_y0)
    push_key(
        &mut keys,
        VK_TAB,
        0.0,
        alpha_y0 + 1.0,
        1.5,
        1.0,
        layout,
        false,
    );
    let q_row = [
        b'Q' as u16,
        b'W' as u16,
        b'E' as u16,
        b'R' as u16,
        b'T' as u16,
        b'Y' as u16,
        b'U' as u16,
        b'I' as u16,
        b'O' as u16,
        b'P' as u16,
        VK_OEM_4,
        VK_OEM_6,
    ];
    for (i, vk) in q_row.into_iter().enumerate() {
        push_key(
            &mut keys,
            vk,
            1.5 + i as f32,
            alpha_y0 + 1.0,
            1.0,
            1.0,
            layout,
            false,
        );
    }
    if iso {
        // Tall L-shaped ISO Enter spanning Row 1 and Row 2
        push_key(
            &mut keys,
            VK_RETURN,
            13.5,
            alpha_y0 + 1.0,
            1.5,
            2.0,
            layout,
            true,
        );
    } else {
        push_key(
            &mut keys,
            VK_OEM_5,
            13.5,
            alpha_y0 + 1.0,
            1.5,
            1.0,
            layout,
            false,
        );
    }

    // 4. Home Row (Row 2 relative to alpha_y0)
    push_key(
        &mut keys,
        VK_CAPITAL,
        0.0,
        alpha_y0 + 2.0,
        1.75,
        1.0,
        layout,
        false,
    );
    let a_row = [
        b'A' as u16,
        b'S' as u16,
        b'D' as u16,
        b'F' as u16,
        b'G' as u16,
        b'H' as u16,
        b'J' as u16,
        b'K' as u16,
        b'L' as u16,
        VK_OEM_1,
        VK_OEM_7,
    ];
    for (i, vk) in a_row.into_iter().enumerate() {
        push_key(
            &mut keys,
            vk,
            1.75 + i as f32,
            alpha_y0 + 2.0,
            1.0,
            1.0,
            layout,
            false,
        );
    }
    if iso {
        push_key(
            &mut keys,
            VK_OEM_5,
            12.75,
            alpha_y0 + 2.0,
            1.0,
            1.0,
            layout,
            false,
        );
    } else {
        push_key(
            &mut keys,
            VK_RETURN,
            12.75,
            alpha_y0 + 2.0,
            2.25,
            1.0,
            layout,
            false,
        );
    }

    // 5. Bottom Alpha Row (Row 3 relative to alpha_y0)
    if iso {
        push_key(
            &mut keys,
            VK_LSHIFT,
            0.0,
            alpha_y0 + 3.0,
            1.25,
            1.0,
            layout,
            false,
        );
        push_key(
            &mut keys,
            VK_OEM_102,
            1.25,
            alpha_y0 + 3.0,
            1.0,
            1.0,
            layout,
            false,
        );
    } else {
        push_key(
            &mut keys,
            VK_LSHIFT,
            0.0,
            alpha_y0 + 3.0,
            2.25,
            1.0,
            layout,
            false,
        );
    }
    let mut x_cursor = 2.25_f32;
    let z_row = [
        b'Z' as u16,
        b'X' as u16,
        b'C' as u16,
        b'V' as u16,
        b'B' as u16,
        b'N' as u16,
        b'M' as u16,
        VK_OEM_COMMA,
        VK_OEM_PERIOD,
        VK_OEM_2,
    ];
    for vk in z_row {
        push_key(&mut keys, vk, x_cursor, alpha_y0 + 3.0, 1.0, 1.0, layout, false);
        x_cursor += 1.0;
    }

    let compact_arrows = matches!(
        size,
        KeyboardSize::Size65 | KeyboardSize::Size75 | KeyboardSize::Size96
    );
    if compact_arrows {
        push_key(
            &mut keys,
            VK_RSHIFT,
            x_cursor,
            alpha_y0 + 3.0,
            1.75,
            1.0,
            layout,
            false,
        );
        push_key(
            &mut keys,
            VK_UP,
            14.0,
            alpha_y0 + 3.0,
            1.0,
            1.0,
            layout,
            false,
        );
    } else {
        push_key(
            &mut keys,
            VK_RSHIFT,
            x_cursor,
            alpha_y0 + 3.0,
            2.75,
            1.0,
            layout,
            false,
        );
    }

    // 6. Spacebar / Modifier Row (Row 4 relative to alpha_y0)
    push_key(
        &mut keys,
        VK_LCONTROL,
        0.0,
        alpha_y0 + 4.0,
        1.25,
        1.0,
        layout,
        false,
    );
    push_key(
        &mut keys,
        VK_LWIN,
        1.25,
        alpha_y0 + 4.0,
        1.25,
        1.0,
        layout,
        false,
    );
    push_key(
        &mut keys,
        VK_LMENU,
        2.5,
        alpha_y0 + 4.0,
        1.25,
        1.0,
        layout,
        false,
    );
    push_key(
        &mut keys,
        VK_SPACE,
        3.75,
        alpha_y0 + 4.0,
        6.25,
        1.0,
        layout,
        false,
    );

    // Right-hand modifiers. A hardware Fn key takes over the Menu slot on compact
    // boards and the Right Win slot on wider ones.
    let row_y = alpha_y0 + 4.0;
    let (mod_w, replaced_vk) = if compact_arrows {
        (1.0, VK_APPS)
    } else {
        (1.25, VK_RWIN)
    };
    push_key(&mut keys, VK_RMENU, 10.0, row_y, mod_w, 1.0, layout, false);

    let fn_slot_x = 10.0 + mod_w;
    if has_hardware_fn {
        // Software Virtual Fn triggers already have their own physical keycaps on the board;
        // keep the dedicated Fn slot distinct so no VK code appears twice.
        let effective_fn_vk = match fn_vk {
            0 | VK_CAPITAL | VK_RMENU | VK_APPS | VK_RCONTROL => VK_HARDWARE_FN,
            vk => vk,
        };
        keys.push(KeyCapDef {
            vk: effective_fn_vk,
            x: fn_slot_x,
            y: row_y,
            w: mod_w,
            h: 1.0,
            is_iso_enter: false,
            primary_label: "Fn".to_string(),
            shift_label: None,
        });
    } else {
        push_key(&mut keys, replaced_vk, fn_slot_x, row_y, mod_w, 1.0, layout, false);
    }

    if compact_arrows {
        push_key(&mut keys, VK_RCONTROL, 12.0, row_y, 1.0, 1.0, layout, false);
        push_key(&mut keys, VK_LEFT, 13.0, row_y, 1.0, 1.0, layout, false);
        push_key(&mut keys, VK_DOWN, 14.0, row_y, 1.0, 1.0, layout, false);
        push_key(&mut keys, VK_RIGHT, 15.0, row_y, 1.0, 1.0, layout, false);
    } else {
        push_key(&mut keys, VK_APPS, 12.5, row_y, 1.25, 1.0, layout, false);
        push_key(&mut keys, VK_RCONTROL, 13.75, row_y, 1.25, 1.0, layout, false);
    }

    // 7. Size-specific Nav Columns, Clusters, and Numpads
    match size {
        KeyboardSize::Size60 => {}
        KeyboardSize::Size65 => {
            push_key(&mut keys, VK_OEM_3, 15.0, alpha_y0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_DELETE, 15.0, alpha_y0 + 1.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_PRIOR, 15.0, alpha_y0 + 2.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_NEXT, 15.0, alpha_y0 + 3.0, 1.0, 1.0, layout, false);
        }
        KeyboardSize::Size75 => {
            push_key(&mut keys, VK_INSERT, 15.0, alpha_y0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_PRIOR, 15.0, alpha_y0 + 1.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_NEXT, 15.0, alpha_y0 + 2.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_END, 15.0, alpha_y0 + 3.0, 1.0, 1.0, layout, false);
        }
        KeyboardSize::SizeTkl | KeyboardSize::SizeFull => {
            // 3x2 Nav Block
            push_key(&mut keys, VK_INSERT, 15.25, alpha_y0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_HOME, 16.25, alpha_y0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_PRIOR, 17.25, alpha_y0, 1.0, 1.0, layout, false);

            push_key(&mut keys, VK_DELETE, 15.25, alpha_y0 + 1.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_END, 16.25, alpha_y0 + 1.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_NEXT, 17.25, alpha_y0 + 1.0, 1.0, 1.0, layout, false);

            // Standard Inverted-T Arrows
            push_key(&mut keys, VK_UP, 16.25, alpha_y0 + 3.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_LEFT, 15.25, alpha_y0 + 4.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_DOWN, 16.25, alpha_y0 + 4.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_RIGHT, 17.25, alpha_y0 + 4.0, 1.0, 1.0, layout, false);

            if size == KeyboardSize::SizeFull {
                append_numpad(&mut keys, 18.5, alpha_y0, layout);
            }
        }
        KeyboardSize::Size96 => {
            // Right-side column between main block and compact numpad
            push_key(&mut keys, VK_OEM_3, 15.0, alpha_y0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_HOME, 15.0, alpha_y0 + 1.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_END, 15.0, alpha_y0 + 2.0, 1.0, 1.0, layout, false);
            push_key(&mut keys, VK_PRIOR, 15.0, alpha_y0 + 3.0, 1.0, 1.0, layout, false);

            append_numpad(&mut keys, 16.25, alpha_y0, layout);
        }
    }

    (keys, total_w, total_h)
}

fn append_numpad(
    keys: &mut Vec<KeyCapDef>,
    x0: f32,
    y0: f32,
    layout: KeyboardLayoutKind,
) {
    // Row 0 of numpad
    push_key(keys, VK_NUMLOCK, x0, y0, 1.0, 1.0, layout, false);
    push_key(keys, VK_DIVIDE, x0 + 1.0, y0, 1.0, 1.0, layout, false);
    push_key(keys, VK_MULTIPLY, x0 + 2.0, y0, 1.0, 1.0, layout, false);
    push_key(keys, VK_SUBTRACT, x0 + 3.0, y0, 1.0, 1.0, layout, false);

    // Row 1
    push_key(keys, VK_NUMPAD7, x0, y0 + 1.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_NUMPAD8, x0 + 1.0, y0 + 1.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_NUMPAD9, x0 + 2.0, y0 + 1.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_ADD, x0 + 3.0, y0 + 1.0, 1.0, 2.0, layout, false);

    // Row 2
    push_key(keys, VK_NUMPAD4, x0, y0 + 2.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_NUMPAD5, x0 + 1.0, y0 + 2.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_NUMPAD6, x0 + 2.0, y0 + 2.0, 1.0, 1.0, layout, false);

    // Row 3
    push_key(keys, VK_NUMPAD1, x0, y0 + 3.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_NUMPAD2, x0 + 1.0, y0 + 3.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_NUMPAD3, x0 + 2.0, y0 + 3.0, 1.0, 1.0, layout, false);
    push_key(keys, VK_RETURN, x0 + 3.0, y0 + 3.0, 1.0, 2.0, layout, false);

    // Row 4
    push_key(keys, VK_NUMPAD0, x0, y0 + 4.0, 2.0, 1.0, layout, false);
    push_key(keys, VK_DECIMAL, x0 + 2.0, y0 + 4.0, 1.0, 1.0, layout, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_keyboard_sizes_produce_expected_components() {
        for size in KeyboardSize::ALL {
            for layout in KeyboardLayoutKind::ALL {
                let (keys, w, h) = build_keyboard_layout(size, layout);
                assert!(!keys.is_empty());
                assert!(w >= 15.0);
                assert!(h >= 5.0);

                let has_f1 = keys.iter().any(|k| k.vk == VK_F1);
                let has_numpad0 = keys.iter().any(|k| k.vk == VK_NUMPAD0);
                let has_arrows = keys.iter().any(|k| k.vk == VK_LEFT);
                let has_iso_102 = keys.iter().any(|k| k.vk == VK_OEM_102);

                assert_eq!(has_iso_102, layout.is_iso());

                match size {
                    KeyboardSize::Size60 => {
                        assert!(!has_f1);
                        assert!(!has_numpad0);
                        assert!(!has_arrows);
                        assert_eq!(keys.len(), if layout.is_iso() { 62 } else { 61 });
                    }
                    KeyboardSize::Size65 => {
                        assert!(!has_f1);
                        assert!(!has_numpad0);
                        assert!(has_arrows);
                    }
                    KeyboardSize::Size75 => {
                        assert!(has_f1);
                        assert!(!has_numpad0);
                        assert!(has_arrows);
                    }
                    KeyboardSize::SizeTkl => {
                        assert!(has_f1);
                        assert!(!has_numpad0);
                        assert!(has_arrows);
                        assert_eq!(keys.len(), if layout.is_iso() { 88 } else { 87 });
                    }
                    KeyboardSize::Size96 | KeyboardSize::SizeFull => {
                        assert!(has_f1);
                        assert!(has_numpad0);
                        assert!(has_arrows);
                    }
                }
            }
        }
    }

    #[test]
    fn hardware_fn_toggle_changes_bottom_row_layout() {
        let layout = KeyboardLayoutKind::QwertyAnsi;
        let fn_vks = |keys: &[KeyCapDef]| -> Vec<u16> {
            keys.iter()
                .filter(|k| k.primary_label == "Fn")
                .map(|k| k.vk)
                .collect()
        };

        for size in KeyboardSize::ALL {
            let (plain, _, _) = build_keyboard_layout_with_fn(size, layout, false, VK_HARDWARE_FN);
            assert!(fn_vks(&plain).is_empty());

            for (requested, expected) in [
                (VK_HARDWARE_FN, VK_HARDWARE_FN),
                (VK_CAPITAL, VK_HARDWARE_FN),
                (VK_RMENU, VK_HARDWARE_FN),
                (VK_APPS, VK_HARDWARE_FN),
                (VK_RCONTROL, VK_HARDWARE_FN),
                (0, VK_HARDWARE_FN),
                (VK_RWIN, VK_RWIN),
            ] {
                let (keys, _, _) = build_keyboard_layout_with_fn(size, layout, true, requested);
                assert_eq!(fn_vks(&keys), [expected]);
                assert_eq!(keys.len(), plain.len());
                assert_eq!(keys.iter().filter(|k| k.vk == expected).count(), 1);
            }
        }
    }

    #[test]
    fn layout_legends_transform_properly() {
        assert_eq!(
            key_legends_for_layout(b'Q' as u16, KeyboardLayoutKind::QwertyAnsi).0,
            "Q"
        );
        assert_eq!(
            key_legends_for_layout(b'Q' as u16, KeyboardLayoutKind::AzertyIso).0,
            "A"
        );
        assert_eq!(
            key_legends_for_layout(b'W' as u16, KeyboardLayoutKind::AzertyIso).0,
            "Z"
        );
        assert_eq!(
            key_legends_for_layout(b'Y' as u16, KeyboardLayoutKind::QwertzIso).0,
            "Z"
        );
        assert_eq!(
            key_legends_for_layout(b'Z' as u16, KeyboardLayoutKind::QwertzIso).0,
            "Y"
        );
        assert_eq!(
            key_legends_for_layout(b'S' as u16, KeyboardLayoutKind::Dvorak).0,
            "O"
        );
        assert_eq!(
            key_legends_for_layout(b'S' as u16, KeyboardLayoutKind::Colemak).0,
            "R"
        );
    }
}
