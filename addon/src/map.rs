//! W A S D on the world map: a share of the screen per second, whatever the zoom. Pure.

/// The way the picture goes this step, as shares of the screen's width and height: against the way
/// the view goes. `held` = up, down, left, right; `speed` = screen heights a second.
pub fn shift(held: [bool; 4], held_ms: u64, dt_ms: u64, speed: f32, aspect: f32) -> (f32, f32) {
    let [up, down, left, right] = held.map(|h| f32::from(u8::from(h)));
    let (x, y) = (right - left, down - up);
    let diagonal = if x != 0.0 && y != 0.0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
    let ramp = 0.3 + 0.7 * (held_ms as f32 / 150.0).min(1.0);
    let way = speed * dt_ms.min(50) as f32 / 1000.0 * ramp * diagonal;
    (-x * way / aspect.max(0.1), -y * way)
}

#[cfg(test)]
mod tests {
    use super::shift;

    #[test]
    fn the_picture_goes_against_the_view_and_as_far_both_ways() {
        let near = |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5, "{a:?} {b:?}");
        near(shift([true, false, false, false], 1000, 10, 1.0, 2.0), (0.0, 0.01));
        near(shift([false, false, false, true], 1000, 10, 1.0, 2.0), (-0.005, 0.0));
        near(shift([false, false, true, true], 1000, 10, 1.0, 2.0), (0.0, 0.0));
        let (x, y) = shift([false, true, false, true], 1000, 10, 1.0, 1.0);
        assert!((x.hypot(y) - 0.01).abs() < 1e-5, "no faster on the slant");
        assert!(shift([true, false, false, false], 0, 10, 1.0, 1.0).1 < 0.004, "starts gently");
    }
}
