use crate::layout::*;
use std::collections::BTreeMap;

/// Built-in zero-install Unicode language pack.
#[derive(Debug, Clone)]
pub struct LanguagePack {
    pub id: String,
    pub name: String,
    pub native_name: String,
    pub badge: String,
    pub description: String,
    pub unshifted: BTreeMap<u16, String>,
    pub shifted: BTreeMap<u16, String>,
}

fn map_pairs(pairs: &[(u16, &str)]) -> BTreeMap<u16, String> {
    pairs
        .iter()
        .map(|(vk, s)| (*vk, (*s).to_string()))
        .collect()
}

/// Returns all built-in zero-install language packs supported out of the box.
pub fn builtin_language_packs() -> Vec<LanguagePack> {
    vec![
        bengali_pack(),
        arabic_pack(),
        russian_pack(),
        spanish_pack(),
        french_pack(),
        german_pack(),
        hindi_pack(),
        greek_pack(),
        japanese_kana_pack(),
    ]
}

pub fn find_language_pack(id: &str) -> Option<LanguagePack> {
    builtin_language_packs().into_iter().find(|p| p.id == id)
}

/// Looks up the Unicode output for a key press in a language pack,
/// checking user custom overrides first and honoring the shortcut pass-through guard.
pub fn lookup_language_output(
    pack: &LanguagePack,
    custom_overrides: Option<&BTreeMap<u16, String>>,
    vk: u16,
    shift_held: bool,
) -> Option<String> {
    if !shift_held {
        if let Some(overrides) = custom_overrides {
            if let Some(custom) = overrides.get(&vk) {
                if !custom.is_empty() {
                    return Some(custom.clone());
                }
            }
        }
    }

    if shift_held {
        if let Some(s) = pack.shifted.get(&vk) {
            return Some(s.clone());
        }
    }
    pack.unshifted.get(&vk).cloned()
}

/// Active modifier flags checked during language-swap shortcut pass-through.
#[derive(Debug, Clone, Copy, Default)]
pub struct LanguageGuardModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub ralt: bool,
    pub win: bool,
}

/// Shortcut pass-through guard: bypasses language translation whenever
/// Ctrl, Win, or non-AltGr Alt is held so Ctrl+C / Ctrl+V / Alt+Tab work normally.
pub fn lookup_language_output_guarded(
    pack: &LanguagePack,
    custom_overrides: Option<&BTreeMap<u16, String>>,
    vk: u16,
    mods: LanguageGuardModifiers,
) -> Option<String> {
    if mods.ctrl || mods.win || (mods.alt && !mods.ralt) {
        return None;
    }
    lookup_language_output(pack, custom_overrides, vk, mods.shift)
}

