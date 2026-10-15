//! Warm flat vector charts tessellated with Lyon.

use eframe::egui::{
    self, Color32, FontId, Mesh, Pos2, Rect, Stroke, Vec2,
    epaint::{Vertex, WHITE_UV},
};
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers, path::Path,
};

use crate::model::CleanCategory;

/// Bold dark border color used across all charts (#2C3442).
pub const BORDER_DARK: Color32 = Color32::from_rgb(44, 52, 66);

/// Warm flat coral color (#FF6B6B).
pub const COLOR_CORAL: Color32 = Color32::from_rgb(255, 107, 107);

/// Warm flat sunflower gold color (#FFC338).
pub const COLOR_SUNFLOWER: Color32 = Color32::from_rgb(255, 195, 56);

/// Warm flat mint teal color (#4ECDC4).
pub const COLOR_MINT: Color32 = Color32::from_rgb(78, 205, 196);

/// Warm flat peach color (#FF9B71).
pub const COLOR_PEACH: Color32 = Color32::from_rgb(255, 155, 113);

/// Color assigned to each cleanable category in the warm flat palette.
pub fn category_color(category: CleanCategory) -> Color32 {
    match category {
        CleanCategory::Caches => COLOR_CORAL,
        CleanCategory::Logs => COLOR_SUNFLOWER,
        CleanCategory::Development => COLOR_MINT,
        CleanCategory::BrowserCookies => COLOR_MINT,
        CleanCategory::BrowserHistory => COLOR_PEACH,
        CleanCategory::Downloads => COLOR_SUNFLOWER,
        CleanCategory::LargeFiles => COLOR_CORAL,
    }
}

/// Dynamic track background color based on light or dark appearance.
fn track_bg(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(45, 52, 70)
    } else {
        Color32::from_rgb(238, 232, 220)
    }
}

/// Dynamic chart border color ensuring high contrast in both light and dark modes.
fn chart_border(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        crate::theme::DARK_PALETTE.border
    } else {
        BORDER_DARK
    }
}

/// Format bytes as human-readable unit (B, KB, MB, GB, TB).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if b >= TB {
        format!("{:.1} TB", b / TB)
    } else if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

fn tessellate_fill(path: &Path, color: Color32) -> Option<Mesh> {
    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let mut tessellator = FillTessellator::new();
    let fill_opts = FillOptions::default().with_fill_rule(FillRule::NonZero);

    tessellator
        .tessellate_path(
            path,
            &fill_opts,
            &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| Vertex {
                pos: Pos2::new(v.position().x, v.position().y),
                uv: WHITE_UV,
                color,
            }),
        )
        .ok()?;

    Some(Mesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
        ..Default::default()
    })
}

fn tessellate_stroke(path: &Path, color: Color32, width: f32) -> Option<Mesh> {
    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let mut stroke_tessellator = StrokeTessellator::new();
    let stroke_opts = StrokeOptions::default().with_line_width(width);

    stroke_tessellator
        .tessellate_path(
            path,
            &stroke_opts,
            &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| Vertex {
                pos: Pos2::new(v.position().x, v.position().y),
                uv: WHITE_UV,
                color,
            }),
        )
        .ok()?;

    Some(Mesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
        ..Default::default()
    })
}

#[derive(Clone, Copy)]
struct Sector {
    center: Pos2,
    r_inner: f32,
    r_outer: f32,
    start_angle: f32,
    sweep_angle: f32,
}

#[derive(Clone, Copy)]
struct SectorStyle {
    fill: Color32,
    border: Color32,
    stroke_width: f32,
}

