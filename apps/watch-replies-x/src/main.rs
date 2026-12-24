#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]
#![cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]

//! Watch Replies X — the remake of Watch Replies Pro for the CMF Watch Pro 2.
//!
//! A `no_std`, heap-free app for the official `cmf-wp2-app` SDK:
//! * three Vazirmatn bitmap fonts (Black 24 px display, Medium 20 px body, Bold 15 px labels) with packing,
//! * Persian shaping (joined letters, lam-alef, ZWNJ, tatweel), bidi, Persian digits, inline colour emoji,
//! * six colour themes and a vibration toggle; the language (Persian, English or one of the phone-rendered
//!   languages) and the quick replies are chosen in the phone app,
//! * a main screen with a big clock, message card, primary reply button, six quick replies, history list,
//!   an alert screen with quick replies, a keyboard (Persian only when Persian is chosen, else QWERTY, digits,
//!   emoji) and a settings page.

//!
//! Everything is drawn with `api.rect` runs: no LVGL batch, no heap, no floating point.
//! Font tables live in font_big.rs, font_body.rs and font_small.rs (generated from Vazirmatn, SIL OFL 1.1).

pub mod emoji_fa;
mod font_big;
mod font_body;
mod font_small;
pub mod proto;
pub mod text;

use cmf_wp2_app::Api;

/// Ready-made Persian quick replies on the main screen.
pub const QUICK_FA: [&str; 6] = ["باشه", "تو راهم", "زنگ می‌زنم", "بله", "نه", "مرسی"];
/// Ready-made English quick replies on the main screen.
pub const QUICK_EN: [&str; 6] = ["OK", "Coming", "Call you", "Yes", "No", "Thanks"];
/// Emoji reactions: each one is sent as a reply as soon as it is tapped.
pub const EMOJI_TEXT: [&str; 8] = ["👍", "❤️", "😂", "🙏", "😊", "😍", "🥳", "🔥"];
/// Persian keyboard: the standard Iranian keyboard layout, cut into four rows of eight for the round screen.
pub const FA_KEYS: [[char; 8]; 4] = [
    ['ض', 'ص', 'ث', 'ق', 'ف', 'غ', 'ع', 'ه'],
    ['خ', 'ح', 'ج', 'چ', 'ش', 'س', 'ی', 'ب'],
    ['ل', 'ا', 'ت', 'ن', 'م', 'ک', 'گ', 'ظ'],
    ['ط', 'ز', 'ر', 'ذ', 'د', 'پ', 'و', 'ژ'],
];
/// English keyboard: real QWERTY rows (10, 9 and 7 keys) plus a punctuation row. Row 3 starts with the case-shift
/// key ("Aa"), which is drawn and hit-tested separately from the letters.
pub const LATIN_ROWS: [&str; 4] = ["qwertyuiop", "asdfghjkl", "zxcvbnm", ".,?!'"];

/// Clipped rectangle fill (no-op for empty sizes).
pub(crate) fn rect(api: &Api, x: i32, y: i32, w: i32, h: i32, color: u16) {
    if w > 0 && h > 0 {
        api.rect(
            x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            w.min(u16::MAX as i32) as u16,
            h.min(u16::MAX as i32) as u16,
            color,
        );
    }
}

#[cfg(any(target_os = "none", wp2_sim))]
mod device;

#[cfg(test)]
mod tests;