fn bengali_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'A' as u16, "া"),
        (b'B' as u16, "ব"),
        (b'C' as u16, "চ"),
        (b'D' as u16, "দ"),
        (b'E' as u16, "ে"),
        (b'F' as u16, "ফ"),
        (b'G' as u16, "গ"),
        (b'H' as u16, "হ"),
        (b'I' as u16, "ি"),
        (b'J' as u16, "জ"),
        (b'K' as u16, "ক"),
        (b'L' as u16, "ল"),
        (b'M' as u16, "ম"),
        (b'N' as u16, "ন"),
        (b'O' as u16, "ো"),
        (b'P' as u16, "প"),
        (b'Q' as u16, "ঙ"),
        (b'R' as u16, "র"),
        (b'S' as u16, "স"),
        (b'T' as u16, "ত"),
        (b'U' as u16, "ু"),
        (b'V' as u16, "ভ"),
        (b'W' as u16, "ও"),
        (b'X' as u16, "ক্ষ"),
        (b'Y' as u16, "য়"),
        (b'Z' as u16, "য"),
        (b'1' as u16, "১"),
        (b'2' as u16, "২"),
        (b'3' as u16, "৩"),
        (b'4' as u16, "৪"),
        (b'5' as u16, "৫"),
        (b'6' as u16, "৬"),
        (b'7' as u16, "৭"),
        (b'8' as u16, "৮"),
        (b'9' as u16, "৯"),
        (b'0' as u16, "০"),
        (VK_OEM_3, "্"),       // ` -> Hasant / Virama
        (VK_OEM_4, "থ"),       // [
        (VK_OEM_6, "ঠ"),       // ]
        (VK_OEM_1, "আ"),       // ;
        (VK_OEM_7, "উ"),       // '
        (VK_OEM_PERIOD, "।"),  // . -> Dari
        (VK_OEM_PLUS, "্"),    // =
    ]);

    let shifted = map_pairs(&[
        (b'A' as u16, "অ"),
        (b'B' as u16, "ভ"),
        (b'C' as u16, "ছ"),
        (b'D' as u16, "ড"),
        (b'E' as u16, "এ"),
        (b'F' as u16, "ঋ"),
        (b'G' as u16, "ঘ"),
        (b'H' as u16, "ঃ"),
        (b'I' as u16, "ী"),
        (b'J' as u16, "ঝ"),
        (b'K' as u16, "খ"),
        (b'L' as u16, "ৈ"),
        (b'M' as u16, "ং"),
        (b'N' as u16, "ণ"),
        (b'O' as u16, "ৌ"),
        (b'P' as u16, "ফ"),
        (b'Q' as u16, "ঁ"),
        (b'R' as u16, "ড়"),
        (b'S' as u16, "শ"),
        (b'T' as u16, "ট"),
        (b'U' as u16, "ূ"),
        (b'V' as u16, "ঢ়"),
        (b'W' as u16, "ঊ"),
        (b'X' as u16, "ষ"),
        (b'Y' as u16, "ঐ"),
        (b'Z' as u16, "ঞ"),
        (VK_OEM_3, "ঁ"),
        (VK_OEM_4, "ধ"),
        (VK_OEM_6, "ঢ"),
        (VK_OEM_1, "ই"),
        (VK_OEM_7, "ঈ"),
        (VK_OEM_PERIOD, "."),
        (VK_OEM_PLUS, "ৈ"),
    ]);

    LanguagePack {
        id: "bn".to_string(),
        name: "Bengali (Bangla)".to_string(),
        native_name: "বাংলা".to_string(),
        badge: "BN".to_string(),
        description: "Phonetic Bangla consonants, kar signs, vowels, numerals, and Dari (।).".to_string(),
        unshifted,
        shifted,
    }
}

fn arabic_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'Q' as u16, "ض"),
        (b'W' as u16, "ص"),
        (b'E' as u16, "ث"),
        (b'R' as u16, "ق"),
        (b'T' as u16, "ف"),
        (b'Y' as u16, "غ"),
        (b'U' as u16, "ع"),
        (b'I' as u16, "ه"),
        (b'O' as u16, "خ"),
        (b'P' as u16, "ح"),
        (VK_OEM_4, "ج"),
        (VK_OEM_6, "د"),
        (b'A' as u16, "ش"),
        (b'S' as u16, "س"),
        (b'D' as u16, "ي"),
        (b'F' as u16, "ب"),
        (b'G' as u16, "ل"),
        (b'H' as u16, "ا"),
        (b'J' as u16, "ت"),
        (b'K' as u16, "ن"),
        (b'L' as u16, "م"),
        (VK_OEM_1, "ك"),
        (VK_OEM_7, "ط"),
        (b'Z' as u16, "ئ"),
        (b'X' as u16, "ء"),
        (b'C' as u16, "ؤ"),
        (b'V' as u16, "ر"),
        (b'B' as u16, "لا"),
        (b'N' as u16, "ى"),
        (b'M' as u16, "ة"),
        (VK_OEM_COMMA, "و"),
        (VK_OEM_PERIOD, "ز"),
        (VK_OEM_2, "ظ"),
        (VK_OEM_3, "ذ"),
    ]);

    let shifted = map_pairs(&[
        (b'H' as u16, "أ"),
        (b'N' as u16, "آ"),
        (b'Y' as u16, "إ"),
        (b'B' as u16, "لآ"),
        (b'G' as u16, "لأ"),
        (b'T' as u16, "لإ"),
        (VK_OEM_2, "؟"),
        (VK_OEM_COMMA, "،"),
        (b'Q' as u16, "َ"),
        (b'W' as u16, "ً"),
        (b'E' as u16, "ُ"),
        (b'R' as u16, "ٌ"),
        (b'A' as u16, "ِ"),
        (b'S' as u16, "ٍ"),
        (b'X' as u16, "ْ"),
        (VK_OEM_3, "ّ"),
    ]);

    LanguagePack {
        id: "ar".to_string(),
        name: "Arabic".to_string(),
        native_name: "العربية".to_string(),
        badge: "AR".to_string(),
        description: "Standard Arabic 101 layout with diacritics and punctuation.".to_string(),
        unshifted,
        shifted,
    }
}

