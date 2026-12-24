//! The watch app: screens (main, alert, history, composer, settings), themes, input and the event loop.
    use crate::emoji_fa::EMOJIS;
    use crate::proto::{self, Cfg, Frame, THEMES};
    use crate::text::{BIG, BODY, Font, SMALL, Scratch};
    use crate::{EMOJI_TEXT, FA_KEYS, LATIN_ROWS, QUICK_EN, QUICK_FA, rect};
    use cmf_wp2_app::{Api, BUTTON, CROWN, MSG_MAX, PAUSE, RESUME, TOUCH_DOWN};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const W: i32 = 466;
    const CX: i32 = 233;
    /// Stock vibration motor PWM frequency.
    const HZ: u16 = 31;

    const MSG_TEXT_MAX: usize = 640;
    const MAX_CHUNKS: u8 = 6;
    const APP_MAX: usize = 24;
    const SENDER_MAX: usize = 48;
    const DRAFT_MAX: usize = 240;

    const CONN_MS: u32 = 7_000;
    const PING_MS: u32 = 2_500;
    const CROWN_DWELL: u32 = 900;
    const KEY_FLASH_MS: u32 = 80;

    // ---- palettes (AOI: every theme has a near-black page, layered cards with a visible edge, one accent) ----
    const fn rgb(r: u32, g: u32, b: u32) -> u16 {
        (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16
    }
    const fn rgb24(v: u32) -> u16 {
        rgb((v >> 16) & 255, (v >> 8) & 255, v & 255)
    }

    #[derive(Clone, Copy)]
    struct Pal {
        bg: u16,
        card: u16,
        card2: u16,
        card3: u16,
        edge: u16,
        ring: u16,
        accent: u16,
        accent_hi: u16,
        accent_dk: u16,
        on_accent: u16,
        text: u16,
        dim: u16,
    }

    #[allow(clippy::too_many_arguments)]
    const fn pal(
        bg: u32,
        card: u32,
        card2: u32,
        card3: u32,
        edge: u32,
        ring: u32,
        accent: u32,
        accent_hi: u32,
        accent_dk: u32,
        on_accent: u32,
        dim: u32,
    ) -> Pal {
        Pal {
            bg: rgb24(bg),
            card: rgb24(card),
            card2: rgb24(card2),
            card3: rgb24(card3),
            edge: rgb24(edge),
            ring: rgb24(ring),
            accent: rgb24(accent),
            accent_hi: rgb24(accent_hi),
            accent_dk: rgb24(accent_dk),
            on_accent: rgb24(on_accent),
            text: 0xFFFF,
            dim: rgb24(dim),
        }
    }

    /// The six colour themes, in the same order as the phone app and proto::SET.
    static PALS: [Pal; 6] = [
        // 0 «شب» Midnight: deep navy black with the orange accent.
        pal(0x05060A, 0x13151E, 0x1E212E, 0x303544, 0x2E3244, 0x15171F, 0xFF6A00, 0xFFA54F, 0x6E2C08, 0x100A04, 0x9CA2B2),
        // 1 «اقیانوس» Ocean: blue accent.
        pal(0x030811, 0x0C1828, 0x14263E, 0x223C5C, 0x203856, 0x0A1420, 0x28AAFF, 0x78D2FF, 0x0E4878, 0x040C14, 0x93A6BE),
        // 2 «زمرد» Emerald: green accent.
        pal(0x040A08, 0x0E1C18, 0x162E26, 0x24483A, 0x204034, 0x0B1612, 0x28DC82, 0x78F0B4, 0x0C5C36, 0x04100A, 0x92B2A6),
        // 3 «بنفش» Violet: purple accent.
        pal(0x080510, 0x18122A, 0x281E44, 0x3E3064, 0x382C5C, 0x130E20, 0xAA78FF, 0xD2B4FF, 0x523296, 0x0A0620, 0xA9A0C2),
        // 4 «غروب» Sunset: rose accent.
        pal(0x0C0608, 0x201216, 0x341E24, 0x52323A, 0x48303A, 0x1A0E12, 0xFF5A6E, 0xFF96A0, 0x822434, 0x120608, 0xBDA0A6),
        // 5 «مونو» Mono: white accent on charcoal.
        pal(0x060607, 0x18181A, 0x26262A, 0x3C3C42, 0x34343A, 0x101012, 0xF0F0F5, 0xFFFFFF, 0x606068, 0x0C0C0E, 0xA0A0A8),
    ];

    fn pal_of(st: &State) -> &'static Pal {
        &PALS[(st.theme as usize) % PALS.len()]
    }

    // Fixed status colours (same in every theme) and messenger brand dots.
    const GREEN: u16 = rgb(48, 209, 88);
    const RED: u16 = rgb(255, 72, 72);
    const TG_BLUE: u16 = rgb(64, 170, 255);
    const IG_PINK: u16 = rgb(236, 98, 164);
    const SMS_YELLOW: u16 = rgb(255, 190, 64);
    const DISCORD: u16 = rgb(130, 140, 255);

    // ---- main screen geometry (round 466 px panel) ----
    const CLOCK_Y: i32 = 26;
    const PILL_Y: i32 = 62;
    const PILL_H: i32 = 30;
    const NAV_Y: i32 = 62;
    const NAV_W: i32 = 34;
    const NAV_H: i32 = 30;
    const NAV_L_X: i32 = 82;
    const NAV_R_X: i32 = 350;
    const CARD_X: i32 = 48;
    const CARD_Y: i32 = 98;
    const CARD_W: i32 = 370;
    const CARD_H: i32 = 128;
    const TEXT_L: i32 = 74;
    const TEXT_R: i32 = 390;
    const TEXT_TOP: i32 = 102;
    const TEXT_LINES: usize = 4;
    const TYPE_Y: i32 = 234;
    const TYPE_W: i32 = 220;
    const TYPE_H: i32 = 52;
    const CHIP_W: i32 = 116;
    const CHIP_H: i32 = 36;
    const CHIP_X0: i32 = 53;
    const CHIP_Y0: i32 = 294;
    const CHIP_GX: i32 = 6;
    const CHIP_GY: i32 = 6;
    const FOOT_Y: i32 = 380;
    const FOOT_W: i32 = 36;
    const FOOT_H: i32 = 30;
    const GEAR_X: i32 = 100;
    const HIST_BTN_X: i32 = 330;

    // ---- alert screen geometry ----
    const AL_TAG_CY: i32 = 40;
    const AL_AV_Y: i32 = 94;
    const AL_AV_R: i32 = 34;
    const AL_NAME_Y: i32 = 126;
    const AL_SUB_Y: i32 = 164;
    const AL_CARD_X: i32 = 58;
    const AL_CARD_Y: i32 = 194;
    const AL_CARD_W: i32 = 350;
    const AL_CARD_H: i32 = 94;
    const AL_TEXT_L: i32 = 80;
    const AL_TEXT_R: i32 = 386;
    const AL_TEXT_W: i32 = 306;
    const AL_TEXT_TOP: i32 = 197;
    const AL_CHIP_Y: i32 = 296;
    const AL_BTN_L_X: i32 = 81;
    const AL_BTN_R_X: i32 = 241;
    const AL_BTN_Y: i32 = 342;
    const AL_BTN_W: i32 = 144;
    const AL_BTN_H: i32 = 46;
    const KEY_ALERT_KB: i32 = 301;
    const KEY_ALERT_SHOW: i32 = 302;
    const KEY_ALERT_CHIP0: i32 = 310;

    // ---- history screen geometry ----
    const HS_TITLE_Y: i32 = 22;
    const HS_SUB_Y: i32 = 60;
    const HS_VIEW_Y: i32 = 96;
    const HS_CARD_X: i32 = 64;
    const HS_CARD_W: i32 = 338;
    const HS_CARD_H: i32 = 58;
    const HS_STEP: i32 = 64;
    const HS_VIS: usize = 4;

    // ---- settings screen geometry ----
    const ST_TITLE_Y: i32 = 22;
    const ST_LABEL_Y: i32 = 70;
    const ST_SW_Y: i32 = 104;
    const ST_SW_R: i32 = 15;
    const ST_SW_SP: i32 = 44;
    const ST_ROW_X: i32 = 96;
    const ST_ROW_W: i32 = 274;
    const ST_ROW_H: i32 = 54;
    const ST_ROW1_Y: i32 = 150;
    const ST_TOG_X: i32 = 108;
    const ST_TOG_W: i32 = 104;
    const ST_TOG_H: i32 = 32;
    const ST_FOOT_Y: i32 = 288;

    // ---- composer geometry ----
    const TABS_Y: i32 = 154;
    const TAB_W: i32 = 88;
    const TAB_H: i32 = 36;
    const TAB_STEP: i32 = 88;
    const NUM_COLS: usize = 5;
    const NUM_W: i32 = 52;
    const NUM_X0: i32 = 91;
    const NUM_STEP_X: i32 = 58;
    const KEY_W: i32 = 44;
    const KEY_H: i32 = 38;
    const KEY_X0: i32 = 46;
    const KEY_Y0: i32 = 198;
    const KEY_STEP_X: i32 = 47;
    const KEY_STEP_Y: i32 = 42;
    const BOT_Y: i32 = 368;
    const BOT_H: i32 = 38;
    const BACK_X: i32 = 84;
    const BACK_W: i32 = 82;
    const SPACE_X: i32 = 172;
    const SPACE_W: i32 = 118;
    const SEND_X: i32 = 296;
    const SEND_W: i32 = 88;
    const KEY_BACK: i32 = 100;
    const KEY_SPACE: i32 = 101;
    const KEY_SEND: i32 = 102;
    // QWERTY geometry: 10 / 9 / 8 / 5 keys, wider than the Persian grid so each row fits the round screen.
    const QW_KEY_W: i32 = 40;
    const QW_STEP: i32 = 44;
    const QW_ROW_X0: [i32; 4] = [15, 37, 59, 0];
    const QW_PUNC_X0: i32 = 97;
    const QW_PUNC_STEP: i32 = 56;
    const QW_PUNC_W: i32 = 48;
    const KEY_QW_SHIFT: i32 = 90;
    const KEY_DIGIT0: i32 = 150;
    const KEY_EMOJI0: i32 = 200;
    const EMO_X0: i32 = 87;
    const EMO_Y0: i32 = 214;
    const EMO_CELL: i32 = 64;
    const EMO_STEP: i32 = 76;
    const DIGIT_KEYS: [[char; NUM_COLS]; 4] = [
        ['۱', '۲', '۳', '۴', '۵'],
        ['۶', '۷', '۸', '۹', '۰'],
        ['1', '2', '3', '4', '5'],
        ['6', '7', '8', '9', '0'],
    ];

    const QUICK_N: usize = 6;
    const HIST_MAX: usize = 6;
    /// Longest custom quick reply the phone may send (`Q|<lang>|i|<text>`).
    const Q_TEXT_MAX: usize = 44;
    /// Quick-reply slots: 0..6, the six replies of the language chosen on the phone.
    const Q_SLOTS: usize = proto::CHIP_SLOTS;
    /// Phone-rendered UI label cache (for languages the watch fonts cannot draw).
    const LB_SLOTS: usize = proto::LBL_SLOTS;
    const LB_MAX: usize = proto::LBL_MAX;
    const LB_CHUNK: usize = proto::LBL_CHUNK;
    /// UI language ids: 0 Persian and 1 English are drawn with the watch fonts; 2..=15 come from the phone.
    const L_FA: u8 = proto::LANG_FA;
    const L_EN: u8 = proto::LANG_EN;
    /// Line height of the phone-rendered message bitmap (matches BODY.line_h).
    const BMP_LINE_H: i32 = 30;
    /// Pixel width and height of a phone-rendered quick-reply chip bitmap.
    const CHIP_BMP_W: i32 = 104;
    const CHIP_BMP_H: i32 = 28;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Screen {
        Main,
        Composer,
        /// Full-screen alert for a new message: sender, text, quick replies and the reply buttons.
        Alert,
        History,
        Settings,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        Fa,
        Latin,
        Digits,
        Emoji,
    }

    /// One message kept in the in-app history (newest last).
    #[derive(Clone, Copy)]
    struct Hist {
        text: [u8; MSG_TEXT_MAX],
        tlen: u16,
        app: [u8; APP_MAX],
        alen: u8,
        sender: [u8; SENDER_MAX],
        slen: u8,
        id: u8,
        /// The phone also sent a rendered bitmap of this message's text (a language the watch fonts lack).
        bmp: bool,
    }

    impl Hist {
        const EMPTY: Hist = Hist {
            text: [0; MSG_TEXT_MAX],
            tlen: 0,
            app: [0; APP_MAX],
            alen: 0,
            sender: [0; SENDER_MAX],
            slen: 0,
            id: 0,
            bmp: false,
        };
    }

    struct State {
        sc: Scratch,
        // current message
        text: [u8; MSG_TEXT_MAX],
        text_len: usize,
        has_msg: bool,
        msg_id: u8,
        app: [u8; APP_MAX],
        app_len: usize,
        sender: [u8; SENDER_MAX],
        sender_len: usize,
        // reassembly of the incoming message
        rx_text: [u8; MSG_TEXT_MAX],
        rx_len: usize,
        rx_id: u8,
        rx_total: u8,
        rx_have: u8,
        rx_done: bool,
        rx_app: [u8; APP_MAX],
        rx_app_len: usize,
        rx_sender: [u8; SENDER_MAX],
        rx_sender_len: usize,
        // screen state
        screen: Screen,
        tab: Tab,
        scroll: usize,
        lines_total: usize,
        overflow: bool,
        sel: usize,
        crown_at: Option<u32>,
        crown_started: u32,
        pressed_key: i32,
        pressed_until: Option<u32>,
        card_flash_until: Option<u32>,
        hist_scroll: usize,
        // toast (the label id of the message, 0 = none)
        toast: u8,
        toast_dot: u16,
        toast_until: Option<u32>,
        // draft reply
        draft: [u8; DRAFT_MAX],
        draft_len: usize,
        // options
        /// Chosen language id: 0 Persian, 1 English, 2..=15 a phone-rendered language.
        lang: u8,
        shift: bool,
        theme: u8,
        vib: bool,
        /// Minutes since midnight (0xFFFF = no clock yet) and the hour/minute of the last draw.
        clock_min: u16,
        clock_h: u8,
        clock_m: u8,
        // history of the last messages (ring buffer) and how many messages back the user is looking
        hist: [Hist; HIST_MAX],
        hist_n: usize,
        hist_next: usize,
        view_back: usize,
        /// The last completed message was new (not a re-send after RESUME): the alert screen may open.
        fresh: bool,
        // quick replies of the chosen language from the phone (len 0 = built-in for fa/en, empty otherwise)
        q_custom: [[u8; Q_TEXT_MAX]; Q_SLOTS],
        q_len: [u8; Q_SLOTS],
        // phone-rendered bitmaps for text the watch fonts cannot draw (any language)
        bmp: [u8; proto::BMP_LEN],
        bmp_lines: u8,
        bmp_id: u8,
        bmp_has: bool,
        /// Message id whose bitmap the user is waiting for (history view), and when to ask again.
        bmp_want: u8,
        bmp_req_at: Option<u32>,
        /// The image block being received (in order); 0xFF = none.
        img_kind: u8,
        img_slot: u8,
        img_lines: u8,
        img_total: u8,
        img_next: u8,
        img_off: usize,
        /// Quick-reply chip bitmaps (slot = index) and which slots have one.
        q_bmp: [[u8; proto::CHIP_BMP_LEN]; Q_SLOTS],
        q_bmp_mask: u8,
        /// Phone-rendered UI labels (for a language the watch fonts cannot draw): cache and in-flight request.
        lb_data: [[u8; LB_MAX]; LB_SLOTS],
        lb_id: [u8; LB_SLOTS],
        lb_w: [u8; LB_SLOTS],
        lb_h: [u8; LB_SLOTS],
        lb_next: u8,
        lb_fill: u8,
        lb_fill_id: u8,
        lb_fill_w: u8,
        lb_fill_h: u8,
        lb_fill_total: u8,
        lb_fill_next: u8,
        lb_tries: u8,
        /// Label ids the current screen needs but the cache does not have (bit `id`).
        lb_need: u32,
        lb_req_at: Option<u32>,
        // phone link
        rx_seen: bool,
        last_rx: u32,
        ping_at: Option<u32>,
        conn_shown: bool,
        // vibration
        buzz_until: Option<u32>,
        dirty: bool,
    }

    impl State {
        const fn new() -> State {
            State {
                sc: Scratch::new(),
                text: [0; MSG_TEXT_MAX],
                text_len: 0,
                has_msg: false,
                msg_id: 0,
                app: [0; APP_MAX],
                app_len: 0,
                sender: [0; SENDER_MAX],
                sender_len: 0,
                rx_text: [0; MSG_TEXT_MAX],
                rx_len: 0,
                rx_id: 0,
                rx_total: 0,
                rx_have: 0,
                rx_done: false,
                rx_app: [0; APP_MAX],
                rx_app_len: 0,
                rx_sender: [0; SENDER_MAX],
                rx_sender_len: 0,
                screen: Screen::Main,
                tab: Tab::Fa,
                lang: L_FA,
                shift: false,
                theme: 0,
                vib: true,
                clock_min: 0xFFFF,
                clock_h: 0,
                clock_m: 0,
                hist: [Hist::EMPTY; HIST_MAX],
                hist_n: 0,
                hist_next: 0,
                view_back: 0,
                fresh: false,
                q_custom: [[0; Q_TEXT_MAX]; Q_SLOTS],
                q_len: [0; Q_SLOTS],
                bmp: [0; proto::BMP_LEN],
                bmp_lines: 0,
                bmp_id: 0,
                bmp_has: false,
                bmp_want: 0,
                bmp_req_at: None,
                img_kind: 0xFF,
                img_slot: 0,
                img_lines: 0,
                img_total: 0,
                img_next: 0,
                img_off: 0,
                q_bmp: [[0; proto::CHIP_BMP_LEN]; Q_SLOTS],
                q_bmp_mask: 0,
                lb_data: [[0; LB_MAX]; LB_SLOTS],
                lb_id: [0xFF; LB_SLOTS],
                lb_w: [0; LB_SLOTS],
                lb_h: [0; LB_SLOTS],
                lb_next: 0,
                lb_fill: 0xFF,
                lb_fill_id: 0xFF,
                lb_fill_w: 0,
                lb_fill_h: 0,
                lb_fill_total: 0,
                lb_fill_next: 0,
                lb_tries: 0,
                lb_need: 0,
                lb_req_at: None,
                scroll: 0,
                lines_total: 0,
                overflow: false,
                sel: 0,
                crown_at: None,
                crown_started: 0,
                pressed_key: -1,
                pressed_until: None,
                card_flash_until: None,
                hist_scroll: 0,
                toast: 0,
                toast_dot: 0,
                toast_until: None,
                draft: [0; DRAFT_MAX],
                draft_len: 0,
                rx_seen: false,
                last_rx: 0,
                ping_at: None,
                conn_shown: false,
                buzz_until: None,
                dirty: true,
            }
        }
    }

    static mut STATE: State = State::new();

    // ---- small drawing helpers (integer only) ----

    fn isqrt(n: u32) -> u32 {
        let mut x = 0u32;
        while (x + 1) * (x + 1) <= n {
            x += 1;
        }
        x
    }

    fn round_rect(api: &Api, x: i32, y: i32, w: i32, h: i32, r: i32, color: u16) {
        let r = r.min(w / 2).min(h / 2);
        if r <= 0 {
            rect(api, x, y, w, h, color);
            return;
        }
        for dy in 0..r {
            let d = r - 1 - dy;
            let inside = (r * r - d * d).max(0) as u32;
            let inset = r - isqrt(inside) as i32;
            let ww = w - 2 * inset;
            if ww > 0 {
                rect(api, x + inset, y + dy, ww, 1, color);
                rect(api, x + inset, y + h - 1 - dy, ww, 1, color);
            }
        }
        if h > 2 * r {
            rect(api, x, y + r, w, h - 2 * r, color);
        }
    }

    fn circle(api: &Api, cx: i32, cy: i32, r: i32, color: u16) {
        let rr = (r * r).max(0) as u32;
        for dy in -r..=r {
            let inside = rr.saturating_sub((dy * dy) as u32);
            let half = isqrt(inside) as i32;
            rect(api, cx - half, cy + dy, half * 2 + 1, 1, color);
        }
    }

    fn hit(x: i32, y: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
        x >= rx && x < rx + rw && y >= ry && y < ry + rh
    }

    fn due(now: u32, at: u32) -> bool {
        now.wrapping_sub(at) as i32 >= 0
    }

    /// Thin ring of `t` pixels at radius `r`: the subtle watch-dial frame around the page.
    fn ring(api: &Api, cx: i32, cy: i32, r: i32, t: i32, color: u16) {
        let ri = (r - t).max(0);
        for dy in -r..=r {
            let ho = isqrt(((r * r - dy * dy).max(0)) as u32) as i32;
            if dy.abs() <= ri {
                let hi = isqrt(((ri * ri - dy * dy).max(0)) as u32) as i32;
                let w = ho - hi;
                if w > 0 {
                    rect(api, cx - ho, cy + dy, w, 1, color);
                    rect(api, cx + hi + 1, cy + dy, w, 1, color);
                }
            } else {
                rect(api, cx - ho, cy + dy, ho * 2 + 1, 1, color);
            }
        }
    }

    /// Chevron arrow for the history buttons, pointing left or right.
    fn draw_chevron(api: &Api, cx: i32, cy: i32, left: bool, color: u16) {
        for i in 0..7i32 {
            let x = if left { cx + 3 - i } else { cx - 3 + i };
            rect(api, x - 1, cy - 7 + i, 3, 2, color);
            rect(api, x - 1, cy + 6 - i, 3, 2, color);
        }
    }

    /// Keyboard icon, 26x20 pixels: a rounded frame with rows of keys and a space bar.
    fn draw_kb_icon(api: &Api, x: i32, y: i32, color: u16, bg: u16, bar: u16) {
        round_rect(api, x, y, 26, 20, 4, color);
        round_rect(api, x + 2, y + 2, 22, 16, 2, bg);
        for row in 0..2i32 {
            for c in 0..5i32 {
                rect(api, x + 4 + c * 4, y + 5 + row * 4, 3, 3, color);
            }
        }
        rect(api, x + 4, y + 13, 3, 3, color);
        rect(api, x + 8, y + 13, 3, 3, color);
        rect(api, x + 12, y + 13, 11, 3, bar);
    }

    /// Settings icon: three sliders on a 22x18 box centred at (cx, cy).
    fn draw_sliders_icon(api: &Api, cx: i32, cy: i32, color: u16, knob: u16) {
        for (i, kx) in [(-4i32), 4, -1].into_iter().enumerate() {
            let y = cy - 6 + i as i32 * 6;
            rect(api, cx - 11, y - 1, 22, 2, color);
            circle(api, cx + kx, y, 3, knob);
        }
    }

    /// History icon: a bullet list on a 22x18 box centred at (cx, cy).
    fn draw_list_icon(api: &Api, cx: i32, cy: i32, color: u16) {
        for i in 0..3i32 {
            let y = cy - 6 + i * 6;
            circle(api, cx - 9, y, 2, color);
            rect(api, cx - 4, y - 1, 14, 2, color);
        }
    }

    fn draw_emoji(api: &Api, idx: usize, x: i32, y: i32) {
        let em = &EMOJIS[idx];
        for row in 0..32usize {
            let mut col = 0usize;
            while col < 32 {
                let p = row * 32 + col;
                let v = (em.bits[p >> 2] >> (6 - 2 * (p & 3))) & 3;
                let start = col;
                while col < 32 {
                    let q = row * 32 + col;
                    if (em.bits[q >> 2] >> (6 - 2 * (q & 3))) & 3 != v {
                        break;
                    }
                    col += 1;
                }
                if v != 0 {
                    rect(api, x + start as i32, y + row as i32, (col - start) as i32, 1, em.pal[(v - 1) as usize]);
                }
            }
        }
    }

    /// Draws a 1-bit bitmap (MSB first, `row_bytes` bytes per row) as `rows` one-pixel runs in `color`.
    #[allow(clippy::too_many_arguments)]
    fn draw_mask(api: &Api, x: i32, y: i32, bits: &[u8], row_bytes: usize, w: i32, first_row: usize, rows: usize, color: u16) {
        for r in 0..rows {
            let base = (first_row + r) * row_bytes;
            if base + row_bytes > bits.len() {
                break;
            }
            let row = &bits[base..base + row_bytes];
            let mut c = 0i32;
            while c < w {
                let on = (row[(c >> 3) as usize] >> (7 - (c & 7))) & 1 != 0;
                if !on {
                    c += 1;
                    continue;
                }
                let start = c;
                c += 1;
                while c < w && (row[(c >> 3) as usize] >> (7 - (c & 7))) & 1 != 0 {
                    c += 1;
                }
                rect(api, x + start, y + r as i32, c - start, 1, color);
            }
        }
    }

    /// Draws quick-reply chip `i`'s label: the phone's bitmap when there is one (any language), else the watch font.
    fn draw_chip_text(api: &Api, st: &mut State, i: usize, x: i32, y: i32, label: &str, color: u16) {
        let slot = i;
        if slot < Q_SLOTS && st.q_bmp_mask & (1u8 << slot as u8) != 0 {
            draw_mask(
                api,
                x + (CHIP_W - CHIP_BMP_W) / 2,
                y + (CHIP_H - CHIP_BMP_H) / 2,
                &st.q_bmp[slot],
                proto::CHIP_BMP_ROW,
                CHIP_BMP_W,
                0,
                CHIP_BMP_H as usize,
                color,
            );
        } else {
            st.sc.centered(api, x + CHIP_W / 2, y + CHIP_H / 2 - BODY.vc, label, color, CHIP_W - 12, &BODY);
        }
    }

    fn app_label<'a>(app: &'a str, lang: u8) -> &'a str {
        if app.is_empty() {
            return "";
        }
        let en = !is_fa(lang);
        if app.eq_ignore_ascii_case("telegram") || app.eq_ignore_ascii_case("tg") {
            if en { "Telegram" } else { "تلگرام" }
        } else if app.eq_ignore_ascii_case("whatsapp") || app.eq_ignore_ascii_case("wa") {
            if en { "WhatsApp" } else { "واتساپ" }
        } else if app.eq_ignore_ascii_case("sms") || app.eq_ignore_ascii_case("messages") {
            if en { "SMS" } else { "پیامک" }
        } else if app.eq_ignore_ascii_case("instagram") || app.eq_ignore_ascii_case("ig") {
            if en { "Instagram" } else { "اینستاگرام" }
        } else if app.eq_ignore_ascii_case("messenger") {
            if en { "Messenger" } else { "مسنجر" }
        } else if app.eq_ignore_ascii_case("discord") {
            if en { "Discord" } else { "دیسکورد" }
        } else if app.eq_ignore_ascii_case("x") || app.eq_ignore_ascii_case("twitter") {
            if en { "X" } else { "ایکس" }
        } else {
            app
        }
    }

    /// Brand colour of the app a message came from (the dot next to its name); other apps take the accent.
    fn app_color(app: &str, p: &Pal) -> u16 {
        if app.eq_ignore_ascii_case("telegram") || app.eq_ignore_ascii_case("tg") {
            TG_BLUE
        } else if app.eq_ignore_ascii_case("whatsapp") || app.eq_ignore_ascii_case("wa") {
            GREEN
        } else if app.eq_ignore_ascii_case("instagram") || app.eq_ignore_ascii_case("ig") {
            IG_PINK
        } else if app.eq_ignore_ascii_case("sms") || app.eq_ignore_ascii_case("messages") {
            SMS_YELLOW
        } else if app.eq_ignore_ascii_case("discord") {
            DISCORD
        } else {
            p.accent
        }
    }

    fn is_fa(lang: u8) -> bool {
        lang == L_FA
    }

    fn is_en(lang: u8) -> bool {
        lang == L_EN
    }

    /// True for a language the watch fonts can draw themselves (Persian, English).
    fn builtin_lang(lang: u8) -> bool {
        lang <= L_EN
    }

    /// Right-to-left languages: Persian and Arabic (id 5 on the phone).
    fn is_rtl(lang: u8) -> bool {
        lang == L_FA || lang == 5
    }

    /// Placeholder sender name for a message without one.
    fn unknown_label(lang: u8) -> &'static str {
        if is_fa(lang) {
            "ناشناس"
        } else if is_en(lang) {
            "Unknown"
        } else {
            "?"
        }
    }

    fn quick_builtin(lang: u8, i: usize) -> &'static str {
        if is_fa(lang) {
            QUICK_FA[i]
        } else if is_en(lang) {
            QUICK_EN[i]
        } else {
            ""
        }
    }

    /// Copies quick reply `i` of the current language (custom from the phone, else built-in) into `buf`.
    fn quick_copy(st: &State, i: usize, buf: &mut [u8; Q_TEXT_MAX]) -> usize {
        let slot = i.min(Q_SLOTS - 1);
        let n = (st.q_len[slot] as usize).min(Q_TEXT_MAX);
        if n > 0 {
            buf[..n].copy_from_slice(&st.q_custom[slot][..n]);
            n
        } else {
            let s = quick_builtin(st.lang, slot);
            let n = s.len().min(Q_TEXT_MAX);
            buf[..n].copy_from_slice(&s.as_bytes()[..n]);
            n
        }
    }

    // ---- phone-rendered UI labels (language ids 2..=15) ----

    fn lb_find(st: &State, id: u8) -> Option<usize> {
        let mut i = 0;
        while i < LB_SLOTS {
            if st.lb_id[i] == id {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn lb_width(st: &State, id: u8) -> Option<i32> {
        lb_find(st, id).map(|s| st.lb_w[s] as i32)
    }

    fn lb_want(st: &mut State, id: u8) {
        if !builtin_lang(st.lang) && (id as u32) < 32 {
            st.lb_need |= 1u32 << id;
        }
    }

    /// Draws label `id` with its top-left corner at (x, y); returns its width (0 while it is being fetched).
    fn lb_draw_at(api: &Api, st: &mut State, id: u8, x: i32, y: i32, color: u16) -> i32 {
        if let Some(s) = lb_find(st, id) {
            let w = st.lb_w[s] as i32;
            draw_mask(api, x, y, &st.lb_data[s], (w as usize + 7) / 8, w, 0, st.lb_h[s] as usize, color);
            w
        } else {
            lb_want(st, id);
            0
        }
    }

    /// Draws a UI text centred at `cx`, top at `y`: the watch font for Persian/English, else the phone's label.
    #[allow(clippy::too_many_arguments)]
    fn ui_centered(
        api: &Api,
        st: &mut State,
        id: u8,
        fa: &str,
        en: &str,
        cx: i32,
        y: i32,
        color: u16,
        max_w: i32,
        font: &'static Font,
    ) {
        if is_fa(st.lang) {
            st.sc.centered(api, cx, y, fa, color, max_w, font);
        } else if is_en(st.lang) {
            st.sc.centered(api, cx, y, en, color, max_w, font);
        } else {
            let x = cx - lb_width(st, id).unwrap_or(0) / 2;
            let _ = lb_draw_at(api, st, id, x, y, color);
        }
    }

    /// Right-aligned UI text ending at `x_right`.
    #[allow(clippy::too_many_arguments)]
    fn ui_right(
        api: &Api,
        st: &mut State,
        id: u8,
        fa: &str,
        en: &str,
        x_right: i32,
        y: i32,
        color: u16,
        max_w: i32,
        font: &'static Font,
    ) {
        if is_fa(st.lang) {
            st.sc.right(api, x_right, y, fa, color, max_w, font);
        } else if is_en(st.lang) {
            st.sc.right(api, x_right, y, en, color, max_w, font);
        } else {
            let x = x_right - lb_width(st, id).unwrap_or(0);
            let _ = lb_draw_at(api, st, id, x, y, color);
        }
    }

    /// The text of a toast label (6..=9) for Persian and English; "" for phone-rendered languages.
    fn toast_builtin(st: &State, id: u8) -> &'static str {
        if is_fa(st.lang) {
            match id {
                proto::LB_SENT => "ارسال شد",
                proto::LB_NOT_SENT => "ارسال نشد",
                proto::LB_NOTHING_SEND => "متنی برای ارسال نیست",
                _ => "پیامی برای پاسخ نیست",
            }
        } else if is_en(st.lang) {
            match id {
                proto::LB_SENT => "Sent",
                proto::LB_NOT_SENT => "Not sent",
                proto::LB_NOTHING_SEND => "Nothing to send",
                _ => "No message to reply to",
            }
        } else {
            ""
        }
    }

    fn lb_reset(st: &mut State) {
        st.lb_id = [0xFF; LB_SLOTS];
        st.lb_fill = 0xFF;
        st.lb_need = 0;
        st.lb_req_at = None;
    }

    /// Appends `v` in Persian digits (U+06F0..) to `buf`.
    fn push_num_fa(buf: &mut [u8], mut n: usize, mut v: u32) -> usize {
        let mut tmp = [0u8; 10];
        let mut k = 0usize;
        loop {
            tmp[k] = 0xB0 + (v % 10) as u8;
            k += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while k > 0 && n + 2 <= buf.len() {
            k -= 1;
            buf[n] = 0xDB; // U+06Fx is 0xDB 0xB0+digit in UTF-8
            buf[n + 1] = tmp[k];
            n += 2;
        }
        n
    }

    /// Appends `v` in ASCII digits to `buf`.
    fn push_num_en(buf: &mut [u8], mut n: usize, mut v: u32) -> usize {
        let mut tmp = [0u8; 10];
        let mut k = 0usize;
        loop {
            tmp[k] = b'0' + (v % 10) as u8;
            k += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while k > 0 && n < buf.len() {
            k -= 1;
            buf[n] = tmp[k];
            n += 1;
        }
        n
    }

    fn push_num(buf: &mut [u8], n: usize, v: u32, lang: u8) -> usize {
        if is_fa(lang) { push_num_fa(buf, n, v) } else { push_num_en(buf, n, v) }
    }

    fn push_str(buf: &mut [u8], mut n: usize, s: &str) -> usize {
        for &b in s.as_bytes() {
            if n < buf.len() {
                buf[n] = b;
                n += 1;
            }
        }
        n
    }

    /// Keeps a finished message in the history ring and resets the view to it. False when it is the same as the
    /// newest entry (the phone re-sends the last message on CMD:SYNC after RESUME).
    fn push_hist(st: &mut State) -> bool {
        if st.hist_n > 0 {
            let last = (st.hist_next + HIST_MAX - 1) % HIST_MAX;
            let h = &st.hist[last];
            if h.id == st.msg_id
                && h.tlen as usize == st.text_len
                && h.alen as usize == st.app_len
                && h.slen as usize == st.sender_len
                && h.text[..st.text_len] == st.text[..st.text_len]
                && h.app[..st.app_len] == st.app[..st.app_len]
                && h.sender[..st.sender_len] == st.sender[..st.sender_len]
            {
                st.view_back = 0;
                return false;
            }
        }
        let slot = st.hist_next % HIST_MAX;
        {
            let h = &mut st.hist[slot];
            let n = st.text_len.min(MSG_TEXT_MAX);
            h.text[..n].copy_from_slice(&st.text[..n]);
            h.tlen = n as u16;
            let n = st.app_len.min(APP_MAX);
            h.app[..n].copy_from_slice(&st.app[..n]);
            h.alen = n as u8;
            let n = st.sender_len.min(SENDER_MAX);
            h.sender[..n].copy_from_slice(&st.sender[..n]);
            h.slen = n as u8;
            h.id = st.msg_id;
            h.bmp = false;
        }
        st.hist_next = (st.hist_next + 1) % HIST_MAX;
        if st.hist_n < HIST_MAX {
            st.hist_n += 1;
        }
        st.view_back = 0;
        true
    }

    /// Shows the message `back` steps before the newest one (0 = newest).
    fn show_history(st: &mut State, back: usize) {
        if st.hist_n == 0 || back >= st.hist_n {
            return;
        }
        let slot = (st.hist_next + HIST_MAX - 1 - back) % HIST_MAX;
        let h = &st.hist[slot];
        let has_bmp = h.bmp;
        let n = (h.tlen as usize).min(MSG_TEXT_MAX);
        st.text[..n].copy_from_slice(&h.text[..n]);
        st.text_len = n;
        let n = (h.alen as usize).min(APP_MAX);
        st.app[..n].copy_from_slice(&h.app[..n]);
        st.app_len = n;
        let n = (h.slen as usize).min(SENDER_MAX);
        st.sender[..n].copy_from_slice(&h.sender[..n]);
        st.sender_len = n;
        st.msg_id = h.id;
        st.has_msg = true;
        st.view_back = back;
        st.scroll = 0;
        st.crown_at = None;
        // The bitmap buffer holds only the newest message: an older message's bitmap is asked from the phone.
        st.bmp_has = has_bmp && st.bmp_id == st.msg_id;
        st.bmp_want = if has_bmp && !st.bmp_has { st.msg_id } else { 0 };
        st.bmp_req_at = None;
        st.img_kind = 0xFF;
        st.dirty = true;
    }

    // ---- options, clock, haptics, toasts, sending ----

    fn save_cfg(api: &Api, st: &State) {
        let c = Cfg { theme: st.theme, vib: st.vib, lang: st.lang };
        let _ = api.save(&proto::encode_cfg(c));
    }

    fn load_cfg(api: &Api, st: &mut State) {
        let mut buf = [0u8; 16];
        let n = api.load(&mut buf);
        let cfg = if n > 0 { proto::decode_cfg(&buf[..n as usize]) } else { Cfg::DEFAULT };
        st.theme = cfg.theme;
        st.vib = cfg.vib;
        st.lang = cfg.lang;
        st.tab = if is_fa(cfg.lang) { Tab::Fa } else { Tab::Latin };
    }

    /// Reads the watch clock; true when the minute changed (so the main screen must redraw).
    fn refresh_clock(api: &Api, st: &mut State) -> bool {
        let Some(t) = api.time() else {
            return false;
        };
        let m = (t.hour as u16) * 60 + t.minute as u16;
        if m != st.clock_min {
            st.clock_min = m;
            st.clock_h = t.hour;
            st.clock_m = t.minute;
            return true;
        }
        false
    }

    fn buzz(api: &Api, st: &mut State, now: u32, duty: u16, ms: u32) {
        if !st.vib {
            return;
        }
        if api.vibrate(duty, HZ) == 0 {
            st.buzz_until = Some(now.wrapping_add(ms));
        }
    }

    fn tick(api: &Api, st: &mut State, now: u32) {
        buzz(api, st, now, 260, 16);
    }

    fn show_toast(st: &mut State, now: u32, label: u8, dot: u16) {
        st.toast = label;
        st.toast_dot = dot;
        st.toast_until = Some(now.wrapping_add(if dot == RED { 2_400 } else { 1_700 }));
        st.dirty = true;
    }

    fn send_text_reply(api: &Api, st: &mut State, now: u32, text: &str) -> bool {
        if !st.has_msg || st.msg_id == 0 {
            show_toast(st, now, proto::LB_NO_MSG_REPLY, pal_of(st).accent);
            return false;
        }
        if text.is_empty() {
            show_toast(st, now, proto::LB_NOTHING_SEND, pal_of(st).accent);
            return false;
        }
        let ok = proto::for_each_reply_frame(text, st.msg_id, |frame| api.send(frame) >= 0);
        if ok {
            show_toast(st, now, proto::LB_SENT, GREEN);
            buzz(api, st, now, 420, 30);
        } else {
            st.rx_seen = false;
            st.ping_at = Some(now);
            show_toast(st, now, proto::LB_NOT_SENT, RED);
            buzz(api, st, now, 700, 100);
        }
        st.dirty = true;
        ok
    }

    /// Chip index → column: right-to-left languages (Persian, Arabic) put the first chip on the right.
    fn chip_col(i: usize, lang: u8) -> i32 {
        let c = (i % 3) as i32;
        if is_rtl(lang) { 2 - c } else { c }
    }

    // ---- incoming phone frames ----

    fn copy_name(dst: &mut [u8], src: &[u8]) -> usize {
        let Ok(s) = core::str::from_utf8(src) else {
            return 0;
        };
        let mut n = s.len().min(dst.len());
        while n > 0 && !s.is_char_boundary(n) {
            n -= 1;
        }
        dst[..n].copy_from_slice(&s.as_bytes()[..n]);
        n
    }

    /// Adds one `M|...` chunk to the reassembly buffer; true when a complete message is ready.
    fn take_chunk(st: &mut State, id: u8, idx: u8, total: u8, app: &[u8], sender: &[u8], chunk: &[u8]) -> bool {
        if total == 0 || total > MAX_CHUNKS || idx >= total {
            return false;
        }
        if idx == 0 {
            st.rx_id = id;
            st.rx_total = total;
            st.rx_have = 0;
            st.rx_len = 0;
            st.rx_done = false;
            st.rx_app_len = copy_name(&mut st.rx_app, app);
            st.rx_sender_len = copy_name(&mut st.rx_sender, sender);
        } else if st.rx_done || st.rx_id != id || st.rx_total != total || st.rx_have == 0 {
            return false;
        }
        if st.rx_have & (1 << idx) != 0 {
            return false;
        }
        if st.rx_len + chunk.len() > MSG_TEXT_MAX {
            return false;
        }
        st.rx_text[st.rx_len..st.rx_len + chunk.len()].copy_from_slice(chunk);
        st.rx_len += chunk.len();
        st.rx_have |= 1 << idx;
        let full = (1u8 << total) - 1;
        if st.rx_have != full {
            return false;
        }
        st.rx_done = true;
        if core::str::from_utf8(&st.rx_text[..st.rx_len]).is_err() {
            return false;
        }
        let n = st.rx_len;
        st.text[..n].copy_from_slice(&st.rx_text[..n]);
        st.text_len = n;
        let n = st.rx_app_len;
        st.app[..n].copy_from_slice(&st.rx_app[..n]);
        st.app_len = n;
        let n = st.rx_sender_len;
        st.sender[..n].copy_from_slice(&st.rx_sender[..n]);
        st.sender_len = n;
        st.msg_id = id;
        st.has_msg = true;
        // The old bitmap belongs to the previous message; the phone sends a new one right after if needed.
        st.bmp_has = false;
        st.bmp_id = 0;
        st.bmp_lines = 0;
        st.bmp_want = 0;
        st.bmp_req_at = None;
        st.img_kind = 0xFF;
        // Only a message that is not the first one since the app opened, and not a re-send, opens the alert.
        let had_history = st.hist_n > 0;
        st.fresh = push_hist(st) && had_history;
        true
    }

    fn on_frame(api: &Api, st: &mut State, msg: &[u8], now: u32) {
        let frame = proto::parse(msg);
        if matches!(frame, Frame::Unknown) {
            return;
        }
        st.rx_seen = true;
        st.last_rx = now;
        match frame {
            Frame::Pong | Frame::Unknown => {}
            Frame::Msg { id, idx, total, app, sender, chunk } => {
                if take_chunk(st, id, idx, total, app, sender, chunk) {
                    st.scroll = 0;
                    st.sel = 0;
                    st.crown_at = None;
                    st.hist_scroll = 0;
                    st.card_flash_until = Some(now.wrapping_add(700));
                    buzz(api, st, now, 520, 70);
                    // A new message while the main screen is idle: the whole screen becomes the alert.
                    if st.fresh && st.screen == Screen::Main {
                        st.screen = Screen::Alert;
                        st.pressed_key = -1;
                        st.pressed_until = None;
                    }
                    st.dirty = true;
                }
            }
            Frame::Sent { ok, .. } => {
                if ok {
                    if st.toast_until.is_none() {
                        show_toast(st, now, proto::LB_SENT, GREEN);
                    }
                } else {
                    show_toast(st, now, proto::LB_NOT_SENT, RED);
                    buzz(api, st, now, 700, 100);
                }
            }
            Frame::Quick { idx, text } => {
                let slot = idx as usize;
                if slot < Q_SLOTS {
                    let mut n = text.len().min(Q_TEXT_MAX);
                    while n > 0 && core::str::from_utf8(&text[..n]).is_err() {
                        n -= 1;
                    }
                    st.q_custom[slot][..n].copy_from_slice(&text[..n]);
                    st.q_len[slot] = n as u8;
                    // A new label: wait for the matching chip image (if the phone sends one).
                    st.q_bmp_mask &= !(1u8 << slot as u8);
                    st.dirty = true;
                }
            }
            Frame::Lang { id } => {
                if id != st.lang {
                    st.lang = id;
                    lb_reset(st);
                }
                // The phone sends the six quick replies of the new language right after this frame.
                st.q_len = [0; Q_SLOTS];
                st.q_bmp_mask = 0;
                if is_fa(id) {
                    st.tab = Tab::Fa;
                } else if st.tab == Tab::Fa {
                    st.tab = Tab::Latin;
                }
                st.shift = false;
                save_cfg(api, st);
                st.dirty = true;
            }
            Frame::Set { theme, vib } => {
                st.theme = theme.min(THEMES - 1);
                st.vib = vib;
                if !vib {
                    api.vibrate(0, HZ);
                    st.buzz_until = None;
                }
                save_cfg(api, st);
                st.dirty = true;
            }
            Frame::Img { kind, slot, lines, idx, total, chunk } => {
                on_img(st, kind, slot, lines, idx, total, chunk);
            }
            Frame::Label { id, w, h, idx, total, chunk } => {
                on_label(st, id, w, h, idx, total, chunk);
            }
        }
    }

    /// Takes one `IB|...` chunk of a phone-rendered bitmap (frames arrive in order).
    fn on_img(st: &mut State, kind: u8, slot: u8, lines: u8, idx: u8, total: u8, chunk: &[u8]) {
        if idx == 0 {
            let valid = match kind {
                0 => st.has_msg && slot == st.msg_id && (1..=proto::BMP_LINES as u8).contains(&lines),
                1 => (slot as usize) < Q_SLOTS,
                _ => false,
            };
            if !valid {
                st.img_kind = 0xFF;
                return;
            }
            st.img_kind = kind;
            st.img_slot = slot;
            st.img_lines = lines;
            st.img_total = total;
            st.img_next = 0;
            st.img_off = 0;
        } else if st.img_kind != kind || st.img_slot != slot || st.img_total != total || idx != st.img_next {
            st.img_kind = 0xFF;
            return;
        }
        let dst_len = if kind == 0 { proto::BMP_LEN } else { proto::CHIP_BMP_LEN };
        let off = st.img_off;
        if chunk.is_empty() || chunk.len() > dst_len - off {
            st.img_kind = 0xFF;
            return;
        }
        if kind == 0 {
            st.bmp[off..off + chunk.len()].copy_from_slice(chunk);
        } else {
            let s = st.img_slot as usize;
            st.q_bmp[s][off..off + chunk.len()].copy_from_slice(chunk);
        }
        st.img_off += chunk.len();
        st.img_next += 1;
        if st.img_next == st.img_total {
            let complete = st.img_off == dst_len;
            st.img_kind = 0xFF;
            if !complete {
                return;
            }
            if kind == 0 {
                st.bmp_id = slot;
                st.bmp_has = true;
                st.bmp_lines = lines;
                if st.bmp_want == slot {
                    st.bmp_want = 0;
                    st.bmp_req_at = None;
                }
                for h in st.hist.iter_mut() {
                    if h.id == slot {
                        h.bmp = true;
                    }
                }
                st.scroll = 0;
            } else {
                st.q_bmp_mask |= 1u8 << (slot as u8);
            }
            st.dirty = true;
        }
    }

    /// Takes one `LB|...` chunk of a phone-rendered UI label for the label request in flight.
    fn on_label(st: &mut State, id: u8, w: u8, h: u8, idx: u8, total: u8, chunk: &[u8]) {
        let slot = st.lb_fill as usize;
        if st.lb_fill == 0xFF || st.lb_fill_id != id || slot >= LB_SLOTS {
            return;
        }
        if idx == 0 {
            let stride = (w as usize + 7) / 8;
            let bytes = stride * h as usize;
            let expect = bytes.div_ceil(LB_CHUNK);
            if w == 0 || h == 0 || h > 48 || bytes > LB_MAX || expect != total as usize || total > proto::LBL_MAX_CHUNKS {
                st.lb_fill = 0xFF;
                st.lb_req_at = None;
                st.dirty = true;
                return;
            }
            st.lb_fill_w = w;
            st.lb_fill_h = h;
            st.lb_fill_total = total;
            st.lb_fill_next = 0;
        }
        let stride = (st.lb_fill_w as usize + 7) / 8;
        let bytes = stride * st.lb_fill_h as usize;
        let off = idx as usize * LB_CHUNK;
        if idx != st.lb_fill_next
            || st.lb_fill_next >= st.lb_fill_total
            || chunk.is_empty()
            || chunk.len() > LB_CHUNK
            || off + chunk.len() > bytes
        {
            st.lb_fill = 0xFF;
            st.lb_req_at = None;
            st.dirty = true;
            return;
        }
        st.lb_data[slot][off..off + chunk.len()].copy_from_slice(chunk);
        st.lb_fill_next += 1;
        if st.lb_fill_next == st.lb_fill_total {
            if off + chunk.len() == bytes {
                st.lb_id[slot] = id;
                st.lb_w[slot] = st.lb_fill_w;
                st.lb_h[slot] = st.lb_fill_h;
            }
            st.lb_fill = 0xFF;
            st.lb_req_at = None;
            st.dirty = true;
        }
    }

    /// Asks the phone for the UI labels the current draw needed but the cache did not have, one at a time.
    fn lb_service(api: &Api, st: &mut State, now: u32) {
        if builtin_lang(st.lang) {
            st.lb_need = 0;
            st.lb_fill = 0xFF;
            return;
        }
        if st.lb_fill != 0xFF {
            if st.lb_req_at.is_none_or(|t| due(now, t)) {
                if st.lb_tries >= 8 {
                    st.lb_fill = 0xFF;
                    st.lb_req_at = None;
                    st.lb_need = 0;
                    return;
                }
                let mut rb = [0u8; 24];
                let mut n = push_str(&mut rb, 0, "CMD:LBL:");
                n = push_num_en(&mut rb, n, st.lb_fill_id as u32);
                if api.send(&rb[..n]) >= 0 {
                    st.lb_tries += 1;
                    st.lb_req_at = Some(now.wrapping_add(800));
                }
                return;
            }
            return;
        }
        let mut want = st.lb_need;
        for i in 0..LB_SLOTS {
            let id = st.lb_id[i];
            if id != 0xFF {
                want &= !(1u32 << id);
            }
        }
        if want == 0 {
            st.lb_need = 0;
            return;
        }
        let id = want.trailing_zeros() as u8;
        st.lb_need = want & !(1u32 << id);
        let slot = (st.lb_next as usize) % LB_SLOTS;
        st.lb_next = ((slot + 1) % LB_SLOTS) as u8;
        st.lb_id[slot] = 0xFF;
        st.lb_fill = slot as u8;
        st.lb_fill_id = id;
        st.lb_fill_w = 0;
        st.lb_fill_h = 0;
        st.lb_fill_total = 0;
        st.lb_fill_next = 0;
        st.lb_tries = 0;
        let mut rb = [0u8; 24];
        let mut n = push_str(&mut rb, 0, "CMD:LBL:");
        n = push_num_en(&mut rb, n, id as u32);
        if api.send(&rb[..n]) >= 0 {
            st.lb_tries = 1;
            st.lb_req_at = Some(now.wrapping_add(800));
        }
    }

    // ---- input ----

    fn handle_crown(st: &mut State, delta: i16, now: u32) {
        if delta == 0 {
            return;
        }
        if st.screen == Screen::History {
            let max = st.hist_n.saturating_sub(HS_VIS);
            let step = (delta.unsigned_abs() as usize).max(1);
            st.hist_scroll = if delta > 0 { (st.hist_scroll + step).min(max) } else { st.hist_scroll.saturating_sub(step) };
            st.dirty = true;
            return;
        }
        if st.screen != Screen::Main || !st.has_msg {
            return;
        }
        if st.overflow {
            // Long message: the crown scrolls the text.
            let max = st.lines_total.saturating_sub(TEXT_LINES);
            let step = (delta.unsigned_abs() as usize).max(1);
            if delta > 0 {
                st.scroll = (st.scroll + step).min(max);
            } else {
                st.scroll = st.scroll.saturating_sub(step);
            }
            st.crown_at = None;
            st.dirty = true;
        } else {
            // Short message: the crown selects a quick reply; it is sent after CROWN_DWELL ms.
            let n = QUICK_N;
            let step = (delta.unsigned_abs() as usize).max(1) % n;
            if delta > 0 {
                st.sel = (st.sel + step) % n;
            } else {
                st.sel = (st.sel + n - step) % n;
            }
            st.crown_started = now;
            st.crown_at = Some(now.wrapping_add(CROWN_DWELL));
            st.toast_until = None;
            st.dirty = true;
        }
    }

    fn append_bytes(st: &mut State, bytes: &[u8]) -> bool {
        if st.draft_len + bytes.len() > DRAFT_MAX {
            return false;
        }
        st.draft[st.draft_len..st.draft_len + bytes.len()].copy_from_slice(bytes);
        st.draft_len += bytes.len();
        true
    }

    fn pop_char(st: &mut State) -> bool {
        if st.draft_len == 0 {
            return false;
        }
        let s = core::str::from_utf8(&st.draft[..st.draft_len]).unwrap_or("");
        match s.char_indices().next_back() {
            Some((i, _)) => st.draft_len = i,
            None => st.draft_len = 0,
        }
        true
    }

    fn open_composer(st: &mut State) {
        st.crown_at = None;
        st.screen = Screen::Composer;
        st.tab = if is_fa(st.lang) { Tab::Fa } else { Tab::Latin };
        st.shift = false;
        st.pressed_key = -1;
        st.pressed_until = None;
    }

    /// Tabs of the composer for a language: Persian has the Persian keyboard as a fourth tab; other languages
    /// only Latin, digits and emoji.
    fn composer_tabs(lang: u8) -> ([Tab; 4], usize) {
        if is_fa(lang) {
            ([Tab::Fa, Tab::Latin, Tab::Digits, Tab::Emoji], 4)
        } else {
            ([Tab::Latin, Tab::Digits, Tab::Emoji, Tab::Emoji], 3)
        }
    }

    /// Left edge of the tab bar for `n` tabs (4 tabs in Persian, 3 in every other language).
    fn tab_x0(n: usize) -> i32 {
        CX - (n as i32) * TAB_STEP / 2
    }

    /// Digit keys: Persian shows Persian and Latin digits (4 rows); other languages two rows of Latin digits.
    fn digit_rows(lang: u8) -> (usize, usize) {
        if is_fa(lang) { (0, 4) } else { (1, 2) }
    }

    fn digit_char(lang: u8, r: usize, c: usize) -> char {
        if c >= NUM_COLS || r >= 4 {
            return ' ';
        }
        if is_fa(lang) {
            DIGIT_KEYS[r][c]
        } else if r == 1 && c < 5 {
            b"12345"[c] as char
        } else if r == 2 && c < 5 {
            b"67890"[c] as char
        } else {
            ' '
        }
    }

    /// Sends quick reply `i` as a reply to the current message (from the main or the alert screen).
    fn tap_quick(api: &Api, st: &mut State, now: u32, i: usize) {
        let mut qb = [0u8; Q_TEXT_MAX];
        let qn = quick_copy(st, i, &mut qb);
        tick(api, st, now);
        let _ = send_text_reply(api, st, now, core::str::from_utf8(&qb[..qn]).unwrap_or(""));
    }

    fn handle_touch(api: &Api, st: &mut State, x: i32, y: i32, now: u32) {
        match st.screen {
            Screen::Main => {
                // History navigation: left pill = older message, right pill = newer one.
                if st.hist_n > 1 {
                    if st.view_back + 1 < st.hist_n && hit(x, y, NAV_L_X - 2, NAV_Y - 3, NAV_W + 4, NAV_H + 6) {
                        tick(api, st, now);
                        show_history(st, st.view_back + 1);
                        return;
                    }
                    if st.view_back > 0 && hit(x, y, NAV_R_X - 2, NAV_Y - 3, NAV_W + 4, NAV_H + 6) {
                        tick(api, st, now);
                        show_history(st, st.view_back - 1);
                        return;
                    }
                }
                // Footer: settings (left button), history list (right button).
                if hit(x, y, GEAR_X - 4, FOOT_Y - 4, FOOT_W + 8, FOOT_H + 8) {
                    tick(api, st, now);
                    st.screen = Screen::Settings;
                    st.crown_at = None;
                    st.pressed_key = -1;
                    st.pressed_until = None;
                    st.dirty = true;
                    return;
                }
                if hit(x, y, HIST_BTN_X - 4, FOOT_Y - 4, FOOT_W + 8, FOOT_H + 8) {
                    tick(api, st, now);
                    st.screen = Screen::History;
                    st.hist_scroll = st.view_back.min(st.hist_n.saturating_sub(HS_VIS));
                    st.crown_at = None;
                    st.pressed_key = -1;
                    st.pressed_until = None;
                    st.dirty = true;
                    return;
                }
                // Quick replies (touch sends at once; crown selects, then sends after a short dwell).
                for i in 0..QUICK_N {
                    let col = chip_col(i, st.lang);
                    let row = (i / 3) as i32;
                    let cx0 = CHIP_X0 + col * (CHIP_W + CHIP_GX);
                    let cy0 = CHIP_Y0 + row * (CHIP_H + CHIP_GY);
                    // Generous hit box: the gaps between the chips belong to their neighbours.
                    if hit(x, y, cx0 - CHIP_GX / 2, cy0 - CHIP_GY / 2 - 1, CHIP_W + CHIP_GX, CHIP_H + CHIP_GY + 1) {
                        st.crown_at = None;
                        st.dirty = true;
                        tap_quick(api, st, now, i);
                        return;
                    }
                }
                if hit(x, y, CX - TYPE_W / 2 - 4, TYPE_Y - 3, TYPE_W + 8, TYPE_H + 6) {
                    open_composer(st);
                    tick(api, st, now);
                    st.dirty = true;
                    return;
                }
                if st.crown_at.is_some() {
                    st.crown_at = None;
                    st.dirty = true;
                }
            }
            Screen::Alert => {
                // Quick replies on the alert: the first three, laid out like the main chips.
                for i in 0..3usize {
                    let col = chip_col(i, st.lang);
                    let cx0 = CHIP_X0 + col * (CHIP_W + CHIP_GX);
                    if hit(x, y, cx0 - 3, AL_CHIP_Y - 4, CHIP_W + 6, CHIP_H + 8) {
                        st.pressed_key = KEY_ALERT_CHIP0 + i as i32;
                        st.pressed_until = Some(now.wrapping_add(KEY_FLASH_MS));
                        st.dirty = true;
                        tap_quick(api, st, now, i);
                        return;
                    }
                }
                let pressed = if hit(x, y, AL_BTN_L_X - 4, AL_BTN_Y - 4, AL_BTN_W + 8, AL_BTN_H + 8) {
                    Some(KEY_ALERT_KB)
                } else if hit(x, y, AL_BTN_R_X - 4, AL_BTN_Y - 4, AL_BTN_W + 8, AL_BTN_H + 8) {
                    Some(KEY_ALERT_SHOW)
                } else {
                    None
                };
                let Some(k) = pressed else {
                    return;
                };
                st.pressed_key = k;
                st.pressed_until = Some(now.wrapping_add(KEY_FLASH_MS));
                tick(api, st, now);
                st.dirty = true;
                match k {
                    KEY_ALERT_KB => open_composer(st),
                    _ => {
                        st.screen = Screen::Main;
                        st.scroll = 0;
                        st.pressed_key = -1;
                        st.pressed_until = None;
                    }
                }
            }
            Screen::History => {
                for i in 0..HS_VIS {
                    let j = st.hist_scroll + i;
                    if j >= st.hist_n {
                        break;
                    }
                    let ry = HS_VIEW_Y + i as i32 * HS_STEP;
                    if hit(x, y, HS_CARD_X - 2, ry - 2, HS_CARD_W + 4, HS_CARD_H + 4) {
                        tick(api, st, now);
                        show_history(st, j);
                        st.screen = Screen::Main;
                        return;
                    }
                }
            }
            Screen::Settings => {
                // Theme swatches.
                for i in 0..THEMES {
                    let sx = CX + i as i32 * ST_SW_SP - ((THEMES as i32 - 1) * ST_SW_SP) / 2;
                    let dx = x - sx;
                    let dy = y - ST_SW_Y;
                    if dx * dx + dy * dy <= 24 * 24 {
                        if st.theme != i {
                            st.theme = i;
                            save_cfg(api, st);
                            tick(api, st, now);
                            st.dirty = true;
                        }
                        return;
                    }
                }
                // Vibration and language rows (tap anywhere on the row or its switch).
                if hit(x, y, ST_ROW_X - 4, ST_ROW1_Y - 4, ST_ROW_W + 8, ST_ROW_H + 8) {
                    st.vib = !st.vib;
                    if !st.vib {
                        api.vibrate(0, HZ);
                        st.buzz_until = None;
                    }
                    save_cfg(api, st);
                    tick(api, st, now);
                    st.dirty = true;
                    return;
                }
            }
            Screen::Composer => {
                let (tabs, n_tabs) = composer_tabs(st.lang);
                let tx0 = tab_x0(n_tabs);
                for t in 0..n_tabs {
                    if hit(x, y, tx0 + t as i32 * TAB_STEP - 2, TABS_Y - 4, TAB_W + 4, TAB_H + 8) {
                        st.tab = tabs[t];
                        st.pressed_key = -1;
                        st.pressed_until = None;
                        tick(api, st, now);
                        st.dirty = true;
                        return;
                    }
                }
                match st.tab {
                    Tab::Emoji => {
                        for i in 0..EMOJI_TEXT.len() {
                            let col = (i % 4) as i32;
                            let row = (i / 4) as i32;
                            let ex = EMO_X0 + col * EMO_STEP;
                            let ey = EMO_Y0 + row * EMO_STEP;
                            if hit(x, y, ex - 3, ey - 3, EMO_CELL + 6, EMO_CELL + 6) {
                                st.pressed_key = KEY_EMOJI0 + i as i32;
                                st.pressed_until = Some(now.wrapping_add(KEY_FLASH_MS));
                                st.dirty = true;
                                tick(api, st, now);
                                let _ = send_text_reply(api, st, now, EMOJI_TEXT[i]);
                                return;
                            }
                        }
                    }
                    Tab::Fa | Tab::Latin | Tab::Digits => {
                        let mut pressed: Option<i32> = None;
                        if st.tab == Tab::Fa {
                            for r in 0..4usize {
                                for c in 0..8usize {
                                    let kx = KEY_X0 + c as i32 * KEY_STEP_X;
                                    let ky = KEY_Y0 + r as i32 * KEY_STEP_Y;
                                    // Generous hit box: the gaps between keys belong to their neighbours.
                                    if hit(x, y, kx - 1, ky - 2, KEY_W + 3, KEY_H + 5) {
                                        pressed = Some((r * 8 + c) as i32);
                                    }
                                }
                            }
                        } else if st.tab == Tab::Latin {
                            for r in 0..4usize {
                                let n = LATIN_ROWS[r].len();
                                let ky = KEY_Y0 + r as i32 * KEY_STEP_Y;
                                if r == 2 {
                                    let kx = QW_ROW_X0[2];
                                    if hit(x, y, kx - 1, ky - 2, QW_KEY_W + 3, KEY_H + 5) {
                                        pressed = Some(KEY_QW_SHIFT);
                                    }
                                    for c in 0..n {
                                        let kx = QW_ROW_X0[2] + (c as i32 + 1) * QW_STEP;
                                        if hit(x, y, kx - 1, ky - 2, QW_KEY_W + 3, KEY_H + 5) {
                                            pressed = Some((2 * 10 + c) as i32);
                                        }
                                    }
                                } else if r == 3 {
                                    for c in 0..n {
                                        let kx = QW_PUNC_X0 + c as i32 * QW_PUNC_STEP;
                                        if hit(x, y, kx - 1, ky - 2, QW_PUNC_W + 3, KEY_H + 5) {
                                            pressed = Some((3 * 10 + c) as i32);
                                        }
                                    }
                                } else {
                                    for c in 0..n {
                                        let kx = QW_ROW_X0[r] + c as i32 * QW_STEP;
                                        if hit(x, y, kx - 1, ky - 2, QW_KEY_W + 3, KEY_H + 5) {
                                            pressed = Some((r * 10 + c) as i32);
                                        }
                                    }
                                }
                            }
                        } else {
                            let (r0, rn) = digit_rows(st.lang);
                            for r in r0..r0 + rn {
                                for c in 0..NUM_COLS {
                                    let kx = NUM_X0 + c as i32 * NUM_STEP_X;
                                    let ky = KEY_Y0 + r as i32 * KEY_STEP_Y;
                                    if hit(x, y, kx - 1, ky - 2, NUM_W + 3, KEY_H + 5) {
                                        pressed = Some(KEY_DIGIT0 + (r * NUM_COLS + c) as i32);
                                    }
                                }
                            }
                        }
                        if pressed.is_none() {
                            if hit(x, y, BACK_X - 4, BOT_Y - 4, BACK_W + 8, BOT_H + 8) {
                                pressed = Some(KEY_BACK);
                            } else if hit(x, y, SPACE_X - 2, BOT_Y - 4, SPACE_W + 5, BOT_H + 8) {
                                pressed = Some(KEY_SPACE);
                            } else if hit(x, y, SEND_X - 3, BOT_Y - 4, SEND_W + 6, BOT_H + 8) {
                                pressed = Some(KEY_SEND);
                            }
                        }
                        let Some(k) = pressed else {
                            return;
                        };
                        st.pressed_key = k;
                        st.pressed_until = Some(now.wrapping_add(KEY_FLASH_MS));
                        tick(api, st, now);
                        st.dirty = true;
                        if k == KEY_SPACE {
                            let _ = append_bytes(st, b" ");
                        } else if k == KEY_BACK {
                            pop_char(st);
                        } else if k == KEY_SEND {
                            if st.draft_len == 0 {
                                show_toast(st, now, proto::LB_NOTHING_SEND, pal_of(st).accent);
                            } else {
                                let mut tmp = [0u8; DRAFT_MAX];
                                let n = st.draft_len;
                                tmp[..n].copy_from_slice(&st.draft[..n]);
                                let txt = core::str::from_utf8(&tmp[..n]).unwrap_or("");
                                if send_text_reply(api, st, now, txt) {
                                    st.draft_len = 0;
                                    st.screen = Screen::Main;
                                    st.pressed_key = -1;
                                    st.pressed_until = None;
                                    st.shift = false;
                                }
                            }
                        } else if st.tab == Tab::Fa && (0..32).contains(&k) {
                            let ch = FA_KEYS[(k / 8) as usize][(k % 8) as usize];
                            let mut b = [0u8; 4];
                            let s = ch.encode_utf8(&mut b);
                            let _ = append_bytes(st, s.as_bytes());
                        } else if st.tab == Tab::Latin && k == KEY_QW_SHIFT {
                            st.shift = !st.shift;
                        } else if st.tab == Tab::Latin && (0..40).contains(&k) {
                            let r = (k / 10) as usize;
                            let c = (k % 10) as usize;
                            let bytes = LATIN_ROWS[r].as_bytes();
                            if c < bytes.len() {
                                let mut ch = bytes[c] as char;
                                if st.shift && ch.is_ascii_lowercase() {
                                    ch = ch.to_ascii_uppercase();
                                    st.shift = false;
                                }
                                let mut b = [0u8; 4];
                                let s = ch.encode_utf8(&mut b);
                                let _ = append_bytes(st, s.as_bytes());
                            }
                        } else if st.tab == Tab::Digits && (KEY_DIGIT0..KEY_DIGIT0 + (4 * NUM_COLS) as i32).contains(&k) {
                            let i = (k - KEY_DIGIT0) as usize;
                            let ch = digit_char(st.lang, i / NUM_COLS, i % NUM_COLS);
                            if ch != ' ' {
                                let mut b = [0u8; 4];
                                let s = ch.encode_utf8(&mut b);
                                let _ = append_bytes(st, s.as_bytes());
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- drawing ----

    fn draw_toast(api: &Api, st: &mut State, now: u32, y: i32) {
        let Some(until) = st.toast_until else {
            return;
        };
        if due(now, until) {
            return;
        }
        let p = pal_of(st);
        if st.toast == 0 {
            return;
        }
        let builtin = builtin_lang(st.lang);
        let (lw, pill_w, x) = if builtin {
            let w = st.sc.measure(toast_builtin(st, st.toast), &BODY);
            let pw = (w + 68).min(396);
            (w, pw, CX - pw / 2)
        } else {
            let w = lb_width(st, st.toast).unwrap_or(0);
            let pw = (w + 68).min(396);
            (w, pw, CX - pw / 2)
        };
        round_rect(api, x - 2, y - 2, pill_w + 4, 54, 27, p.edge);
        round_rect(api, x, y, pill_w, 50, 25, p.card2);
        circle(api, x + 24, y + 25, 6, st.toast_dot);
        if builtin {
            let text = toast_builtin(st, st.toast);
            st.sc.centered(api, CX + 8, y + 25 - BODY.vc, text, p.text, pill_w - 70, &BODY);
        } else {
            let _ = lb_draw_at(api, st, st.toast, CX + 8 - lw / 2, y + 25 - BODY.vc, p.text);
        }
    }

    /// Small rounded label with a coloured dot: the app a message came from.
    fn draw_tag(api: &Api, st: &mut State, cy: i32, text: &str, color: u16) {
        let p = pal_of(st);
        let w = st.sc.measure(text, &SMALL);
        let pill_w = (w + 44).min(330);
        let x = CX - pill_w / 2;
        round_rect(api, x - 2, cy - 17, pill_w + 4, 34, 17, p.edge);
        round_rect(api, x, cy - 15, pill_w, 30, 15, p.card);
        circle(api, x + 16, cy, 4, color);
        st.sc.centered(api, x + (pill_w + 28) / 2, cy - SMALL.vc, text, color, pill_w - 38, &SMALL);
    }

    /// Small round-ish icon button (edge + card2 fill).
    fn draw_icon_button(api: &Api, p: &Pal, x: i32, y: i32, w: i32, h: i32) {
        round_rect(api, x - 1, y - 1, w + 2, h + 2, h / 2 + 1, p.edge);
        round_rect(api, x, y, w, h, h / 2, p.card2);
    }

    fn draw_main(api: &Api, st: &mut State, now: u32) {
        let p = pal_of(st);

        // ---- top: the clock in the display font ----
        let mut cb = [0u8; 5];
        if st.clock_min == 0xFFFF {
            cb = *b"--:--";
        } else {
            cb[0] = b'0' + (st.clock_h / 10) % 10;
            cb[1] = b'0' + st.clock_h % 10;
            cb[2] = b':';
            cb[3] = b'0' + (st.clock_m / 10) % 10;
            cb[4] = b'0' + st.clock_m % 10;
        }
        let clock = core::str::from_utf8(&cb).unwrap_or("--:--");
        st.sc.centered(api, CX, CLOCK_Y, clock, p.text, 200, &BIG);

        // ---- history arrows flanking the status pill ----
        if st.hist_n > 1 {
            let old_on = st.view_back + 1 < st.hist_n;
            let new_on = st.view_back > 0;
            for (bx, on, left) in [(NAV_L_X, old_on, true), (NAV_R_X, new_on, false)] {
                round_rect(api, bx, NAV_Y, NAV_W, NAV_H, 15, if on { p.edge } else { p.card });
                round_rect(api, bx + 2, NAV_Y + 2, NAV_W - 4, NAV_H - 4, 13, if on { p.card2 } else { p.card });
                draw_chevron(api, bx + NAV_W / 2, NAV_Y + NAV_H / 2, left, if on { p.text } else { p.card3 });
            }
        }

        // ---- status pill: [app dot] app · sender  · [link dot] (or link dot + status text when empty) ----
        let raw_app = if st.has_msg { core::str::from_utf8(&st.app[..st.app_len]).unwrap_or("") } else { "" };
        let sender = if st.has_msg { core::str::from_utf8(&st.sender[..st.sender_len]).unwrap_or("") } else { "" };
        let sender = if st.has_msg && sender.is_empty() { unknown_label(st.lang) } else { sender };
        let app = app_label(raw_app, st.lang);
        let cy = PILL_Y + PILL_H / 2;
        let (pill_w, show_app, w_app, w_sender, status, w_status) = if st.has_msg {
            let ws = st.sc.measure(sender, &SMALL).min(150);
            let wa = if app.is_empty() { 0 } else { st.sc.measure(app, &SMALL) };
            let with_app = 16 + 14 + wa + 14 + 4 + ws + 22;
            let without_app = 16 + 14 + ws + 22;
            if !app.is_empty() && with_app <= 222 {
                (with_app, true, wa, ws, "", 0)
            } else {
                (without_app.min(222), false, 0, ws, "", 0)
            }
        } else {
            let s = if is_fa(st.lang) {
                if st.conn_shown { "متصل به گوشی" } else { "قطع" }
            } else if is_en(st.lang) {
                if st.conn_shown { "Phone connected" } else { "Offline" }
            } else {
                ""
            };
            let w = if builtin_lang(st.lang) {
                st.sc.measure(s, &SMALL)
            } else {
                let id = if st.conn_shown { proto::LB_CONNECTED } else { proto::LB_OFFLINE };
                lb_width(st, id).unwrap_or(if st.conn_shown { 150 } else { 60 })
            };
            (16 + 14 + w + 16, false, 0, 0, s, w)
        };
        let px = CX - pill_w / 2;
        round_rect(api, px - 2, PILL_Y - 2, pill_w + 4, PILL_H + 4, 17, p.edge);
        round_rect(api, px, PILL_Y, pill_w, PILL_H, 15, p.card);
        let ty = cy - SMALL.vc;
        let mut tx = px + 14;
        if st.has_msg {
            if show_app {
                circle(api, tx + 4, cy, 4, app_color(raw_app, p));
                st.sc.left(api, tx + 13, ty, app, app_color(raw_app, p), &SMALL);
                tx += 13 + w_app + 12;
            }
            st.sc.right(api, tx + w_sender, ty, sender, p.text, 150, &SMALL);
            tx += w_sender + 10;
            circle(api, tx + 4, cy, 4, if st.conn_shown { GREEN } else { RED });
        } else {
            circle(api, tx + 4, cy, 4, if st.conn_shown { GREEN } else { RED });
            let col = if st.conn_shown { p.text } else { p.dim };
            if builtin_lang(st.lang) {
                st.sc.left(api, tx + 13, ty, status, col, &SMALL);
            } else {
                let id = if st.conn_shown { proto::LB_CONNECTED } else { proto::LB_OFFLINE };
                let _ = lb_draw_at(api, st, id, tx + 13, ty, col);
            }
            let _ = w_status;
        }

        // ---- middle: message card with a visible edge (accent while a new message flashes) ----
        if st.card_flash_until.is_some() {
            round_rect(api, CARD_X - 4, CARD_Y - 4, CARD_W + 8, CARD_H + 8, 32, p.accent);
            round_rect(api, CARD_X - 1, CARD_Y - 1, CARD_W + 2, CARD_H + 2, 29, p.card);
        } else {
            round_rect(api, CARD_X - 2, CARD_Y - 2, CARD_W + 4, CARD_H + 4, 30, p.edge);
        }
        round_rect(api, CARD_X, CARD_Y, CARD_W, CARD_H, 28, p.card);

        if st.has_msg {
            if st.bmp_has {
                // Phone-rendered text (a language the watch fonts lack): draw the 4-line bitmap, centred when short.
                let lines = (st.bmp_lines as usize).clamp(1, proto::BMP_LINES);
                let pad = if lines < proto::BMP_LINES { ((proto::BMP_LINES - lines) as i32 * BMP_LINE_H) / 2 } else { 0 };
                draw_mask(api, CX - 160, TEXT_TOP + pad, &st.bmp, proto::BMP_ROW, 320, 0, lines * BMP_LINE_H as usize, p.text);
                st.lines_total = lines;
                st.overflow = false;
                st.scroll = 0;
            } else if st.bmp_want != 0 && st.bmp_want == st.msg_id && !st.bmp_has {
                ui_centered(api, st, proto::LB_LOADING, "در حال گرفتن پیام…", "Loading message…", CX, 156, p.dim, 300, &BODY);
                st.lines_total = 0;
                st.overflow = false;
            } else {
            let txt = core::str::from_utf8(&st.text[..st.text_len]).unwrap_or("");
            let lay = st.sc.layout(txt, TEXT_R - TEXT_L, &BODY);
            let total_lines = lay.lines;
            let max_scroll = total_lines.saturating_sub(TEXT_LINES);
            if st.scroll > max_scroll {
                st.scroll = max_scroll;
            }
            st.lines_total = total_lines;
            st.overflow = max_scroll > 0;
            if total_lines > 0 {
                // Short messages sit in the middle of the card; long ones start at the top and scroll.
                let pad = if total_lines < TEXT_LINES { ((TEXT_LINES - total_lines) as i32 * BODY.line_h) / 2 } else { 0 };
                st.sc.draw_paragraph(api, TEXT_L, TEXT_R, TEXT_TOP + pad, p.text, st.scroll, TEXT_LINES);
            }
            if max_scroll > 0 {
                let track_x = CARD_X + 12;
                let track_y = TEXT_TOP + 2;
                let track_h = TEXT_LINES as i32 * BODY.line_h - 6;
                round_rect(api, track_x, track_y, 4, track_h, 2, p.card2);
                let thumb_h = (track_h * TEXT_LINES as i32 / total_lines as i32).clamp(18, track_h);
                let span = (track_h - thumb_h).max(0) as usize;
                let thumb_y = track_y + (span * st.scroll / max_scroll) as i32;
                round_rect(api, track_x, thumb_y, 4, thumb_h, 2, p.accent);
            }
            }
        } else {
            st.lines_total = 0;
            st.overflow = false;
            // a small chat bubble with three dots
            round_rect(api, CX - 32, 114, 64, 40, 14, p.card2);
            round_rect(api, CX - 20, 150, 12, 6, 2, p.card2);
            for i in 0..3i32 {
                circle(api, CX - 14 + i * 14, 134, 3, if i == 1 { p.accent } else { p.dim });
            }
            ui_centered(api, st, proto::LB_NO_MSGS, "هنوز پیامی نرسیده", "No messages yet", CX, 170, p.text, 300, &BODY);
            ui_centered(api, st, proto::LB_WAIT_PHONE, "منتظر پیام گوشی هستیم…", "Waiting for a phone message…", CX, 198, p.dim, 320, &SMALL);
        }

        // ---- primary button: «پاسخ متنی» (accent fill) ----
        let bx = CX - TYPE_W / 2;
        let vcy = TYPE_Y + TYPE_H / 2;
        round_rect(api, bx - 2, TYPE_Y - 2, TYPE_W + 4, TYPE_H + 4, TYPE_H / 2 + 2, p.accent_dk);
        round_rect(api, bx, TYPE_Y, TYPE_W, TYPE_H, TYPE_H / 2, p.accent);
        let lw = if builtin_lang(st.lang) {
            let label = if is_fa(st.lang) { "پاسخ متنی" } else { "Type reply" };
            st.sc.measure(label, &BODY)
        } else {
            lb_width(st, proto::LB_TYPE_REPLY).unwrap_or(0)
        };
        let x = bx + (TYPE_W - (lw + 34)) / 2;
        draw_kb_icon(api, x, vcy - 10, p.on_accent, p.accent, p.card);
        if builtin_lang(st.lang) {
            let label = if is_fa(st.lang) { "پاسخ متنی" } else { "Type reply" };
            st.sc.left(api, x + 34, vcy - BODY.vc, label, p.on_accent, &BODY);
        } else {
            let _ = lb_draw_at(api, st, proto::LB_TYPE_REPLY, x + 34, vcy - BODY.vc, p.on_accent);
        }

        // ---- quick replies (touch sends at once; crown selects, then sends after a short dwell) ----
        for i in 0..QUICK_N {
            let col = chip_col(i, st.lang);
            let row = (i / 3) as i32;
            let x = CHIP_X0 + col * (CHIP_W + CHIP_GX);
            let y = CHIP_Y0 + row * (CHIP_H + CHIP_GY);
            let mut qb = [0u8; Q_TEXT_MAX];
            let qn = quick_copy(st, i, &mut qb);
            let label = core::str::from_utf8(&qb[..qn]).unwrap_or("");
            let selected = st.crown_at.is_some() && st.sel == i && !st.overflow && st.has_msg;
            if selected {
                round_rect(api, x - 2, y - 2, CHIP_W + 4, CHIP_H + 4, 20, p.accent);
                round_rect(api, x, y, CHIP_W, CHIP_H, 18, p.card2);
                let elapsed = now.wrapping_sub(st.crown_started).min(CROWN_DWELL);
                let pw = ((CHIP_W - 28) as u32 * elapsed / CROWN_DWELL) as i32;
                if pw > 0 {
                    round_rect(api, x + 14, y + CHIP_H - 8, pw, 3, 2, p.accent);
                }
                draw_chip_text(api, st, i, x, y, label, p.accent);
            } else {
                round_rect(api, x, y, CHIP_W, CHIP_H, 18, p.edge);
                round_rect(api, x + 1, y + 1, CHIP_W - 2, CHIP_H - 2, 17, p.card2);
                draw_chip_text(api, st, i, x, y, label, p.text);
            }
        }

        // ---- footer: settings, message position, history list ----
        draw_icon_button(api, p, GEAR_X, FOOT_Y, FOOT_W, FOOT_H);
        draw_sliders_icon(api, GEAR_X + FOOT_W / 2, FOOT_Y + FOOT_H / 2, p.dim, p.text);
        draw_icon_button(api, p, HIST_BTN_X, FOOT_Y, FOOT_W, FOOT_H);
        draw_list_icon(api, HIST_BTN_X + FOOT_W / 2, FOOT_Y + FOOT_H / 2, p.dim);
        if st.hist_n > 0 {
            let mut sb = [0u8; 32];
            let mut sn = push_num(&mut sb, 0, (st.hist_n - st.view_back) as u32, st.lang);
            sn = push_str(&mut sb, sn, if is_fa(st.lang) { " از " } else if is_en(st.lang) { " of " } else { " / " });
            sn = push_num(&mut sb, sn, st.hist_n as u32, st.lang);
            let s = core::str::from_utf8(&sb[..sn]).unwrap_or("");
            st.sc.centered(api, CX, FOOT_Y + FOOT_H / 2 - SMALL.vc, s, p.dim, 160, &SMALL);
        }

        draw_toast(api, st, now, 128);
    }

    /// Full-screen alert for a new message: app, sender, the message, three quick replies and two buttons.
    fn draw_alert(api: &Api, st: &mut State, now: u32) {
        let p = pal_of(st);

        // which app the message came from: a small pill with its colour dot
        if st.app_len > 0 {
            let mut ab = [0u8; APP_MAX];
            let n = st.app_len.min(APP_MAX);
            ab[..n].copy_from_slice(&st.app[..n]);
            let raw = core::str::from_utf8(&ab[..n]).unwrap_or("");
            let app = app_label(raw, st.lang);
            if !app.is_empty() {
                draw_tag(api, st, AL_TAG_CY, app, app_color(raw, p));
            }
        }

        // avatar: accent ring, dark discs, the first letter of the sender in the display font
        let sender = core::str::from_utf8(&st.sender[..st.sender_len]).unwrap_or("");
        let name = if sender.is_empty() { unknown_label(st.lang) } else { sender };
        circle(api, CX, AL_AV_Y, AL_AV_R, p.accent);
        circle(api, CX, AL_AV_Y, AL_AV_R - 4, p.card);
        circle(api, CX, AL_AV_Y, AL_AV_R - 8, p.card2);
        let mut fb = [0u8; 4];
        let first = name.chars().next().unwrap_or('?');
        let fs = first.encode_utf8(&mut fb);
        st.sc.centered(api, CX, AL_AV_Y - BIG.vc, fs, p.text, 56, &BIG);

        // sender in the display font, then the small caption
        st.sc.centered(api, CX, AL_NAME_Y, name, p.text, 300, &BIG);
        ui_centered(api, st, proto::LB_ALERT_SUB, "برات پیام فرستاد", "sent you a message", CX, AL_SUB_Y, p.dim, 320, &SMALL);

        // the message itself: three lines at most, centred when shorter
        round_rect(api, AL_CARD_X - 2, AL_CARD_Y - 2, AL_CARD_W + 4, AL_CARD_H + 4, 28, p.edge);
        round_rect(api, AL_CARD_X, AL_CARD_Y, AL_CARD_W, AL_CARD_H, 26, p.card);
        let txt = core::str::from_utf8(&st.text[..st.text_len]).unwrap_or("");
        if st.bmp_has {
            // Three lines at most (the alert card is shorter than the main card).
            let lines = (st.bmp_lines as usize).clamp(1, 3);
            let pad = if lines < 3 { ((3 - lines) as i32 * BMP_LINE_H) / 2 } else { 0 };
            draw_mask(api, CX - 160, AL_CARD_Y + 2 + pad, &st.bmp, proto::BMP_ROW, 320, 0, lines * BMP_LINE_H as usize, p.text);
        } else {
            let lay = st.sc.layout(txt, AL_TEXT_W, &BODY);
            if lay.lines > 0 {
                let pad = if lay.lines < 3 { ((3 - lay.lines) as i32 * BODY.line_h) / 2 } else { 0 };
                st.sc.draw_paragraph(api, AL_TEXT_L, AL_TEXT_R, AL_TEXT_TOP + pad, p.text, 0, 3);
            }
        }

        // quick replies: the first three, same chips as the main screen
        for i in 0..3usize {
            let col = chip_col(i, st.lang);
            let x = CHIP_X0 + col * (CHIP_W + CHIP_GX);
            let y = AL_CHIP_Y;
            let mut qb = [0u8; Q_TEXT_MAX];
            let qn = quick_copy(st, i, &mut qb);
            let label = core::str::from_utf8(&qb[..qn]).unwrap_or("");
            let pressed = st.pressed_key == KEY_ALERT_CHIP0 + i as i32 && st.pressed_until.is_some();
            if pressed {
                round_rect(api, x, y, CHIP_W, CHIP_H, 18, p.accent);
                draw_chip_text(api, st, i, x, y, label, p.on_accent);
            } else {
                round_rect(api, x, y, CHIP_W, CHIP_H, 18, p.edge);
                round_rect(api, x + 1, y + 1, CHIP_W - 2, CHIP_H - 2, 17, p.card2);
                draw_chip_text(api, st, i, x, y, label, p.text);
            }
        }

        // two big buttons: type a reply (accent) or show the message on the main screen
        let kp = st.pressed_key == KEY_ALERT_KB && st.pressed_until.is_some();
        let sp = st.pressed_key == KEY_ALERT_SHOW && st.pressed_until.is_some();
        let bcy = AL_BTN_Y + AL_BTN_H / 2;
        for (bx, id, fa, en, primary, pressed) in [
            (AL_BTN_L_X, proto::LB_TYPE_REPLY, "پاسخ متنی", "Type reply", true, kp),
            (AL_BTN_R_X, proto::LB_SHOW_MSG, "نمایش پیام", "Show message", false, sp),
        ] {
            let (bg, fg) = if primary {
                if pressed { (p.accent_hi, p.on_accent) } else { (p.accent, p.on_accent) }
            } else if pressed {
                (p.accent, p.on_accent)
            } else {
                (p.card2, p.text)
            };
            if primary {
                round_rect(api, bx - 2, AL_BTN_Y - 2, AL_BTN_W + 4, AL_BTN_H + 4, AL_BTN_H / 2 + 2, p.accent_dk);
            } else {
                round_rect(api, bx - 1, AL_BTN_Y - 1, AL_BTN_W + 2, AL_BTN_H + 2, AL_BTN_H / 2 + 1, p.edge);
            }
            round_rect(api, bx, AL_BTN_Y, AL_BTN_W, AL_BTN_H, AL_BTN_H / 2, bg);
            ui_centered(api, st, id, fa, en, bx + AL_BTN_W / 2, bcy - BODY.vc, fg, 130, &BODY);
        }
        draw_toast(api, st, now, 246);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_key(api: &Api, st: &mut State, p: &Pal, idx: i32, x: i32, y: i32, w: i32, h: i32, id: u8, fa: &str, en: &str, bg: u16, fg: u16) {
        let pressed = st.pressed_key == idx && st.pressed_until.is_some();
        round_rect(api, x, y, w, h, 12, if pressed { p.accent } else { bg });
        let col = if pressed { p.on_accent } else { fg };
        ui_centered(api, st, id, fa, en, x + w / 2, y + h / 2 - BODY.vc, col, w - 8, &BODY);
    }

    fn draw_composer(api: &Api, st: &mut State, now: u32) {
        let p = pal_of(st);

        // header: "reply to <sender>" (kept narrow enough for the round top edge)
        let mut snb = [0u8; SENDER_MAX];
        let sn = st.sender_len.min(SENDER_MAX);
        snb[..sn].copy_from_slice(&st.sender[..sn]);
        let s = core::str::from_utf8(&snb[..sn]).unwrap_or("");
        let s = if s.is_empty() { unknown_label(st.lang) } else { s };
        if builtin_lang(st.lang) {
            let mut hb = [0u8; 96];
            let prefix: &[u8] = (if is_fa(st.lang) { "پاسخ به " } else { "Reply to " }).as_bytes();
            let plen = prefix.len().min(hb.len());
            hb[..plen].copy_from_slice(&prefix[..plen]);
            let mut hn = plen;
            let mut take = s.len().min(hb.len() - hn);
            while take > 0 && !s.is_char_boundary(take) {
                take -= 1;
            }
            hb[hn..hn + take].copy_from_slice(&s.as_bytes()[..take]);
            hn += take;
            let head = core::str::from_utf8(&hb[..hn]).unwrap_or("Reply");
            let hw = st.sc.measure(head, &BODY).min(200);
            let pw = hw + 36;
            round_rect(api, CX - pw / 2 - 2, 18, pw + 4, 36, 18, p.edge);
            round_rect(api, CX - pw / 2, 20, pw, 32, 16, p.card);
            st.sc.centered(api, CX, 36 - BODY.vc, head, p.text, 200, &BODY);
        } else {
            // Phone-rendered "reply to": the label bitmap, then the sender name in the watch font.
            let lw = lb_width(st, proto::LB_REPLY_TO).unwrap_or(0);
            let smax = 210 - lw - 6;
            let sw = st.sc.measure(s, &BODY).min(smax.max(40));
            let total = if lw > 0 { lw + 6 + sw } else { 0 };
            let pw = total + 36;
            round_rect(api, CX - pw / 2 - 2, 18, pw + 4, 36, 18, p.edge);
            round_rect(api, CX - pw / 2, 20, pw, 32, 16, p.card);
            let x0 = CX - total / 2;
            let _ = lb_draw_at(api, st, proto::LB_REPLY_TO, x0, 36 - BODY.vc, p.text);
            if lw > 0 {
                st.sc.right(api, x0 + lw + 6 + sw, 36 - BODY.vc, s, p.text, smax.max(40), &BODY);
            }
        }

        // draft card: the last two wrapped lines
        round_rect(api, 60, 64, 346, 84, 26, p.edge);
        round_rect(api, 62, 66, 342, 80, 24, p.card);
        if st.draft_len == 0 {
            ui_centered(api, st, proto::LB_TYPE_YOUR, "پاسخ خود را بنویسید…", "Type your reply…", CX, 106 - BODY.vc, p.dim, 310, &BODY);
        } else {
            let d = core::str::from_utf8(&st.draft[..st.draft_len]).unwrap_or("");
            let lay = st.sc.layout(d, 314, &BODY);
            if lay.lines == 1 {
                st.sc.draw_paragraph(api, 78, 388, 106 - BODY.line_h / 2, p.text, lay.lines - 1, 1);
            } else if lay.lines >= 2 {
                st.sc.draw_paragraph(api, 78, 388, 106 - BODY.line_h, p.text, lay.lines - 2, 2);
            }
        }

        // tabs: Persian letters, English letters, digits, emoji (only the first language tab when Persian is chosen)
        let (tabs, n_tabs) = composer_tabs(st.lang);
        let tx0 = tab_x0(n_tabs);
        round_rect(api, tx0 - 2, TABS_Y - 2, TAB_STEP * n_tabs as i32 + 4, TAB_H + 4, 20, p.edge);
        round_rect(api, tx0, TABS_Y, TAB_STEP * n_tabs as i32, TAB_H, 18, p.card);
        for t in 0..n_tabs {
            let tx = tx0 + t as i32 * TAB_STEP;
            let on = st.tab == tabs[t];
            if on {
                round_rect(api, tx + 3, TABS_Y + 3, TAB_W - 6, TAB_H - 6, 15, p.accent);
            }
            let col = if on { p.on_accent } else { p.text };
            let cx = tx + TAB_W / 2;
            let ty = TABS_Y + TAB_H / 2 - SMALL.vc;
            match tabs[t] {
                Tab::Fa => {
                    st.sc.centered(api, cx, ty, "فارسی", col, TAB_W - 10, &SMALL);
                }
                Tab::Latin => {
                    st.sc.centered(api, cx, ty, "ABC", col, TAB_W - 10, &SMALL);
                }
                Tab::Digits => {
                    let d = if is_fa(st.lang) { "۱۲۳" } else { "123" };
                    st.sc.centered(api, cx, ty, d, col, TAB_W - 10, &SMALL);
                }
                _ => {
                    ui_centered(api, st, proto::LB_TAB_EMOJI, "ایموجی", "Emoji", cx, ty, col, 78, &SMALL);
                }
            }
        }

        if st.tab != Tab::Emoji {
            match st.tab {
                Tab::Fa => {
                    for r in 0..4usize {
                        for c in 0..8usize {
                            let idx = (r * 8 + c) as i32;
                            let x = KEY_X0 + c as i32 * KEY_STEP_X;
                            let y = KEY_Y0 + r as i32 * KEY_STEP_Y;
                            let pressed = st.pressed_key == idx && st.pressed_until.is_some();
                            round_rect(api, x, y, KEY_W, KEY_H, 12, if pressed { p.accent } else { p.card2 });
                            let mut b = [0u8; 4];
                            let ch = FA_KEYS[r][c].encode_utf8(&mut b);
                            st.sc.centered(api, x + KEY_W / 2, y + KEY_H / 2 - BODY.vc, ch, if pressed { p.on_accent } else { p.text }, KEY_W - 4, &BODY);
                        }
                    }
                }
                Tab::Latin => {
                    for r in 0..4usize {
                        let n = LATIN_ROWS[r].len();
                        let y = KEY_Y0 + r as i32 * KEY_STEP_Y;
                        let ty = y + KEY_H / 2 - BODY.vc;
                        for c in 0..n {
                            let (x, w, id) = if r == 2 {
                                (QW_ROW_X0[2] + (c as i32 + 1) * QW_STEP, QW_KEY_W, (2 * 10 + c) as i32)
                            } else if r == 3 {
                                (QW_PUNC_X0 + c as i32 * QW_PUNC_STEP, QW_PUNC_W, (3 * 10 + c) as i32)
                            } else {
                                (QW_ROW_X0[r] + c as i32 * QW_STEP, QW_KEY_W, (r * 10 + c) as i32)
                            };
                            let pressed = st.pressed_key == id && st.pressed_until.is_some();
                            round_rect(api, x, y, w, KEY_H, 12, if pressed { p.accent } else { p.card2 });
                            let mut ch = LATIN_ROWS[r].as_bytes()[c] as char;
                            if st.shift && ch.is_ascii_lowercase() {
                                ch = ch.to_ascii_uppercase();
                            }
                            let mut b = [0u8; 4];
                            let s = ch.encode_utf8(&mut b);
                            st.sc.centered(api, x + w / 2, ty, s, if pressed { p.on_accent } else { p.text }, w - 4, &BODY);
                        }
                    }
                    // Case-shift key at the start of the third row.
                    let sx = QW_ROW_X0[2];
                    let sy = KEY_Y0 + 2 * KEY_STEP_Y;
                    let pressed = st.pressed_key == KEY_QW_SHIFT && st.pressed_until.is_some();
                    let bg = if pressed { p.accent } else if st.shift { p.accent_dk } else { p.card3 };
                    round_rect(api, sx, sy, QW_KEY_W, KEY_H, 12, bg);
                    let fg = if pressed { p.on_accent } else if st.shift { p.accent_hi } else { p.text };
                    st.sc.centered(api, sx + QW_KEY_W / 2, sy + KEY_H / 2 - SMALL.vc, "Aa", fg, QW_KEY_W - 2, &SMALL);
                }
                _ => {
                    let (r0, rn) = digit_rows(st.lang);
                    for r in r0..r0 + rn {
                        for c in 0..NUM_COLS {
                            let ch = digit_char(st.lang, r, c);
                            if ch == ' ' {
                                continue;
                            }
                            let idx = KEY_DIGIT0 + (r * NUM_COLS + c) as i32;
                            let x = NUM_X0 + c as i32 * NUM_STEP_X;
                            let y = KEY_Y0 + r as i32 * KEY_STEP_Y;
                            let pressed = st.pressed_key == idx && st.pressed_until.is_some();
                            // Persian digits on the card grey, Latin digits on the lighter grey.
                            let bg = if r < 2 { p.card2 } else { p.card3 };
                            round_rect(api, x, y, NUM_W, KEY_H, 12, if pressed { p.accent } else { bg });
                            let mut b = [0u8; 4];
                            let s = ch.encode_utf8(&mut b);
                            st.sc.centered(api, x + NUM_W / 2, y + KEY_H / 2 - BODY.vc, s, if pressed { p.on_accent } else { p.text }, NUM_W - 6, &BODY);
                        }
                    }
                }
            }
            draw_key(api, st, p, KEY_BACK, BACK_X, BOT_Y, BACK_W, BOT_H, proto::LB_DEL, "پاک", "Del", p.card3, p.text);
            draw_key(api, st, p, KEY_SPACE, SPACE_X, BOT_Y, SPACE_W, BOT_H, proto::LB_SPACE, "فاصله", "Space", p.card3, p.text);
            let can_send = st.draft_len > 0;
            draw_key(
                api,
                st,
                p,
                KEY_SEND,
                SEND_X,
                BOT_Y,
                SEND_W,
                BOT_H,
                proto::LB_SEND,
                "ارسال",
                "Send",
                if can_send { p.accent } else { p.card2 },
                if can_send { p.on_accent } else { p.dim },
            );
        } else {
            for i in 0..EMOJI_TEXT.len() {
                let col = (i % 4) as i32;
                let row = (i / 4) as i32;
                let x = EMO_X0 + col * EMO_STEP;
                let y = EMO_Y0 + row * EMO_STEP;
                let pressed = st.pressed_key == KEY_EMOJI0 + i as i32 && st.pressed_until.is_some();
                round_rect(api, x, y, EMO_CELL, EMO_CELL, 20, if pressed { p.accent } else { p.card2 });
                draw_emoji(api, i, x + 16, y + 16);
            }
            ui_centered(api, st, proto::LB_TAP_SEND, "برای ارسال لمس کنید", "Tap to send", CX, 370, p.dim, 320, &SMALL);
        }

        draw_toast(api, st, now, 104);
    }

    /// The list of the last messages: newest first, four per page; the crown scrolls, a tap opens the message.
    fn draw_history(api: &Api, st: &mut State, now: u32) {
        let p = pal_of(st);
        ui_centered(api, st, proto::LB_HISTORY, "تاریخچه", "History", CX, HS_TITLE_Y, p.text, 260, &BIG);
        ui_centered(api, st, proto::LB_HIST_SUB, "برای پاسخ، یک پیام را لمس کن", "Tap a message to reply to it", CX, HS_SUB_Y, p.dim, 320, &SMALL);

        if st.hist_n == 0 {
            ui_centered(api, st, proto::LB_HIST_EMPTY, "تاریخچه خالی است", "History is empty", CX, 190, p.text, 300, &BODY);
            ui_centered(api, st, proto::LB_HIST_KEEP, "پیام‌های تازه این‌جا می‌مانند", "New messages stay here", CX, 224, p.dim, 320, &SMALL);
            return;
        }
        let max = st.hist_n.saturating_sub(HS_VIS);
        if st.hist_scroll > max {
            st.hist_scroll = max;
        }
        for i in 0..HS_VIS {
            let j = st.hist_scroll + i;
            if j >= st.hist_n {
                break;
            }
            let slot = (st.hist_next + HIST_MAX - 1 - j) % HIST_MAX;
            let h = &st.hist[slot];
            let y = HS_VIEW_Y + i as i32 * HS_STEP;
            let current = j == st.view_back;
            let x = HS_CARD_X;
            let w = HS_CARD_W;
            if current {
                round_rect(api, x - 2, y - 2, w + 4, HS_CARD_H + 4, 20, p.accent);
                round_rect(api, x, y, w, HS_CARD_H, 18, p.card2);
            } else {
                round_rect(api, x - 1, y - 1, w + 2, HS_CARD_H + 2, 19, p.edge);
                round_rect(api, x, y, w, HS_CARD_H, 18, p.card);
            }
            // index on the left, app dot on the right, sender and a one-line snippet right-aligned
            let mut ib = [0u8; 16];
            let inx = push_num(&mut ib, 0, (j + 1) as u32, st.lang);
            let idx_s = core::str::from_utf8(&ib[..inx]).unwrap_or("");
            st.sc.centered(api, x + 24, y + HS_CARD_H / 2 - SMALL.vc, idx_s, p.dim, 28, &SMALL);
            let raw_app = core::str::from_utf8(&h.app[..h.alen as usize]).unwrap_or("");
            let sender = core::str::from_utf8(&h.sender[..h.slen as usize]).unwrap_or("");
            let sender = if sender.is_empty() { unknown_label(st.lang) } else { sender };
            circle(api, x + w - 22, y + 21, 4, app_color(raw_app, p));
            st.sc.right(api, x + w - 36, y + 5, sender, if current { p.accent } else { p.text }, w - 96, &BODY);
            let txt = core::str::from_utf8(&h.text[..h.tlen as usize]).unwrap_or("");
            if h.bmp {
                if builtin_lang(st.lang) {
                    let one = if is_fa(st.lang) { "پیام به زبانی دیگر" } else { "Message in another language" };
                    st.sc.right(api, x + w - 36, y + 32, one, p.dim, 242, &SMALL);
                } else {
                    ui_right(api, st, proto::LB_OTHER_LANG, "", "", x + w - 36, y + 32, p.dim, 242, &SMALL);
                }
            } else {
                st.sc.right(api, x + w - 36, y + 32, txt.lines().next().unwrap_or(""), p.dim, w - 96, &SMALL);
            }
        }
        // page dots when there are more messages than fit
        if st.hist_n > HS_VIS {
            let pages = st.hist_n - HS_VIS + 1;
            let total = (pages as i32 - 1) * 14;
            for k in 0..pages {
                let dx = CX - total / 2 + k as i32 * 14;
                let on = k == st.hist_scroll;
                circle(api, dx, 372, if on { 4 } else { 3 }, if on { p.accent } else { p.card3 });
            }
        }
        draw_toast(api, st, now, 150);
    }

    /// Settings: six theme swatches, the vibration switch and the language switch.
    fn draw_settings(api: &Api, st: &mut State, now: u32) {
        let p = pal_of(st);
        ui_centered(api, st, proto::LB_SETTINGS, "تنظیمات", "Settings", CX, ST_TITLE_Y, p.text, 260, &BIG);
        ui_centered(api, st, proto::LB_THEME, "پوستهٔ رنگ", "Colour theme", CX, ST_LABEL_Y, p.dim, 280, &SMALL);

        // theme swatches: each one shows its own accent
        for i in 0..THEMES {
            let sx = CX + i as i32 * ST_SW_SP - ((THEMES as i32 - 1) * ST_SW_SP) / 2;
            let tp = &PALS[i as usize];
            if st.theme == i {
                circle(api, sx, ST_SW_Y, ST_SW_R + 5, p.text);
                circle(api, sx, ST_SW_Y, ST_SW_R + 3, p.card);
                circle(api, sx, ST_SW_Y, ST_SW_R, tp.accent);
                circle(api, sx, ST_SW_Y, 4, tp.card);
            } else {
                circle(api, sx, ST_SW_Y, ST_SW_R, tp.accent);
                circle(api, sx, ST_SW_Y, ST_SW_R - 4, tp.card2);
                circle(api, sx, ST_SW_Y, 4, tp.accent_hi);
            }
        }

        // vibration switch row (the language is chosen on the phone now)
        {
            let ry = ST_ROW1_Y;
            let on = st.vib;
            round_rect(api, ST_ROW_X - 1, ry - 1, ST_ROW_W + 2, ST_ROW_H + 2, 20, p.edge);
            round_rect(api, ST_ROW_X, ry, ST_ROW_W, ST_ROW_H, 19, p.card);
            let cy = ry + ST_ROW_H / 2;
            ui_right(api, st, proto::LB_VIBRATION, "لرزش", "Vibration", ST_ROW_X + ST_ROW_W - 20, cy - BODY.vc, p.text, 120, &BODY);
            // the switch: a pill on the left with a knob on its left side and the current value beside it
            let tx = ST_TOG_X;
            let ty = cy - ST_TOG_H / 2;
            let (tbg, tfg) = if on { (p.accent, p.on_accent) } else { (p.card3, p.dim) };
            round_rect(api, tx - 1, ty - 1, ST_TOG_W + 2, ST_TOG_H + 2, ST_TOG_H / 2 + 1, p.edge);
            round_rect(api, tx, ty, ST_TOG_W, ST_TOG_H, ST_TOG_H / 2, tbg);
            circle(api, tx + 17, cy, 10, if on { p.on_accent } else { p.text });
            let (id, fa, en) = if on { (proto::LB_ON, "روشن", "On") } else { (proto::LB_OFF, "خاموش", "Off") };
            ui_centered(api, st, id, fa, en, tx + 66, cy - SMALL.vc, tfg, ST_TOG_W - 38, &SMALL);
        }

        // footer: version and two hints
        let ver = if is_fa(st.lang) {
            "Watch Replies X · نسخهٔ ۳"
        } else if is_en(st.lang) {
            "Watch Replies X · version 3"
        } else {
            "Watch Replies X · v3"
        };
        st.sc.centered(api, CX, ST_FOOT_Y, ver, p.dim, 300, &SMALL);
        ui_centered(api, st, proto::LB_FOOT_PHONE, "از اپ گوشی هم قابل تنظیم است", "Also set from the phone app", CX, ST_FOOT_Y + 28, p.dim, 300, &SMALL);
        ui_centered(api, st, proto::LB_FOOT_CROWN, "فشار تاج = بازگشت", "Press the crown to go back", CX, ST_FOOT_Y + 52, p.dim, 300, &SMALL);
        draw_toast(api, st, now, 176);
    }

    fn draw(api: &Api, st: &mut State, now: u32) {
        let p = pal_of(st);
        rect(api, 0, 0, W, W, p.bg);
        // a thin watch-dial frame near the edge of the round panel
        ring(api, CX, CX, 230, 2, p.ring);
        match st.screen {
            Screen::Main => draw_main(api, st, now),
            Screen::Composer => draw_composer(api, st, now),
            Screen::Alert => draw_alert(api, st, now),
            Screen::History => draw_history(api, st, now),
            Screen::Settings => draw_settings(api, st, now),
        }
        api.show();
    }

    // ---- event loop ----

    fn next_wait(st: &State, now: u32) -> u32 {
        let mut w = 1000u32;
        let mut consider = |t: Option<u32>| {
            if let Some(t) = t {
                let d = t.wrapping_sub(now) as i32;
                let d = if d < 1 { 1 } else { d as u32 };
                if d < w {
                    w = d;
                }
            }
        };
        consider(st.ping_at);
        consider(st.buzz_until);
        consider(st.toast_until);
        consider(st.crown_at);
        consider(st.card_flash_until);
        consider(st.pressed_until);
        consider(st.bmp_req_at);
        consider(st.lb_req_at);
        if st.rx_seen {
            consider(Some(st.last_rx.wrapping_add(CONN_MS)));
        }
        if st.crown_at.is_some() && w > 60 {
            w = 60; // keep redrawing while a quick reply is armed so the dwell bar moves
        }
        w
    }

    /// Blocks until RESUME (true) or BUTTON (false, leave the app).
    fn paused(api: &Api) -> bool {
        api.vibrate(0, HZ);
        loop {
            match api.event(u32::MAX).map(|e| e.kind) {
                Some(RESUME) => return true,
                Some(BUTTON) => return false,
                _ => {}
            }
        }
    }

    fn main(api: &'static Api) -> i32 {
        // SAFETY: the app has one thread and this is the only reference to STATE.
        let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
        api.own_back(true);
        load_cfg(api, st);
        let _ = refresh_clock(api, st);
        let now = api.now();
        let _ = api.send(b"CMD:SYNC");
        let _ = api.send(b"PING");
        st.ping_at = Some(now.wrapping_add(PING_MS));
        st.dirty = true;

        loop {
            let now = api.now();

            // The clock on the main screen follows the watch time minute by minute.
            if refresh_clock(api, st) && st.screen == Screen::Main {
                st.dirty = true;
            }

            // Timers: vibration, flashes, toast, crown auto-send.
            if let Some(t) = st.buzz_until {
                if due(now, t) {
                    api.vibrate(0, HZ);
                    st.buzz_until = None;
                }
            }
            if let Some(t) = st.card_flash_until {
                if due(now, t) {
                    st.card_flash_until = None;
                    st.dirty = true;
                }
            }
            if let Some(t) = st.pressed_until {
                if due(now, t) {
                    st.pressed_until = None;
                    st.pressed_key = -1;
                    st.dirty = true;
                }
            }
            if let Some(t) = st.toast_until {
                if due(now, t) {
                    st.toast_until = None;
                    st.dirty = true;
                }
            }
            if let Some(t) = st.crown_at {
                if due(now, t) {
                    st.crown_at = None;
                    let idx = st.sel.min(QUICK_N - 1);
                    let mut qb = [0u8; Q_TEXT_MAX];
                    let qn = quick_copy(st, idx, &mut qb);
                    let _ = send_text_reply(api, st, now, core::str::from_utf8(&qb[..qn]).unwrap_or(""));
                }
            }
            if st.crown_at.is_some() {
                st.dirty = true;
            }

            // Phone link: a PONG (or any host frame) within CONN_MS means connected.
            let connected = st.rx_seen && !due(now, st.last_rx.wrapping_add(CONN_MS));
            if connected != st.conn_shown {
                st.conn_shown = connected;
                st.dirty = true;
            }
            if st.ping_at.is_none_or(|t| due(now, t)) {
                let r = api.send(b"PING");
                if r == -107 && st.rx_seen {
                    st.rx_seen = false;
                }
                st.ping_at = Some(now.wrapping_add(if st.rx_seen { PING_MS } else { 1_200 }));
            }

            // A history message whose text the phone rendered: ask the phone for its bitmap again.
            if st.bmp_want != 0 && st.bmp_req_at.is_none_or(|t| due(now, t)) {
                if !st.has_msg || st.bmp_want != st.msg_id || st.bmp_id == st.bmp_want {
                    st.bmp_want = 0;
                    st.bmp_req_at = None;
                    st.dirty = true;
                } else {
                    let mut rb = [0u8; 24];
                    let mut n = push_str(&mut rb, 0, "CMD:BITMAP:");
                    n = push_num_en(&mut rb, n, st.bmp_want as u32);
                    if api.send(&rb[..n]) >= 0 {
                        st.bmp_req_at = Some(now.wrapping_add(1_200));
                    }
                }
            }

            if st.dirty {
                draw(api, st, now);
                st.dirty = false;
            }
            lb_service(api, st, now);

            let wait = next_wait(st, now);
            let mut ev = api.event(wait);
            while let Some(e) = ev {
                let t = api.now();
                match e.kind {
                    BUTTON => {
                        if st.screen != Screen::Main {
                            // The crown press closes the alert / keyboard / history / settings and shows the message.
                            if st.screen == Screen::Alert {
                                st.scroll = 0;
                            }
                            st.screen = Screen::Main;
                            st.pressed_key = -1;
                            st.pressed_until = None;
                            st.crown_at = None;
                            st.dirty = true;
                        } else if st.crown_at.is_some() {
                            // A press while a quick reply is armed cancels the countdown instead of leaving.
                            st.crown_at = None;
                            st.dirty = true;
                        } else {
                            api.vibrate(0, HZ);
                            api.own_back(false);
                            return 0;
                        }
                    }
                    CROWN => handle_crown(st, e.delta, t),
                    TOUCH_DOWN => handle_touch(api, st, e.x as i32, e.y as i32, t),
                    PAUSE => {
                        st.buzz_until = None;
                        if st.screen == Screen::Alert {
                            // The alert is gone once the screen sleeps; the message stays on the main screen.
                            st.screen = Screen::Main;
                            st.pressed_key = -1;
                            st.pressed_until = None;
                        }
                        if !paused(api) {
                            api.own_back(false);
                            return 0;
                        }
                        let n = api.now();
                        st.rx_seen = false;
                        st.last_rx = 0;
                        st.ping_at = Some(n);
                        st.crown_at = None;
                        st.pressed_key = -1;
                        st.pressed_until = None;
                        st.toast_until = None;
                        let _ = refresh_clock(api, st);
                        // Ask the phone for the current message again; messages were refused while paused.
                        let _ = api.send(b"CMD:SYNC");
                        st.dirty = true;
                    }
                    _ => {}
                }
                ev = api.event(0);
            }

            let mut buf = [0u8; MSG_MAX];
            while let Some(m) = api.recv(&mut buf) {
                let t = api.now();
                on_frame(api, st, m, t);
            }
        }
    }