fn build_annular_sector_path(
    center: Pos2,
    r_inner: f32,
    r_outer: f32,
    start_angle: f32,
    sweep_angle: f32,
) -> Option<Path> {
    if sweep_angle.abs() < 0.001 || r_inner >= r_outer {
        return None;
    }
    let mut builder = Path::builder();
    let num_segments = ((sweep_angle.abs() / 0.12).ceil() as usize).clamp(4, 64);

    let p_start_outer = Pos2::new(
        center.x + r_outer * start_angle.cos(),
        center.y + r_outer * start_angle.sin(),
    );
    builder.begin(lyon_tessellation::geom::point(
        p_start_outer.x,
        p_start_outer.y,
    ));

    // Outer arc
    for i in 1..=num_segments {
        let frac = i as f32 / num_segments as f32;
        let theta = start_angle + sweep_angle * frac;
        let pt = Pos2::new(
            center.x + r_outer * theta.cos(),
            center.y + r_outer * theta.sin(),
        );
        builder.line_to(lyon_tessellation::geom::point(pt.x, pt.y));
    }

    // Inner arc in reverse
    for i in 0..=num_segments {
        let frac = 1.0 - (i as f32 / num_segments as f32);
        let theta = start_angle + sweep_angle * frac;
        let pt = Pos2::new(
            center.x + r_inner * theta.cos(),
            center.y + r_inner * theta.sin(),
        );
        builder.line_to(lyon_tessellation::geom::point(pt.x, pt.y));
    }

    builder.end(true);
    Some(builder.build())
}

fn paint_annular_sector(ui: &mut egui::Ui, sector: Sector, style: SectorStyle) {
    if sector.sweep_angle.abs() < 0.001 || sector.r_inner >= sector.r_outer {
        return;
    }

    if sector.sweep_angle.abs() > std::f32::consts::PI * 1.9 {
        let half = sector.sweep_angle / 2.0;
        let mut first = sector;
        first.sweep_angle = half;
        paint_annular_sector(ui, first, style);

        let mut second = sector;
        second.start_angle += half;
        second.sweep_angle = half;
        paint_annular_sector(ui, second, style);
        return;
    }

    if let Some(path) = build_annular_sector_path(
        sector.center,
        sector.r_inner,
        sector.r_outer,
        sector.start_angle,
        sector.sweep_angle,
    ) {
        if let Some(mesh) = tessellate_fill(&path, style.fill) {
            ui.painter().add(mesh);
        }
        let stroke_mesh = if style.stroke_width > 0.0 {
            tessellate_stroke(&path, style.border, style.stroke_width)
        } else {
            None
        };
        if let Some(mesh) = stroke_mesh {
            ui.painter().add(mesh);
        }
    }
}

fn stroke_circle(ui: &mut egui::Ui, center: Pos2, radius: f32, color: Color32, stroke_width: f32) {
    if radius <= 0.0 || stroke_width <= 0.0 {
        return;
    }
    let mut builder = Path::builder();
    let num_segments = 64;
    let p0 = Pos2::new(center.x + radius, center.y);
    builder.begin(lyon_tessellation::geom::point(p0.x, p0.y));
    for i in 1..=num_segments {
        let theta = std::f32::consts::TAU * (i as f32 / num_segments as f32);
        let pt = Pos2::new(
            center.x + radius * theta.cos(),
            center.y + radius * theta.sin(),
        );
        builder.line_to(lyon_tessellation::geom::point(pt.x, pt.y));
    }
    builder.end(true);
    let path = builder.build();
    if let Some(mesh) = tessellate_stroke(&path, color, stroke_width) {
        ui.painter().add(mesh);
    }
}

fn paint_donut_track(
    ui: &mut egui::Ui,
    center: Pos2,
    r_inner: f32,
    r_outer: f32,
    track_color: Color32,
    border_color: Color32,
    stroke_width: f32,
) {
    if r_inner >= r_outer {
        return;
    }
    let pi = std::f32::consts::PI;
    let mesh1 = build_annular_sector_path(center, r_inner, r_outer, 0.0, pi)
        .as_ref()
        .and_then(|p| tessellate_fill(p, track_color));
    if let Some(mesh) = mesh1 {
        ui.painter().add(mesh);
    }

    let mesh2 = build_annular_sector_path(center, r_inner, r_outer, pi, pi)
        .as_ref()
        .and_then(|p| tessellate_fill(p, track_color));
    if let Some(mesh) = mesh2 {
        ui.painter().add(mesh);
    }

    if stroke_width > 0.0 {
        stroke_circle(ui, center, r_outer, border_color, stroke_width);
        stroke_circle(ui, center, r_inner, border_color, stroke_width);
    }
}