fn russian_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'A' as u16, "а"),
        (b'B' as u16, "б"),
        (b'C' as u16, "ц"),
        (b'D' as u16, "д"),
        (b'E' as u16, "е"),
        (b'F' as u16, "ф"),
        (b'G' as u16, "г"),
        (b'H' as u16, "х"),
        (b'I' as u16, "и"),
        (b'J' as u16, "й"),
        (b'K' as u16, "к"),
        (b'L' as u16, "л"),
        (b'M' as u16, "м"),
        (b'N' as u16, "н"),
        (b'O' as u16, "о"),
        (b'P' as u16, "п"),
        (b'Q' as u16, "я"),
        (b'R' as u16, "р"),
        (b'S' as u16, "с"),
        (b'T' as u16, "т"),
        (b'U' as u16, "у"),
        (b'V' as u16, "ж"),
        (b'W' as u16, "в"),
        (b'X' as u16, "ь"),
        (b'Y' as u16, "ы"),
        (b'Z' as u16, "з"),
        (VK_OEM_4, "ш"),
        (VK_OEM_6, "щ"),
        (VK_OEM_1, "ч"),
        (VK_OEM_7, "э"),
        (VK_OEM_5, "ю"),
        (VK_OEM_3, "ё"),
    ]);

    let shifted = map_pairs(&[
        (b'A' as u16, "А"),
        (b'B' as u16, "Б"),
        (b'C' as u16, "Ц"),
        (b'D' as u16, "Д"),
        (b'E' as u16, "Е"),
        (b'F' as u16, "Ф"),
        (b'G' as u16, "Г"),
        (b'H' as u16, "Х"),
        (b'I' as u16, "И"),
        (b'J' as u16, "Й"),
        (b'K' as u16, "К"),
        (b'L' as u16, "Л"),
        (b'M' as u16, "М"),
        (b'N' as u16, "Н"),
        (b'O' as u16, "О"),
        (b'P' as u16, "П"),
        (b'Q' as u16, "Я"),
        (b'R' as u16, "Р"),
        (b'S' as u16, "С"),
        (b'T' as u16, "Т"),
        (b'U' as u16, "У"),
        (b'V' as u16, "Ж"),
        (b'W' as u16, "В"),
        (b'X' as u16, "Ъ"),
        (b'Y' as u16, "Ы"),
        (b'Z' as u16, "З"),
        (VK_OEM_4, "Ш"),
        (VK_OEM_6, "Щ"),
        (VK_OEM_1, "Ч"),
        (VK_OEM_7, "Э"),
        (VK_OEM_5, "Ю"),
        (VK_OEM_3, "Ё"),
    ]);

    LanguagePack {
        id: "ru".to_string(),
        name: "Russian (Phonetic Cyrillic)".to_string(),
        native_name: "Русский".to_string(),
        badge: "RU".to_string(),
        description: "Phonetic Cyrillic mapping so English muscle memory types Russian.".to_string(),
        unshifted,
        shifted,
    }
}

fn spanish_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (VK_OEM_1, "ñ"),
        (VK_OEM_7, "á"),
        (VK_OEM_4, "é"),
        (VK_OEM_6, "í"),
        (VK_OEM_5, "ó"),
        (VK_OEM_2, "ú"),
        (VK_OEM_3, "¿"),
        (VK_OEM_PLUS, "¡"),
    ]);

    let shifted = map_pairs(&[
        (VK_OEM_1, "Ñ"),
        (VK_OEM_7, "Á"),
        (VK_OEM_4, "É"),
        (VK_OEM_6, "Í"),
        (VK_OEM_5, "Ó"),
        (VK_OEM_2, "Ú"),
        (VK_OEM_3, "ü"),
        (VK_OEM_PLUS, "Ü"),
    ]);

    LanguagePack {
        id: "es".to_string(),
        name: "Spanish Accents".to_string(),
        native_name: "Español".to_string(),
        badge: "ES".to_string(),
        description: "Maps punctuation keys to ñ, á, é, í, ó, ú, ü, ¿, and ¡ while keeping A-Z intact.".to_string(),
        unshifted,
        shifted,
    }
}

