#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod game;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::game::{
        fill_rotated_rect, Game, StepEvent, BALL_HALF, DIGITS, HALF_U, HALF_V, LETTER_C, LETTER_I,
        LETTER_N, LETTER_P, LETTER_U, LETTER_W, PADDLE_HALF_H, PADDLE_HALF_W, PADDLE_U, RAIL_THICK,
        WIN_SCORE,
    };
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN};
    use cmf_wp2_ui::haptic::{Motor, Pattern};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const BLACK: u16 = 0x0000;
    const WHITE: u16 = 0xFFFF;
    const FRAME_MS: u32 = 33;

    const HIT_BUZZ: Pattern = Pattern::new(&[(320, 18), (0, 0)]);
    const WALL_BUZZ: Pattern = Pattern::new(&[(180, 12), (0, 0)]);
    const SCORE_BUZZ: Pattern = Pattern::new(&[(450, 30), (0, 60), (450, 30), (0, 0)]);

    fn rect_r(api: &Api, u0: i32, u1: i32, v0: i32, v1: i32, color: u16) {
        fill_rotated_rect(u0, u1, v0, v1, &mut |x, y, w| {
            api.rect(x, y, w, 1, color);
        });
    }

    fn draw_glyph(api: &Api, glyph: [u8; 5], u0: i32, v0: i32, cell: i32, color: u16) {
        for (row, &bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 != 0 {
                    let cu = u0 + col * cell;
                    let cv = v0 + row as i32 * cell;
                    rect_r(api, cu, cu + cell, cv, cv + cell, color);
                }
            }
        }
    }

    fn draw_net(api: &Api) {
        let mut v = -HALF_V + RAIL_THICK + 6;
        while v + 10 <= HALF_V - RAIL_THICK - 4 {
            rect_r(api, -1, 1, v, v + 10, WHITE);
            v += 20;
        }
    }

    fn draw_scores(api: &Api, g: &Game) {
        let cpu = (g.cpu_score.min(9)) as usize;
        let ply = (g.player_score.min(9)) as usize;
        draw_glyph(api, DIGITS[cpu], -46, -180, 6, WHITE);
        draw_glyph(api, DIGITS[ply], 28, -180, 6, WHITE);
    }

    fn draw_paddle(api: &Api, center_u: i32, center_v: i32, color: u16) {
        rect_r(
            api,
            center_u - PADDLE_HALF_W,
            center_u + PADDLE_HALF_W,
            center_v - PADDLE_HALF_H,
            center_v + PADDLE_HALF_H,
            color,
        );
    }

    fn draw_ball(api: &Api, u: i32, v: i32, color: u16) {
        rect_r(api, u - BALL_HALF, u + BALL_HALF, v - BALL_HALF, v + BALL_HALF, color);
    }

    fn draw_banner(api: &Api, player_won: bool) {
        let glyphs = if player_won {
            [LETTER_W, LETTER_I, LETTER_N]
        } else {
            [LETTER_C, LETTER_P, LETTER_U]
        };
        let mut u = -34;
        for glyph in glyphs {
            draw_glyph(api, glyph, u, -16, 6, WHITE);
            u += 25;
        }
    }

    fn draw_full(api: &Api, g: &Game) {
        api.rect(0, 0, api.width, api.height, BLACK);
        // Top and bottom rails.
        rect_r(api, -HALF_U, HALF_U, -HALF_V, -HALF_V + RAIL_THICK - 1, WHITE);
        rect_r(api, -HALF_U, HALF_U, HALF_V - RAIL_THICK + 1, HALF_V, WHITE);
        draw_net(api);
        draw_scores(api, g);
        draw_paddle(api, PADDLE_U, g.player_v, WHITE);
        draw_paddle(api, -PADDLE_U, g.cpu_v, WHITE);
        if g.over {
            draw_banner(api, g.player_score >= WIN_SCORE);
        } else {
            draw_ball(api, g.ball_u(), g.ball_v(), WHITE);
        }
        api.show();
    }

    fn draw_step(
        api: &Api,
        g: &Game,
        old_bu: i32,
        old_bv: i32,
        old_pv: i32,
        old_cv: i32,
    ) {
        let bu = g.ball_u();
        let bv = g.ball_v();
        if old_pv != g.player_v {
            rect_r(
                api,
                PADDLE_U - PADDLE_HALF_W - 1,
                PADDLE_U + PADDLE_HALF_W + 1,
                old_pv - PADDLE_HALF_H - 1,
                old_pv + PADDLE_HALF_H + 1,
                BLACK,
            );
            draw_paddle(api, PADDLE_U, g.player_v, WHITE);
        }
        if old_cv != g.cpu_v {
            rect_r(
                api,
                -PADDLE_U - PADDLE_HALF_W - 1,
                -PADDLE_U + PADDLE_HALF_W + 1,
                old_cv - PADDLE_HALF_H - 1,
                old_cv + PADDLE_HALF_H + 1,
                BLACK,
            );
            draw_paddle(api, -PADDLE_U, g.cpu_v, WHITE);
        }
        if old_bu != bu || old_bv != bv {
            rect_r(
                api,
                old_bu - BALL_HALF - 1,
                old_bu + BALL_HALF + 1,
                old_bv - BALL_HALF - 1,
                old_bv + BALL_HALF + 1,
                BLACK,
            );
            // Restore net, rails, or score glyphs if the erased ball overlapped them.
            if old_bv.abs() >= HALF_V - RAIL_THICK - BALL_HALF - 2 {
                rect_r(api, -HALF_U, HALF_U, -HALF_V, -HALF_V + RAIL_THICK - 1, WHITE);
                rect_r(api, -HALF_U, HALF_U, HALF_V - RAIL_THICK + 1, HALF_V, WHITE);
            }
            if old_bu.abs() <= 14 {
                draw_net(api);
            }
            draw_ball(api, bu, bv, WHITE);
        }
        api.show();
    }

    fn quit(api: &Api, motor: &mut Motor) -> i32 {
        motor.off();
        api.keep_screen_on(false);
        0
    }

    fn main(api: &'static Api) -> i32 {
        api.status_bar(false);
        api.keep_screen_on(true);

        let mut motor = Motor::new(api);
        let mut g = Game::new(api.now() ^ 0x2F6E_2B1);
        draw_full(api, &g);

        let mut next_frame = api.now().wrapping_add(FRAME_MS);
        let mut old_bu = g.ball_u();
        let mut old_bv = g.ball_v();
        let mut old_pv = g.player_v;
        let mut old_cv = g.cpu_v;

        loop {
            motor.update();
            let now = api.now();
            let wait_frame = (next_frame.wrapping_sub(now) as i32).max(0) as u32;
            let wait = motor.wait().map_or(wait_frame, |m| m.min(wait_frame));

            if let Some(ev) = api.event(wait) {
                match ev.kind {
                    BUTTON => return quit(api, &mut motor),
                    PAUSE => {
                        motor.off();
                        api.keep_screen_on(false);
                        loop {
                            match api.event(u32::MAX).map(|e| e.kind) {
                                Some(RESUME) => break,
                                Some(BUTTON) => return quit(api, &mut motor),
                                _ => {}
                            }
                        }
                        api.keep_screen_on(true);
                        draw_full(api, &g);
                        old_bu = g.ball_u();
                        old_bv = g.ball_v();
                        old_pv = g.player_v;
                        old_cv = g.cpu_v;
                        next_frame = api.now().wrapping_add(FRAME_MS);
                    }
                    RESUME => {
                        draw_full(api, &g);
                        next_frame = api.now().wrapping_add(FRAME_MS);
                    }
                    CROWN if ev.delta != 0 => {
                        g.crown(ev.delta);
                    }
                    TOUCH_DOWN if g.over => {
                        g.reset_match(api.now());
                        draw_full(api, &g);
                        old_bu = g.ball_u();
                        old_bv = g.ball_v();
                        old_pv = g.player_v;
                        old_cv = g.cpu_v;
                        next_frame = api.now().wrapping_add(FRAME_MS);
                    }
                    _ => {}
                }
                continue;
            }

            if (api.now().wrapping_sub(next_frame) as i32) >= 0 {
                next_frame = api.now().wrapping_add(FRAME_MS);
                let step_ev = g.step();
                match step_ev {
                    StepEvent::WallHit => motor.play(WALL_BUZZ),
                    StepEvent::PaddleHit => motor.play(HIT_BUZZ),
                    StepEvent::Scored => {
                        motor.play(SCORE_BUZZ);
                        draw_full(api, &g);
                        old_bu = g.ball_u();
                        old_bv = g.ball_v();
                        old_pv = g.player_v;
                        old_cv = g.cpu_v;
                        continue;
                    }
                    StepEvent::None => {}
                }
                if !g.over && (old_bu != g.ball_u() || old_bv != g.ball_v() || old_pv != g.player_v || old_cv != g.cpu_v) {
                    draw_step(api, &g, old_bu, old_bv, old_pv, old_cv);
                    old_bu = g.ball_u();
                    old_bv = g.ball_v();
                    old_pv = g.player_v;
                    old_cv = g.cpu_v;
                }
            }
        }
    }
}