/// Renders a data-driven storage donut ring chart with track background, used slice,
/// cleanable highlight slice, and bold border strokes (#2C3442).
pub fn storage_ring(
    ui: &mut egui::Ui,
    rect: Rect,
    used_bytes: u64,
    total_bytes: u64,
    cleanable_bytes: u64,
) {
    if !rect.is_finite() {
        return;
    }
    let max_radius = rect.width().min(rect.height()) / 2.0;
    if max_radius <= 4.0 {
        return;
    }

    let center = rect.center();
    let stroke_width = 2.0;
    let outer_radius = (max_radius - stroke_width).max(2.0);
    let thickness = (outer_radius * 0.30).clamp(8.0, 36.0);
    let inner_radius = (outer_radius - thickness).max(1.0);
    if inner_radius >= outer_radius {
        return;
    }

    let track_color = track_bg(ui);
    let border_color = chart_border(ui);

    // 1. Track background donut ring with bold outer and inner borders
    paint_donut_track(
        ui,
        center,
        inner_radius,
        outer_radius,
        track_color,
        border_color,
        stroke_width,
    );

    // 2. Data slices if total_bytes > 0
    if total_bytes > 0 {
        let total_f = total_bytes as f64;
        let used_clamped = used_bytes.min(total_bytes);
        let cleanable_clamped = cleanable_bytes.min(used_clamped);
        let regular_used = used_clamped.saturating_sub(cleanable_clamped);

        let tau = std::f32::consts::TAU;
        let regular_fraction = (regular_used as f64 / total_f) as f32;
        let cleanable_fraction = (cleanable_clamped as f64 / total_f) as f32;

        let regular_sweep = regular_fraction * tau;
        let cleanable_sweep = cleanable_fraction * tau;
        let start_angle = -std::f32::consts::FRAC_PI_2; // 12 o'clock

        // Used slice
        if regular_sweep > 0.005 {
            paint_annular_sector(
                ui,
                Sector {
                    center,
                    r_inner: inner_radius,
                    r_outer: outer_radius,
                    start_angle,
                    sweep_angle: regular_sweep,
                },
                SectorStyle {
                    fill: COLOR_MINT,
                    border: border_color,
                    stroke_width,
                },
            );
        }

        // Cleanable highlight slice
        if cleanable_sweep > 0.005 {
            let cleanable_start = start_angle + regular_sweep;
            paint_annular_sector(
                ui,
                Sector {
                    center,
                    r_inner: inner_radius,
                    r_outer: outer_radius,
                    start_angle: cleanable_start,
                    sweep_angle: cleanable_sweep,
                },
                SectorStyle {
                    fill: COLOR_CORAL,
                    border: border_color,
                    stroke_width,
                },
            );
        }

        // 3. Center percentage and cleanable summary text
        if inner_radius >= 26.0 {
            let used_pct = (used_clamped as f64 / total_f * 100.0) as f32;
            let text_color = ui.visuals().text_color();
            let font_size = (inner_radius * 0.48).clamp(12.0, 22.0);

            if cleanable_clamped > 0 && inner_radius >= 38.0 {
                let pct_y = center.y - font_size * 0.45;
                ui.painter().text(
                    Pos2::new(center.x, pct_y),
                    egui::Align2::CENTER_CENTER,
                    format!("{:.0}%", used_pct),
                    FontId::proportional(font_size),
                    text_color,
                );

                let sub_size = (font_size * 0.58).clamp(9.0, 13.0);
                let sub_y = center.y + font_size * 0.55;
                ui.painter().text(
                    Pos2::new(center.x, sub_y),
                    egui::Align2::CENTER_CENTER,
                    format_bytes(cleanable_clamped),
                    FontId::proportional(sub_size),
                    COLOR_CORAL,
                );
            } else {
                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    format!("{:.0}%", used_pct),
                    FontId::proportional(font_size),
                    text_color,
                );
            }
        }
    } else if inner_radius >= 26.0 {
        let text_color = ui.visuals().text_color();
        let font_size = (inner_radius * 0.48).clamp(12.0, 22.0);
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            "0%",
            FontId::proportional(font_size),
            text_color,
        );
    }
}