fn french_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (VK_OEM_4, "é"),
        (VK_OEM_6, "è"),
        (VK_OEM_1, "ê"),
        (VK_OEM_7, "à"),
        (VK_OEM_5, "ç"),
        (VK_OEM_3, "ù"),
        (VK_OEM_MINUS, "â"),
        (VK_OEM_PLUS, "ô"),
    ]);

    let shifted = map_pairs(&[
        (VK_OEM_4, "É"),
        (VK_OEM_6, "È"),
        (VK_OEM_1, "Ê"),
        (VK_OEM_7, "À"),
        (VK_OEM_5, "Ç"),
        (VK_OEM_3, "Ù"),
        (VK_OEM_MINUS, "û"),
        (VK_OEM_PLUS, "œ"),
    ]);

    LanguagePack {
        id: "fr".to_string(),
        name: "French Accents".to_string(),
        native_name: "Français".to_string(),
        badge: "FR".to_string(),
        description: "Direct é, è, ê, à, ç, ù, â, ô, û, and œ on punctuation slots.".to_string(),
        unshifted,
        shifted,
    }
}

fn german_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'Y' as u16, "z"),
        (b'Z' as u16, "y"),
        (VK_OEM_4, "ü"),
        (VK_OEM_1, "ö"),
        (VK_OEM_7, "ä"),
        (VK_OEM_MINUS, "ß"),
        (VK_OEM_3, "€"),
    ]);

    let shifted = map_pairs(&[
        (b'Y' as u16, "Z"),
        (b'Z' as u16, "Y"),
        (VK_OEM_4, "Ü"),
        (VK_OEM_1, "Ö"),
        (VK_OEM_7, "Ä"),
        (VK_OEM_MINUS, "ẞ"),
        (VK_OEM_3, "°"),
    ]);

    LanguagePack {
        id: "de".to_string(),
        name: "German (QWERTZ + Umlauts)".to_string(),
        native_name: "Deutsch".to_string(),
        badge: "DE".to_string(),
        description: "Swaps Y/Z and puts ä, ö, ü, ß, and € directly on your keyboard.".to_string(),
        unshifted,
        shifted,
    }
}

fn hindi_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'A' as u16, "ा"),
        (b'B' as u16, "ब"),
        (b'C' as u16, "च"),
        (b'D' as u16, "द"),
        (b'E' as u16, "े"),
        (b'F' as u16, "फ"),
        (b'G' as u16, "ग"),
        (b'H' as u16, "ह"),
        (b'I' as u16, "ि"),
        (b'J' as u16, "ज"),
        (b'K' as u16, "क"),
        (b'L' as u16, "ल"),
        (b'M' as u16, "म"),
        (b'N' as u16, "न"),
        (b'O' as u16, "ो"),
        (b'P' as u16, "प"),
        (b'Q' as u16, "ङ"),
        (b'R' as u16, "र"),
        (b'S' as u16, "स"),
        (b'T' as u16, "त"),
        (b'U' as u16, "ु"),
        (b'V' as u16, "भ"),
        (b'W' as u16, "व"),
        (b'X' as u16, "क्ष"),
        (b'Y' as u16, "य"),
        (b'Z' as u16, "ज़"),
        (b'1' as u16, "१"),
        (b'2' as u16, "२"),
        (b'3' as u16, "३"),
        (b'4' as u16, "४"),
        (b'5' as u16, "५"),
        (b'6' as u16, "६"),
        (b'7' as u16, "७"),
        (b'8' as u16, "८"),
        (b'9' as u16, "९"),
        (b'0' as u16, "०"),
        (VK_OEM_3, "्"),
        (VK_OEM_4, "थ"),
        (VK_OEM_6, "ठ"),
        (VK_OEM_1, "आ"),
        (VK_OEM_7, "उ"),
        (VK_OEM_PERIOD, "।"),
    ]);

    let shifted = map_pairs(&[
        (b'A' as u16, "अ"),
        (b'B' as u16, "भ"),
        (b'C' as u16, "छ"),
        (b'D' as u16, "ड"),
        (b'E' as u16, "ए"),
        (b'F' as u16, "ऋ"),
        (b'G' as u16, "घ"),
        (b'H' as u16, "ः"),
        (b'I' as u16, "ी"),
        (b'J' as u16, "झ"),
        (b'K' as u16, "ख"),
        (b'L' as u16, "ै"),
        (b'M' as u16, "ं"),
        (b'N' as u16, "ण"),
        (b'O' as u16, "ौ"),
        (b'P' as u16, "फ"),
        (b'Q' as u16, "ँ"),
        (b'R' as u16, "ड़"),
        (b'S' as u16, "श"),
        (b'T' as u16, "ट"),
        (b'U' as u16, "ू"),
        (b'X' as u16, "ष"),
        (b'Y' as u16, "ऐ"),
        (b'Z' as u16, "ञ"),
        (VK_OEM_4, "ध"),
        (VK_OEM_6, "ढ"),
        (VK_OEM_1, "इ"),
        (VK_OEM_7, "ई"),
    ]);

    LanguagePack {
        id: "hi".to_string(),
        name: "Hindi (Devanagari)".to_string(),
        native_name: "हिन्दी".to_string(),
        badge: "HI".to_string(),
        description: "Phonetic Devanagari consonants, matras, vowels, and numerals.".to_string(),
        unshifted,
        shifted,
    }
}

