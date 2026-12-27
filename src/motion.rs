//! Animation helpers shared by the dynamic parts of the UI.
//!
//! Everything here is time-based and frame-rate independent: callers pass the
//! frame delta from egui (`Context::input(|input| input.stable_dt)`) and ask for
//! a repaint while an animation is still running. No animation ever starts a
//! scan, a move, or any other background work.

#[cfg(feature = "legacy-egui")]
mod legacy {
    use eframe::egui::epaint::PathShape;
    use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke};

    /// Duration of the palette cross-fade when the appearance changes.
    pub const PALETTE_FADE_SECONDS: f32 = 0.28;
    /// Default smoothing constant for [`approach`]: larger is slower.
    pub const DEFAULT_SMOOTHING: f32 = 0.09;

    /// Ease-out curve used for one-shot transitions.
    pub fn ease_out_cubic(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }

    /// Blend two colours channel by channel.
    pub fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let blend = |from: u8, to: u8| {
            (f32::from(from) + (f32::from(to) - f32::from(from)) * t).round() as u8
        };
        Color32::from_rgba_unmultiplied(
            blend(from.r(), to.r()),
            blend(from.g(), to.g()),
            blend(from.b(), to.b()),
            blend(from.a(), to.a()),
        )
    }

    /// Move `current` towards `target` with exponential smoothing.
    ///
    /// Returns `true` while the value is still visibly animating, so the caller can
    /// request another repaint.
    pub fn approach(current: &mut f32, target: f32, delta_seconds: f32, smoothing: f32) -> bool {
        let step = 1.0 - (-delta_seconds.max(0.0) / smoothing.max(0.001)).exp();
        *current += (target - *current) * step;
        if (*current - target).abs() < 0.002 {
            *current = target;
            false
        } else {
            true
        }
    }

    /// Sample a circular arc into points, ready for a stroked vector path.
    pub fn arc_points(
        center: Pos2,
        radius: f32,
        start_radians: f32,
        sweep_radians: f32,
    ) -> Vec<Pos2> {
        let segments = ((sweep_radians.abs() / 0.35).ceil() as usize).clamp(2, 96);
        (0..=segments)
            .map(|index| {
                let angle = start_radians + sweep_radians * index as f32 / segments as f32;
                Pos2::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            })
            .collect()
    }

    /// Paint an indeterminate progress ring (track plus a rotating sweep).
    pub fn paint_spinner(
        painter: &egui::Painter,
        rect: Rect,
        time: f32,
        color: Color32,
        track: Color32,
    ) {
        let radius = rect.width().min(rect.height()) / 2.0 - 1.5;
        if radius <= 1.0 {
            return;
        }
        let center = rect.center();
        let thickness = (rect.width() * 0.11).clamp(1.5, 2.5);
        painter.add(Shape::Path(PathShape::closed_line(
            arc_points(center, radius, 0.0, std::f32::consts::TAU),
            Stroke::new(thickness, track),
        )));
        let start = time * 2.6;
        painter.add(Shape::Path(PathShape::line(
            arc_points(center, radius, start, 1.7),
            Stroke::new(thickness + 0.4, color),
        )));
    }

    /// Paint a determinate gauge arc: a 270° track filled from the lower left.
    #[allow(dead_code)]
    pub fn paint_gauge(
        painter: &egui::Painter,
        rect: Rect,
        fraction: f32,
        color: Color32,
        track: Color32,
        thickness: f32,
    ) {
        let radius = rect.width().min(rect.height()) / 2.0 - thickness / 2.0 - 1.0;
        if radius <= 1.0 {
            return;
        }
        let center = rect.center();
        let start = std::f32::consts::PI * 0.75;
        let sweep = std::f32::consts::PI * 1.5;
        painter.add(Shape::Path(PathShape::line(
            arc_points(center, radius, start, sweep),
            Stroke::new(thickness, track),
        )));
        let filled = sweep * fraction.clamp(0.0, 1.0);
        if filled > 0.01 {
            painter.add(Shape::Path(PathShape::line(
                arc_points(center, radius, start, filled),
                Stroke::new(thickness, color),
            )));
        }
    }

    /// Draw an indeterminate progress ring next to a status label.
    ///
    /// The caller keeps repainting while a scan runs, which is what animates it.
    pub fn spinner(ui: &mut egui::Ui, diameter: f32, color: Color32) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::Vec2::splat(diameter), egui::Sense::hover());
        let time = ui.input(|input| input.time) as f32;
        paint_spinner(
            ui.painter(),
            rect,
            time,
            color,
            ui.visuals().weak_text_color(),
        );
        response
    }

    /// Animated gauge for a percentage reading; remembers its own animated value.
    #[derive(Default)]
    #[allow(dead_code)]
    pub struct Gauge {
        displayed: f32,
    }

    #[allow(dead_code)]
    impl Gauge {
        /// Draw the gauge and return the response; repaints while it animates.
        pub fn show(
            ui: &mut egui::Ui,
            gauge: &mut Gauge,
            diameter: f32,
            fraction: Option<f32>,
            color: Color32,
        ) -> egui::Response {
            let (rect, response) =
                ui.allocate_exact_size(egui::Vec2::splat(diameter), egui::Sense::hover());
            let target = fraction.unwrap_or(0.0).clamp(0.0, 1.0);
            let delta = ui.input(|input| input.stable_dt).min(0.1);
            let animating = approach(&mut gauge.displayed, target, delta, DEFAULT_SMOOTHING);
            let track = ui.visuals().weak_text_color();
            paint_gauge(
                ui.painter(),
                rect,
                gauge.displayed,
                color,
                track,
                (diameter * 0.09).clamp(2.0, 6.0),
            );
            let text = match fraction {
                Some(_) => format!("{:.0}%", gauge.displayed * 100.0),
                None => "–".to_owned(),
            };
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(diameter * 0.3),
                color,
            );
            if animating {
                ui.ctx().request_repaint();
            }
            response
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{approach, arc_points, ease_out_cubic, lerp_color, paint_gauge, paint_spinner};
        use eframe::egui::{Color32, Rect, pos2, vec2};

        #[test]
        fn ease_out_cubic_is_bounded_and_monotonic() {
            assert!(ease_out_cubic(0.0).abs() < f32::EPSILON);
            assert!((ease_out_cubic(1.0) - 1.0).abs() < f32::EPSILON);
            let mut previous = 0.0;
            for step in 0..=20 {
                let value = ease_out_cubic(step as f32 / 20.0);
                assert!(value >= previous, "not monotonic at {step}");
                previous = value;
            }
        }

        #[test]
        fn approach_converges_without_overshooting() {
            let mut value = 0.0;
            let mut frames = 0;
            let mut animating = true;
            while animating && frames < 300 {
                animating = approach(&mut value, 1.0, 1.0 / 60.0, 0.09);
                assert!(value <= 1.0, "overshot to {value}");
                frames += 1;
            }
            assert!(!animating, "did not settle");
            assert!((value - 1.0).abs() < 0.01, "settled at {value}");
            assert!(frames < 120, "took {frames} frames");
        }

        #[test]
        fn colour_lerp_hits_both_endpoints_and_the_middle() {
            let from = Color32::from_rgb(0, 0, 0);
            let to = Color32::from_rgb(255, 255, 255);
            assert_eq!(lerp_color(from, to, 0.0), from);
            assert_eq!(lerp_color(from, to, 1.0), to);
            let middle = lerp_color(from, to, 0.5);
            assert!((i32::from(middle.r()) - 128).abs() <= 1, "{middle:?}");
        }

        #[test]
        fn spinner_and_gauge_stay_inside_their_rect() {
            let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(32.0, 32.0));
            for step in 0..8 {
                let ring = arc_points(rect.center(), 14.0, step as f32 * 0.7, 1.7);
                assert!(
                    ring.iter().all(|point| rect.contains(*point)),
                    "ring escapes its rect"
                );
            }
            let filled = arc_points(
                rect.center(),
                13.0,
                std::f32::consts::PI * 0.75,
                std::f32::consts::PI,
            );
            assert!(filled.iter().all(|point| rect.contains(*point)));

            // The painters accept the same geometry and emit vector shapes.
            let context = eframe::egui::Context::default();
            let mut output = context.run_ui(Default::default(), |ui| {
                let rect = ui.available_rect_before_wrap();
                paint_spinner(ui.painter(), rect, 1.25, Color32::WHITE, Color32::GRAY);
                paint_gauge(ui.painter(), rect, 0.4, Color32::WHITE, Color32::GRAY, 3.0);
            });
            assert!(output.shapes.len() >= 4, "expected vector shapes");
            // No renderer is attached in this unit test; drop the upload queue.
            output.textures_delta.clear();
        }
    }
}

#[cfg(feature = "legacy-egui")]
pub use legacy::*;