/// Renders a 180-degree semicircular gauge arc with track, active fill, and percentage text + label.
/// Handles NaN, values below 0.0, and values above 100.0 gracefully.
pub fn metric_gauge(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    percent: f32,
    stroke_color: Color32,
) {
    if !rect.is_finite() || rect.width() <= 8.0 || rect.height() <= 8.0 {
        return;
    }

    let stroke_width = 2.0;
    let label_height = 16.0;
    let center_x = rect.center().x;
    let center_y = (rect.bottom() - label_height - 2.0).max(rect.top() + 8.0);
    let center = Pos2::new(center_x, center_y);

    let max_radius = (rect.width() / 2.0 - stroke_width).min(center_y - rect.top() - stroke_width);
    if max_radius <= 4.0 {
        return;
    }

    let outer_radius = max_radius;
    let thickness = (outer_radius * 0.28).clamp(6.0, 20.0);
    let inner_radius = (outer_radius - thickness).max(1.0);
    if inner_radius >= outer_radius {
        return;
    }

    let track_color = track_bg(ui);
    let border_color = chart_border(ui);
    let pi = std::f32::consts::PI;
    let start_angle = pi; // 9 o'clock (left)
    let total_sweep = pi; // 180 degrees clockwise to 3 o'clock (right)

    // 1. Semicircular track arc
    paint_annular_sector(
        ui,
        Sector {
            center,
            r_inner: inner_radius,
            r_outer: outer_radius,
            start_angle,
            sweep_angle: total_sweep,
        },
        SectorStyle {
            fill: track_color,
            border: border_color,
            stroke_width,
        },
    );

    // 2. Active fill arc
    let (pct_text, fraction) = if percent.is_nan() {
        ("—".to_string(), 0.0)
    } else {
        let clamped = percent.clamp(0.0, 100.0);
        (format!("{:.0}%", clamped), clamped / 100.0)
    };

    let active_sweep = total_sweep * fraction;
    if active_sweep > 0.005 {
        paint_annular_sector(
            ui,
            Sector {
                center,
                r_inner: inner_radius,
                r_outer: outer_radius,
                start_angle,
                sweep_angle: active_sweep,
            },
            SectorStyle {
                fill: stroke_color,
                border: border_color,
                stroke_width,
            },
        );
    }

    // 3. Percentage text inside arch
    let text_color = ui.visuals().text_color();
    let pct_size = (inner_radius * 0.44).clamp(10.0, 18.0);
    let pct_y = center_y - inner_radius * 0.35;
    ui.painter().text(
        Pos2::new(center_x, pct_y),
        egui::Align2::CENTER_CENTER,
        pct_text,
        FontId::proportional(pct_size),
        text_color,
    );

    // 4. Label below arch
    let label_size = (pct_size * 0.85).clamp(9.0, 14.0);
    let label_y = center_y + label_size * 0.7;
    ui.painter().text(
        Pos2::new(center_x, label_y),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(label_size),
        text_color,
    );
}