fn greek_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'A' as u16, "α"),
        (b'B' as u16, "β"),
        (b'C' as u16, "ψ"),
        (b'D' as u16, "δ"),
        (b'E' as u16, "ε"),
        (b'F' as u16, "φ"),
        (b'G' as u16, "γ"),
        (b'H' as u16, "η"),
        (b'I' as u16, "ι"),
        (b'J' as u16, "ξ"),
        (b'K' as u16, "κ"),
        (b'L' as u16, "λ"),
        (b'M' as u16, "μ"),
        (b'N' as u16, "ν"),
        (b'O' as u16, "ο"),
        (b'P' as u16, "π"),
        (b'Q' as u16, ";"),
        (b'R' as u16, "ρ"),
        (b'S' as u16, "σ"),
        (b'T' as u16, "τ"),
        (b'U' as u16, "θ"),
        (b'V' as u16, "ω"),
        (b'W' as u16, "ς"),
        (b'X' as u16, "χ"),
        (b'Y' as u16, "υ"),
        (b'Z' as u16, "ζ"),
    ]);

    let shifted = map_pairs(&[
        (b'A' as u16, "Α"),
        (b'B' as u16, "Β"),
        (b'C' as u16, "Ψ"),
        (b'D' as u16, "Δ"),
        (b'E' as u16, "Ε"),
        (b'F' as u16, "Φ"),
        (b'G' as u16, "Γ"),
        (b'H' as u16, "Η"),
        (b'I' as u16, "Ι"),
        (b'J' as u16, "Ξ"),
        (b'K' as u16, "Κ"),
        (b'L' as u16, "Λ"),
        (b'M' as u16, "Μ"),
        (b'N' as u16, "Ν"),
        (b'O' as u16, "Ο"),
        (b'P' as u16, "Π"),
        (b'R' as u16, "Ρ"),
        (b'S' as u16, "Σ"),
        (b'T' as u16, "Τ"),
        (b'U' as u16, "Θ"),
        (b'V' as u16, "Ω"),
        (b'X' as u16, "Χ"),
        (b'Y' as u16, "Υ"),
        (b'Z' as u16, "Ζ"),
    ]);

    LanguagePack {
        id: "el".to_string(),
        name: "Greek".to_string(),
        native_name: "Ελληνικά".to_string(),
        badge: "EL".to_string(),
        description: "Standard Greek alphabetic mapping for math, symbols, and Greek typing.".to_string(),
        unshifted,
        shifted,
    }
}

