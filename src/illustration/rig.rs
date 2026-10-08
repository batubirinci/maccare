use eframe::egui::Vec2;

/// Computes affine transformation and opacity for a named SVG layer.
///
/// Returns a tuple containing:
/// - `translation_offset: Vec2` (pixel displacement)
/// - `rotation_radians: f32` (rotation angle in radians)
/// - `scale: f32` (relative layer scale factor)
/// - `opacity: f32` (normalized alpha factor in `[0.0, 1.0]`)
///
/// Recognizes named animation layers (`particles`, `sparkles`, `actor`, `progress`).
/// Other layers produce identity transform `(Vec2::ZERO, 0.0, 1.0, 1.0)`.
#[must_use]
pub fn layer_transform(
    layer_id: &str,
    time_seconds: f32,
    progress: f32,
    reduce_motion: bool,
) -> (Vec2, f32, f32, f32) {
    let safe_progress = if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };

    if reduce_motion {
        return match layer_id {
            "progress" => (Vec2::ZERO, 0.0, safe_progress, 1.0),
            _ => (Vec2::ZERO, 0.0, 1.0, 1.0),
        };
    }

    let safe_time = if !time_seconds.is_finite() || time_seconds < 0.0 {
        0.0
    } else {
        time_seconds
    };

    match layer_id {
        "particles" => {
            // Gentle upward drift, wrapping every 3.0 seconds
            let cycle = (safe_time % 3.0) / 3.0;
            let dy = -24.0 * cycle;
            let opacity = ((1.0 - (cycle - 0.5).abs() * 2.0) * 1.2).clamp(0.3, 1.0);
            (Vec2::new(0.0, dy), 0.0, 1.0, opacity)
        }
        "sparkles" => {
            // Twinkle oscillation
            let phase = (safe_time * 3.5).sin();
            let scale = 0.8 + 0.3 * phase;
            let opacity = 0.6 + 0.4 * phase;
            (Vec2::ZERO, 0.0, scale, opacity.clamp(0.2, 1.0))
        }
        "actor" => {
            // Broom sweep wiggle
            let wiggle = (safe_time * 5.0).sin() * 0.08;
            let bob = (safe_time * 2.5).cos() * 2.0;
            (Vec2::new(0.0, bob), wiggle, 1.0, 1.0)
        }
        "progress" => (Vec2::ZERO, 0.0, safe_progress, 1.0),
        _ => (Vec2::ZERO, 0.0, 1.0, 1.0),
    }
}