fn build_segment_path(rect: Rect, round_left: bool, round_right: bool, corner_radius: f32) -> Path {
    let cr = corner_radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0);
    let mut builder = Path::builder();

    let top_left_start = if round_left {
        lyon_tessellation::geom::point(rect.left() + cr, rect.top())
    } else {
        lyon_tessellation::geom::point(rect.left(), rect.top())
    };
    builder.begin(top_left_start);

    // Top edge to top right
    if round_right {
        builder.line_to(lyon_tessellation::geom::point(
            rect.right() - cr,
            rect.top(),
        ));
        builder.quadratic_bezier_to(
            lyon_tessellation::geom::point(rect.right(), rect.top()),
            lyon_tessellation::geom::point(rect.right(), rect.top() + cr),
        );
    } else {
        builder.line_to(lyon_tessellation::geom::point(rect.right(), rect.top()));
    }

    // Right edge to bottom right
    if round_right {
        builder.line_to(lyon_tessellation::geom::point(
            rect.right(),
            rect.bottom() - cr,
        ));
        builder.quadratic_bezier_to(
            lyon_tessellation::geom::point(rect.right(), rect.bottom()),
            lyon_tessellation::geom::point(rect.right() - cr, rect.bottom()),
        );
    } else {
        builder.line_to(lyon_tessellation::geom::point(rect.right(), rect.bottom()));
    }

    // Bottom edge to bottom left
    if round_left {
        builder.line_to(lyon_tessellation::geom::point(
            rect.left() + cr,
            rect.bottom(),
        ));
        builder.quadratic_bezier_to(
            lyon_tessellation::geom::point(rect.left(), rect.bottom()),
            lyon_tessellation::geom::point(rect.left(), rect.bottom() - cr),
        );
    } else {
        builder.line_to(lyon_tessellation::geom::point(rect.left(), rect.bottom()));
    }

    // Left edge to top left
    if round_left {
        builder.line_to(lyon_tessellation::geom::point(rect.left(), rect.top() + cr));
        builder.quadratic_bezier_to(
            lyon_tessellation::geom::point(rect.left(), rect.top()),
            top_left_start,
        );
    } else {
        builder.line_to(top_left_start);
    }

    builder.end(true);
    builder.build()
}

/// Renders a rounded segmented progress bar showing category breakdown with distinct warm flat palette colors
/// (coral, sunflower, mint, peach) and bold border (#2C3442).
pub fn cleanable_bar(
    ui: &mut egui::Ui,
    rect: Rect,
    categories: &[(CleanCategory, u64)],
    total_cleanable: u64,
) {
    if !rect.is_finite() || rect.width() <= 4.0 || rect.height() <= 4.0 {
        return;
    }

    let corner_radius = 6.0_f32.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let track_color = track_bg(ui);
    let border_color = chart_border(ui);
    let stroke_width = 2.0;

    // 1. Background track rounded rectangle
    let full_path = build_segment_path(rect, true, true, corner_radius);
    if let Some(mesh) = tessellate_fill(&full_path, track_color) {
        ui.painter().add(mesh);
    }

    // 2. Segments if total_cleanable > 0
    if total_cleanable > 0 && !categories.is_empty() {
        let total_f = total_cleanable as f64;
        let mut current_x = rect.left();

        let valid_segments: Vec<(CleanCategory, u64)> = categories
            .iter()
            .copied()
            .filter(|(_, bytes)| *bytes > 0)
            .collect();

        let num_valid = valid_segments.len();
        for (index, (category, bytes)) in valid_segments.into_iter().enumerate() {
            let fraction = (bytes as f64 / total_f) as f32;
            let mut seg_width = fraction * rect.width();
            let is_near_end = (current_x + seg_width) >= rect.right() - 2.0;
            if current_x + seg_width > rect.right() || (index == num_valid - 1 && is_near_end) {
                seg_width = (rect.right() - current_x).max(0.0);
            }
            if seg_width <= 0.1 {
                continue;
            }

            let seg_rect = Rect::from_min_size(
                Pos2::new(current_x, rect.top()),
                Vec2::new(seg_width, rect.height()),
            );

            let is_first = index == 0;
            let is_last = (current_x + seg_width) >= (rect.right() - 0.5);

            let seg_path = build_segment_path(seg_rect, is_first, is_last, corner_radius);
            let color = category_color(category);
            if let Some(mesh) = tessellate_fill(&seg_path, color) {
                ui.painter().add(mesh);
            }

            // Divider line between adjacent segments
            if !is_first && current_x > rect.left() && current_x < rect.right() {
                let div_line = [
                    Pos2::new(current_x, rect.top()),
                    Pos2::new(current_x, rect.bottom()),
                ];
                ui.painter()
                    .line_segment(div_line, Stroke::new(stroke_width, border_color));
            }

            current_x += seg_width;
            if current_x >= rect.right() {
                break;
            }
        }
    }

    // 3. Bold outer border on top of everything
    if let Some(mesh) = tessellate_stroke(&full_path, border_color, stroke_width) {
        ui.painter().add(mesh);
    }
}