fn japanese_kana_pack() -> LanguagePack {
    let unshifted = map_pairs(&[
        (b'1' as u16, "ぬ"),
        (b'2' as u16, "ふ"),
        (b'3' as u16, "あ"),
        (b'4' as u16, "う"),
        (b'5' as u16, "え"),
        (b'6' as u16, "お"),
        (b'7' as u16, "や"),
        (b'8' as u16, "ゆ"),
        (b'9' as u16, "よ"),
        (b'0' as u16, "わ"),
        (VK_OEM_MINUS, "ほ"),
        (VK_OEM_PLUS, "へ"),
        (b'Q' as u16, "た"),
        (b'W' as u16, "て"),
        (b'E' as u16, "い"),
        (b'R' as u16, "す"),
        (b'T' as u16, "か"),
        (b'Y' as u16, "ん"),
        (b'U' as u16, "な"),
        (b'I' as u16, "に"),
        (b'O' as u16, "ら"),
        (b'P' as u16, "せ"),
        (VK_OEM_4, "゛"),
        (VK_OEM_6, "゜"),
        (b'A' as u16, "ち"),
        (b'S' as u16, "と"),
        (b'D' as u16, "し"),
        (b'F' as u16, "は"),
        (b'G' as u16, "き"),
        (b'H' as u16, "く"),
        (b'J' as u16, "ま"),
        (b'K' as u16, "の"),
        (b'L' as u16, "り"),
        (VK_OEM_1, "れ"),
        (VK_OEM_7, "け"),
        (VK_OEM_5, "む"),
        (b'Z' as u16, "つ"),
        (b'X' as u16, "さ"),
        (b'C' as u16, "そ"),
        (b'V' as u16, "ひ"),
        (b'B' as u16, "こ"),
        (b'N' as u16, "み"),
        (b'M' as u16, "も"),
        (VK_OEM_COMMA, "ね"),
        (VK_OEM_PERIOD, "る"),
        (VK_OEM_2, "め"),
    ]);

    let shifted = map_pairs(&[
        (b'3' as u16, "ぁ"),
        (b'4' as u16, "ぅ"),
        (b'5' as u16, "ぇ"),
        (b'6' as u16, "ぉ"),
        (b'7' as u16, "ゃ"),
        (b'8' as u16, "ゅ"),
        (b'9' as u16, "ょ"),
        (b'0' as u16, "を"),
        (b'E' as u16, "ぃ"),
        (b'Z' as u16, "っ"),
        (VK_OEM_4, "「"),
        (VK_OEM_6, "」"),
        (VK_OEM_COMMA, "、"),
        (VK_OEM_PERIOD, "。"),
        (VK_OEM_2, "・"),
    ]);

    LanguagePack {
        id: "ja".to_string(),
        name: "Japanese Kana (JIS Hiragana)".to_string(),
        native_name: "日本語 かな".to_string(),
        badge: "JA".to_string(),
        description: "Direct Hiragana kana input without switching Windows IME.".to_string(),
        unshifted,
        shifted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bengali_and_multilang_packs_produce_valid_unicode() {
        let bn = find_language_pack("bn").expect("bn pack");
        let out = lookup_language_output(&bn, None, b'K' as u16, false).unwrap();
        assert_eq!(out, "ক");
        assert!(!out.encode_utf16().collect::<Vec<u16>>().is_empty());

        let shifted = lookup_language_output(&bn, None, b'A' as u16, true).unwrap();
        assert_eq!(shifted, "অ");

        let ru = find_language_pack("ru").expect("ru pack");
        assert_eq!(
            lookup_language_output(&ru, None, b'A' as u16, false).unwrap(),
            "а"
        );
    }

    #[test]
    fn language_swap_bypasses_system_shortcuts() {
        let bn = find_language_pack("bn").expect("bn pack");
        // Normal typing translates
        assert_eq!(
            lookup_language_output_guarded(&bn, None, b'C' as u16, LanguageGuardModifiers::default()),
            Some("চ".to_string())
        );
        // Ctrl+C passes through untouched
        assert_eq!(
            lookup_language_output_guarded(
                &bn,
                None,
                b'C' as u16,
                LanguageGuardModifiers {
                    ctrl: true,
                    ..Default::default()
                }
            ),
            None
        );
        // Alt+Tab / Alt+C passes through untouched
        assert_eq!(
            lookup_language_output_guarded(
                &bn,
                None,
                b'C' as u16,
                LanguageGuardModifiers {
                    alt: true,
                    ..Default::default()
                }
            ),
            None
        );
        // Win+D passes through untouched
        assert_eq!(
            lookup_language_output_guarded(
                &bn,
                None,
                b'D' as u16,
                LanguageGuardModifiers {
                    win: true,
                    ..Default::default()
                }
            ),
            None
        );
    }
}
