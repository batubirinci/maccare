//! Minimal SVG to egui vector renderer.
//!
//! The icon set ships as SVG source (`assets/icons/svg`) and is parsed once into
//! stroke geometry expressed in viewBox units. Painting scales that geometry to
//! the requested rectangle, so icons stay crisp at any size or display density
//! and can be tinted per state without a single raster asset.
//!
//! Supported document shape: one root `svg` element with `viewBox` and
//! `stroke-width`, containing `path`, `circle`, `ellipse`, `rect` and `line`
//! children. Path data supports `M L H V C S Q T A Z` in absolute and relative
//! form, including implicit command repetition. Anything else (groups,
//! transforms, gradients, fills) is rejected so a bad asset fails loudly in the
//! test suite instead of rendering something wrong.

use eframe::egui::epaint::{CubicBezierShape, PathShape, QuadraticBezierShape};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};

/// Circle approximation constant: `4/3 * tan(pi/8)`.
const KAPPA: f32 = 0.552_284_8;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Segment {
    Line(Pos2),
    /// Control point and end point; the start is the current position.
    Quad([Pos2; 2]),
    /// First and second control point plus end point; the start is the current
    /// position.
    Cubic([Pos2; 3]),
}

impl Segment {
    #[cfg(test)]
    fn end(self) -> Pos2 {
        match self {
            Self::Line(point) => point,
            Self::Quad(points) => points[1],
            Self::Cubic(points) => points[2],
        }
    }

    /// Evaluate the segment at `t` in `0..=1` from its start point.
    #[cfg(test)]
    fn eval(self, current: Pos2, t: f32) -> Pos2 {
        let current = current.to_vec2();
        match self {
            Self::Line(to) => (current + (to.to_vec2() - current) * t).to_pos2(),
            Self::Quad([control, end]) => {
                let one = 1.0 - t;
                (current * (one * one)
                    + control.to_vec2() * (2.0 * one * t)
                    + end.to_vec2() * (t * t))
                    .to_pos2()
            }
            Self::Cubic([control1, control2, end]) => {
                let one = 1.0 - t;
                (current * (one * one * one)
                    + control1.to_vec2() * (3.0 * one * one * t)
                    + control2.to_vec2() * (3.0 * one * t * t)
                    + end.to_vec2() * (t * t * t))
                    .to_pos2()
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Subpath {
    start: Pos2,
    segments: Vec<Segment>,
    closed: bool,
}

/// One parsed SVG document: stroke subpaths in viewBox units.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorIcon {
    subpaths: Vec<Subpath>,
    view_box: f32,
    stroke_width: f32,
}

/// Reasons a source document cannot be turned into vector geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum VectorError {
    MissingRoot,
    UnsupportedElement(String),
    UnsupportedCommand(char),
    MalformedPath(String),
    MissingAttribute(&'static str),
}

impl std::fmt::Display for VectorError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingRoot => write!(formatter, "no <svg> root element"),
            Self::UnsupportedElement(name) => write!(formatter, "unsupported element <{name}>"),
            Self::UnsupportedCommand(command) => {
                write!(formatter, "unsupported path command '{command}'")
            }
            Self::MalformedPath(reason) => write!(formatter, "malformed path: {reason}"),
            Self::MissingAttribute(name) => write!(formatter, "missing attribute {name}"),
        }
    }
}

impl VectorIcon {
    /// Parse an SVG document into stroke geometry.
    pub fn parse(source: &str) -> Result<Self, VectorError> {
        let (root, body) = split_root(source)?;
        let root_attributes = attributes(&root);
        let view_box = match root_attributes.get("viewBox") {
            Some(value) => value
                .split_whitespace()
                .last()
                .and_then(|extent| extent.parse::<f32>().ok())
                .ok_or(VectorError::MissingAttribute("viewBox"))?,
            None => return Err(VectorError::MissingAttribute("viewBox")),
        };
        let stroke_width = root_attributes
            .get("stroke-width")
            .and_then(|value| value.parse::<f32>().ok())
            .ok_or(VectorError::MissingAttribute("stroke-width"))?;

        let mut subpaths = Vec::new();
        for (name, tag) in elements(body) {
            let tag_attributes = attributes(&tag);
            let mut element_subpaths = match name.as_str() {
                "path" => {
                    let data = tag_attributes
                        .get("d")
                        .ok_or(VectorError::MissingAttribute("d"))?
                        .to_owned();
                    parse_path_data(&data)?
                }
                "circle" => ellipse_outline(
                    Pos2::new(
                        number(&tag_attributes, "cx")?,
                        number(&tag_attributes, "cy")?,
                    ),
                    number(&tag_attributes, "r")?,
                    number(&tag_attributes, "r")?,
                ),
                "ellipse" => ellipse_outline(
                    Pos2::new(
                        number(&tag_attributes, "cx")?,
                        number(&tag_attributes, "cy")?,
                    ),
                    number(&tag_attributes, "rx")?,
                    number(&tag_attributes, "ry")?,
                ),
                "rect" => rect_outline(
                    Pos2::new(
                        attribute(&tag_attributes, "x").unwrap_or(0.0),
                        attribute(&tag_attributes, "y").unwrap_or(0.0),
                    ),
                    Vec2::new(
                        number(&tag_attributes, "width")?,
                        number(&tag_attributes, "height")?,
                    ),
                    attribute(&tag_attributes, "rx").unwrap_or(0.0),
                ),
                "line" => vec![Subpath {
                    start: Pos2::new(
                        number(&tag_attributes, "x1")?,
                        number(&tag_attributes, "y1")?,
                    ),
                    segments: vec![Segment::Line(Pos2::new(
                        number(&tag_attributes, "x2")?,
                        number(&tag_attributes, "y2")?,
                    ))],
                    closed: false,
                }],
                other => return Err(VectorError::UnsupportedElement(other.to_owned())),
            };
            subpaths.append(&mut element_subpaths);
        }
        if subpaths.is_empty() {
            return Err(VectorError::MalformedPath("no geometry".to_owned()));
        }
        Ok(Self {
            subpaths,
            view_box,
            stroke_width,
        })
    }
}

impl VectorIcon {
    /// Number of independent stroked subpaths (used by tests and diagnostics).
    #[cfg(test)]
    pub fn subpath_count(&self) -> usize {
        self.subpaths.len()
    }

    /// Bounding box of the geometry in viewBox units.
    #[cfg(test)]
    pub fn bounds(&self) -> Rect {
        let mut bounds = Rect::NOTHING;
        for subpath in &self.subpaths {
            bounds.extend_with(subpath.start);
            let mut current = subpath.start;
            for segment in &subpath.segments {
                for step in 0..=8 {
                    bounds.extend_with(segment.eval(current, step as f32 / 8.0));
                }
                current = segment.end();
            }
        }
        bounds
    }

    /// Build the egui shapes for this icon inside `rect`, tinted with `color`.
    pub fn shapes(&self, rect: Rect, color: Color32) -> Vec<Shape> {
        let scale = rect.width() / self.view_box;
        let stroke = Stroke::new((self.stroke_width * scale).max(0.5), color);
        let map = |point: Pos2| rect.min + Vec2::new(point.x, point.y) * scale;
        let mut shapes = Vec::new();
        for subpath in &self.subpaths {
            let mut current = subpath.start;
            let mut run = vec![map(current)];
            for segment in &subpath.segments {
                match *segment {
                    Segment::Line(to) => {
                        run.push(map(to));
                        current = to;
                    }
                    Segment::Quad([control, end]) => {
                        flush(&mut shapes, &mut run, stroke, false);
                        shapes.push(Shape::QuadraticBezier(
                            QuadraticBezierShape::from_points_stroke(
                                [map(current), map(control), map(end)],
                                false,
                                Color32::TRANSPARENT,
                                stroke,
                            ),
                        ));
                        run.push(map(end));
                        current = end;
                    }
                    Segment::Cubic([control1, control2, end]) => {
                        flush(&mut shapes, &mut run, stroke, false);
                        shapes.push(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
                            [map(current), map(control1), map(control2), map(end)],
                            false,
                            Color32::TRANSPARENT,
                            stroke,
                        )));
                        run.push(map(end));
                        current = end;
                    }
                }
            }
            if subpath.closed {
                flush(&mut shapes, &mut run, stroke, true);
            } else {
                flush(&mut shapes, &mut run, stroke, false);
            }
        }
        shapes
    }

    /// Paint this icon inside `rect`, tinted with `color`.
    pub fn paint(&self, painter: &egui::Painter, rect: Rect, color: Color32) {
        painter.extend(self.shapes(rect, color));
    }
}

fn flush(shapes: &mut Vec<Shape>, run: &mut Vec<Pos2>, stroke: Stroke, closed: bool) {
    let points = std::mem::take(run);
    if closed {
        shapes.push(Shape::Path(PathShape::closed_line(points, stroke)));
    } else if points.len() > 1 {
        shapes.push(Shape::Path(PathShape::line(points, stroke)));
    }
}

/// Split `source` into the root `svg` tag and everything up to its closing tag.
fn split_root(source: &str) -> Result<(String, &str), VectorError> {
    let start = source.find("<svg").ok_or(VectorError::MissingRoot)?;
    let open_end = source[start..]
        .find('>')
        .map(|offset| start + offset)
        .ok_or(VectorError::MissingRoot)?;
    let body_start = open_end + 1;
    let body_end = source
        .rfind("</svg>")
        .filter(|end| *end >= body_start)
        .unwrap_or(source.len());
    Ok((
        source[start + 1..open_end].to_owned(),
        &source[body_start..body_end],
    ))
}

/// Iterate over the child elements of an SVG body as `(name, tag)` pairs.
fn elements(body: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else { break };
        let tag = after[..end].to_owned();
        rest = &after[end + 1..];
        if tag.starts_with('/') || tag.starts_with('!') || tag.starts_with('?') {
            continue;
        }
        let name = tag
            .split(|character: char| character.is_whitespace() || character == '/')
            .next()
            .unwrap_or("")
            .to_owned();
        found.push((name, tag));
    }
    found
}

/// Parse the `name="value"` attributes of a single tag.
fn attributes(tag: &str) -> std::collections::HashMap<String, String> {
    let mut attributes = std::collections::HashMap::new();
    let mut characters = tag.chars().peekable();
    for character in characters.by_ref() {
        if character.is_whitespace() {
            break;
        }
    }
    while let Some(character) = characters.peek().copied() {
        if character.is_whitespace() || character == '/' {
            characters.next();
            continue;
        }
        let mut name = String::new();
        while let Some(character) = characters.peek().copied() {
            if character == '=' || character.is_whitespace() {
                break;
            }
            name.push(character);
            characters.next();
        }
        while characters.peek().is_some_and(|c| c.is_whitespace()) {
            characters.next();
        }
        if characters.next() != Some('=') {
            continue;
        }
        while characters.peek().is_some_and(|c| c.is_whitespace()) {
            characters.next();
        }
        let Some(quote @ ('"' | '\'')) = characters.next() else {
            continue;
        };
        let mut value = String::new();
        for character in characters.by_ref() {
            if character == quote {
                break;
            }
            value.push(character);
        }
        if !name.is_empty() {
            attributes.insert(name, value);
        }
    }
    attributes
}

fn number(
    attributes: &std::collections::HashMap<String, String>,
    name: &'static str,
) -> Result<f32, VectorError> {
    attributes
        .get(name)
        .and_then(|value| value.trim().parse::<f32>().ok())
        .ok_or(VectorError::MissingAttribute(name))
}

fn attribute(attributes: &std::collections::HashMap<String, String>, name: &str) -> Option<f32> {
    attributes
        .get(name)
        .and_then(|value| value.trim().parse::<f32>().ok())
}

/// A closed outline for a full ellipse, built from four cubic segments.
fn ellipse_outline(center: Pos2, rx: f32, ry: f32) -> Vec<Subpath> {
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let right = Pos2::new(center.x + rx, center.y);
    let bottom = Pos2::new(center.x, center.y + ry);
    let left = Pos2::new(center.x - rx, center.y);
    let top = Pos2::new(center.x, center.y - ry);
    vec![Subpath {
        start: right,
        segments: vec![
            Segment::Cubic([
                Pos2::new(center.x + rx, center.y + ky),
                Pos2::new(center.x + kx, center.y + ry),
                bottom,
            ]),
            Segment::Cubic([
                Pos2::new(center.x - kx, center.y + ry),
                Pos2::new(center.x - rx, center.y + ky),
                left,
            ]),
            Segment::Cubic([
                Pos2::new(center.x - rx, center.y - ky),
                Pos2::new(center.x - kx, center.y - ry),
                top,
            ]),
            Segment::Cubic([
                Pos2::new(center.x + kx, center.y - ry),
                Pos2::new(center.x + rx, center.y - ky),
                right,
            ]),
        ],
        closed: false,
    }]
}

/// A rectangle outline, with optional rounded corners.
fn rect_outline(origin: Pos2, size: Vec2, radius: f32) -> Vec<Subpath> {
    let radius = radius.min(size.x / 2.0).min(size.y / 2.0).max(0.0);
    let (x0, y0) = (origin.x, origin.y);
    let (x1, y1) = (origin.x + size.x, origin.y + size.y);
    if radius <= 0.0 {
        return vec![Subpath {
            start: Pos2::new(x0, y0),
            segments: vec![
                Segment::Line(Pos2::new(x1, y0)),
                Segment::Line(Pos2::new(x1, y1)),
                Segment::Line(Pos2::new(x0, y1)),
            ],
            closed: true,
        }];
    }
    let k = radius * KAPPA;
    vec![Subpath {
        start: Pos2::new(x0 + radius, y0),
        segments: vec![
            Segment::Line(Pos2::new(x1 - radius, y0)),
            Segment::Cubic([
                Pos2::new(x1 - radius + k, y0),
                Pos2::new(x1, y0 + radius - k),
                Pos2::new(x1, y0 + radius),
            ]),
            Segment::Line(Pos2::new(x1, y1 - radius)),
            Segment::Cubic([
                Pos2::new(x1, y1 - radius + k),
                Pos2::new(x1 - radius + k, y1),
                Pos2::new(x1 - radius, y1),
            ]),
            Segment::Line(Pos2::new(x0 + radius, y1)),
            Segment::Cubic([
                Pos2::new(x0 + radius - k, y1),
                Pos2::new(x0, y1 - radius + k),
                Pos2::new(x0, y1 - radius),
            ]),
            Segment::Line(Pos2::new(x0, y0 + radius)),
            Segment::Cubic([
                Pos2::new(x0, y0 + radius - k),
                Pos2::new(x0 + radius - k, y0),
                Pos2::new(x0 + radius, y0),
            ]),
        ],
        closed: false,
    }]
}

/// Cursor over SVG path data: reads commands, numbers and single-digit flags.
struct Cursor<'a> {
    rest: &'a str,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a str) -> Self {
        Self { rest: data }
    }

    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|character: char| character.is_whitespace() || character == ',');
    }

    fn peek_command(&mut self) -> Option<char> {
        self.skip_separators();
        self.rest.chars().next().filter(|c| c.is_ascii_alphabetic())
    }

    fn take_command(&mut self) -> Option<char> {
        let command = self.peek_command()?;
        self.rest = &self.rest[command.len_utf8()..];
        Some(command)
    }

    fn has_number(&mut self) -> bool {
        self.skip_separators();
        self.rest
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c == '-' || c == '+' || c == '.')
    }

    fn take_number(&mut self) -> Option<f32> {
        self.skip_separators();
        let end = number_end(self.rest)?;
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        number.parse::<f32>().ok()
    }

    fn take_flag(&mut self) -> Option<bool> {
        self.skip_separators();
        match self.rest.chars().next()? {
            '0' => {
                self.rest = &self.rest[1..];
                Some(false)
            }
            '1' => {
                self.rest = &self.rest[1..];
                Some(true)
            }
            _ => None,
        }
    }

    fn take_point(&mut self, relative: bool, current: Pos2) -> Option<Pos2> {
        let x = self.take_number()?;
        let y = self.take_number()?;
        Some(if relative {
            Pos2::new(current.x + x, current.y + y)
        } else {
            Pos2::new(x, y)
        })
    }
}

/// Length of the number at the start of `text`, if any.
fn number_end(text: &str) -> Option<usize> {
    let mut characters = text.char_indices().peekable();
    let mut end = 0;
    if matches!(characters.peek(), Some((_, '+' | '-'))) {
        characters.next();
    }
    let mut digits = 0;
    while let Some((index, character)) = characters.peek().copied() {
        if character.is_ascii_digit() {
            digits += 1;
            end = index + character.len_utf8();
            characters.next();
        } else {
            break;
        }
    }
    if matches!(characters.peek(), Some((_, '.'))) {
        characters.next();
        while let Some((index, character)) = characters.peek().copied() {
            if character.is_ascii_digit() {
                digits += 1;
                end = index + character.len_utf8();
                characters.next();
            } else {
                break;
            }
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(characters.peek(), Some((_, 'e' | 'E'))) {
        let mut lookahead = characters.clone();
        lookahead.next();
        if matches!(lookahead.peek(), Some((_, '+' | '-'))) {
            lookahead.next();
        }
        while let Some((index, character)) = lookahead.peek().copied() {
            if character.is_ascii_digit() {
                end = index + character.len_utf8();
                lookahead.next();
            } else {
                break;
            }
        }
    }
    Some(end)
}

/// Parse SVG path data into subpaths of line and Bezier segments.
fn parse_path_data(data: &str) -> Result<Vec<Subpath>, VectorError> {
    let mut cursor = Cursor::new(data);
    let mut subpaths = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    let mut current = Pos2::ZERO;
    let mut subpath_start = Pos2::ZERO;
    let mut last_cubic: Option<Pos2> = None;
    let mut last_quad: Option<Pos2> = None;

    while let Some(command) = cursor.take_command() {
        let upper = command.to_ascii_uppercase();
        let relative = command.is_ascii_lowercase();
        if !matches!(upper, 'C' | 'S') {
            last_cubic = None;
        }
        if !matches!(upper, 'Q' | 'T') {
            last_quad = None;
        }
        let mut first = true;
        loop {
            if upper == 'Z' {
                if !segments.is_empty() {
                    subpaths.push(Subpath {
                        start: subpath_start,
                        segments: std::mem::take(&mut segments),
                        closed: true,
                    });
                }
                current = subpath_start;
                break;
            }
            match upper {
                'M' => {
                    let point = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("moveto".to_owned()))?;
                    if first {
                        if !segments.is_empty() {
                            subpaths.push(Subpath {
                                start: subpath_start,
                                segments: std::mem::take(&mut segments),
                                closed: false,
                            });
                        }
                        subpath_start = point;
                    } else {
                        segments.push(Segment::Line(point));
                    }
                    current = point;
                }
                'L' => {
                    let point = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("lineto".to_owned()))?;
                    segments.push(Segment::Line(point));
                    current = point;
                }
                'H' => {
                    let x = cursor
                        .take_number()
                        .ok_or_else(|| VectorError::MalformedPath("horizontal".to_owned()))?;
                    let point = if relative {
                        Pos2::new(current.x + x, current.y)
                    } else {
                        Pos2::new(x, current.y)
                    };
                    segments.push(Segment::Line(point));
                    current = point;
                }
                'V' => {
                    let y = cursor
                        .take_number()
                        .ok_or_else(|| VectorError::MalformedPath("vertical".to_owned()))?;
                    let point = if relative {
                        Pos2::new(current.x, current.y + y)
                    } else {
                        Pos2::new(current.x, y)
                    };
                    segments.push(Segment::Line(point));
                    current = point;
                }
                'Q' => {
                    let control = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("control point".to_owned()))?;
                    let end = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("end point".to_owned()))?;
                    segments.push(Segment::Quad([control, end]));
                    last_quad = Some(control);
                    current = end;
                }
                'C' | 'S' => {
                    let control1 = if upper == 'S' {
                        current + (current - last_cubic.unwrap_or(current))
                    } else {
                        cursor
                            .take_point(relative, current)
                            .ok_or_else(|| VectorError::MalformedPath("control point".to_owned()))?
                    };
                    let control2 = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("control point".to_owned()))?;
                    let end = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("end point".to_owned()))?;
                    segments.push(Segment::Cubic([control1, control2, end]));
                    last_cubic = Some(control2);
                    current = end;
                }
                'T' => {
                    let control = current + (current - last_quad.unwrap_or(current));
                    let end = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("end point".to_owned()))?;
                    segments.push(Segment::Quad([control, end]));
                    last_quad = Some(control);
                    current = end;
                }
                'A' => {
                    let rx = cursor
                        .take_number()
                        .ok_or_else(|| VectorError::MalformedPath("arc radius".to_owned()))?;
                    let ry = cursor
                        .take_number()
                        .ok_or_else(|| VectorError::MalformedPath("arc radius".to_owned()))?;
                    let rotation = cursor
                        .take_number()
                        .ok_or_else(|| VectorError::MalformedPath("arc rotation".to_owned()))?;
                    let large_arc = cursor
                        .take_flag()
                        .ok_or_else(|| VectorError::MalformedPath("arc flag".to_owned()))?;
                    let sweep = cursor
                        .take_flag()
                        .ok_or_else(|| VectorError::MalformedPath("arc flag".to_owned()))?;
                    let end = cursor
                        .take_point(relative, current)
                        .ok_or_else(|| VectorError::MalformedPath("arc end".to_owned()))?;
                    for cubic in arc_to_cubics(current, end, rx, ry, rotation, large_arc, sweep) {
                        segments.push(Segment::Cubic(cubic));
                    }
                    current = end;
                }
                _ => return Err(VectorError::UnsupportedCommand(upper)),
            }
            first = false;
            if !cursor.has_number() {
                break;
            }
        }
    }
    if !segments.is_empty() {
        subpaths.push(Subpath {
            start: subpath_start,
            segments,
            closed: false,
        });
    }
    if subpaths.is_empty() {
        return Err(VectorError::MalformedPath("no segments".to_owned()));
    }
    Ok(subpaths)
}

/// Convert an SVG elliptical arc (endpoint notation) into cubic segments.
fn arc_to_cubics(
    start: Pos2,
    end: Pos2,
    rx: f32,
    ry: f32,
    rotation_degrees: f32,
    large_arc: bool,
    sweep: bool,
) -> Vec<[Pos2; 3]> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        return vec![[start.lerp(end, 1.0 / 3.0), start.lerp(end, 2.0 / 3.0), end]];
    }
    let phi = rotation_degrees.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let half = Vec2::new((start.x - end.x) / 2.0, (start.y - end.y) / 2.0);
    let x1 = cos_phi * half.x + sin_phi * half.y;
    let y1 = -sin_phi * half.x + cos_phi * half.y;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let numerator = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let factor = if denominator == 0.0 {
        0.0
    } else {
        (numerator / denominator).sqrt()
    };
    let sign = if large_arc != sweep { 1.0 } else { -1.0 };
    let cx1 = sign * factor * (rx * y1 / ry);
    let cy1 = sign * factor * (-ry * x1 / rx);
    let center = Pos2::new(
        cos_phi * cx1 - sin_phi * cy1 + (start.x + end.x) / 2.0,
        sin_phi * cx1 + cos_phi * cy1 + (start.y + end.y) / 2.0,
    );
    let start_angle = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx);
    let end_angle = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx);
    let mut sweep_angle = end_angle - start_angle;
    if sweep && sweep_angle < 0.0 {
        sweep_angle += std::f32::consts::TAU;
    }
    if !sweep && sweep_angle > 0.0 {
        sweep_angle -= std::f32::consts::TAU;
    }
    let count = (sweep_angle.abs() / std::f32::consts::FRAC_PI_2)
        .ceil()
        .max(1.0) as usize;
    let delta = sweep_angle / count as f32;
    let point_at = |angle: f32| {
        Pos2::new(
            center.x + cos_phi * rx * angle.cos() - sin_phi * ry * angle.sin(),
            center.y + sin_phi * rx * angle.cos() + cos_phi * ry * angle.sin(),
        )
    };
    let derivative_at = |angle: f32| {
        Vec2::new(
            cos_phi * -rx * angle.sin() - sin_phi * ry * angle.cos(),
            sin_phi * -rx * angle.sin() + cos_phi * ry * angle.cos(),
        )
    };
    let alpha = 4.0 / 3.0 * (delta / 4.0).tan();
    let mut cubics = Vec::with_capacity(count);
    for index in 0..count {
        let angle1 = start_angle + delta * index as f32;
        let angle2 = angle1 + delta;
        let from = point_at(angle1);
        let to = point_at(angle2);
        let control1 = from + derivative_at(angle1) * alpha;
        let control2 = to - derivative_at(angle2) * alpha;
        cubics.push([control1, control2, to]);
    }
    cubics
}

#[cfg(test)]
mod tests {
    use super::{VectorError, VectorIcon};
    use eframe::egui::{Color32, Rect, Shape, pos2, vec2};

    const ROOT_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2">"##;

    fn document(body: &str) -> String {
        format!("{ROOT_OPEN}{body}</svg>")
    }

    fn parse(body: &str) -> VectorIcon {
        VectorIcon::parse(&document(body)).expect("document parses")
    }

    #[test]
    fn lines_move_to_horizontal_and_vertical_commands_are_supported() {
        let icon = parse(r#"<path d="M 2 2 h 4 v 3 l -1 1 z" />"#);
        assert_eq!(icon.subpath_count(), 1);
        let bounds = icon.bounds();
        assert!((bounds.min.x - 2.0).abs() < 0.01, "{bounds:?}");
        assert!((bounds.min.y - 2.0).abs() < 0.01, "{bounds:?}");
        assert!((bounds.max.x - 6.0).abs() < 0.01, "{bounds:?}");
        assert!((bounds.max.y - 6.0).abs() < 0.01, "{bounds:?}");
    }

    #[test]
    fn arcs_stay_on_their_ellipse() {
        // Half circle of radius 9 around (12, 12), drawn from the top to the bottom.
        let icon = parse(r#"<path d="M 12 3 A 9 9 0 0 0 12 21" />"#);
        let bounds = icon.bounds();
        // The arc must span exactly one radius to one side of the centre.
        let left_extent = (12.0 - bounds.min.x).abs();
        let right_extent = (bounds.max.x - 12.0).abs();
        let extent = left_extent.max(right_extent);
        assert!((extent - 9.0).abs() < 0.1, "arc radius drifted: {bounds:?}");
        assert!(bounds.min.y >= 2.9 && bounds.max.y <= 21.1, "{bounds:?}");
    }

    #[test]
    fn cubic_quadratic_shorthand_and_repetition_are_supported() {
        // A half circle must reach exactly one radius away from its chord.
        let arc = parse(r#"<path d="M 4 14 a 8 8 0 1 1 16 0" />"#);
        let bounds = arc.bounds();
        let reach = (14.0 - bounds.min.y).abs().max((bounds.max.y - 14.0).abs());
        assert!((reach - 8.0).abs() < 0.2, "arc reach: {bounds:?}");

        // Quadratic shorthand: `t` mirrors the previous control point.
        let wave = parse(r#"<path d="M 12 14 q 2 -2 4 0 t 4 0" />"#);
        let bounds = wave.bounds();
        assert!((bounds.min.x - 12.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.max.x - 20.0).abs() < 0.1, "{bounds:?}");
        assert!(bounds.min.y < 14.0 && bounds.max.y > 14.0, "{bounds:?}");

        // Implicit repetition: a second coordinate pair repeats the command.
        let zigzag = parse(r#"<path d="m 2 2 4 4 4 -4" />"#);
        let bounds = zigzag.bounds();
        assert!((bounds.min.x - 2.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.max.x - 10.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.min.y - 2.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.max.y - 6.0).abs() < 0.1, "{bounds:?}");
    }

    #[test]
    fn circle_ellipse_rect_and_line_elements_become_geometry() {
        let icon = parse(
            r#"<circle cx="12" cy="12" r="3" /><ellipse cx="6" cy="6" rx="4" ry="2" /><rect x="10" y="10" width="8" height="6" rx="2" /><line x1="2" y1="20" x2="22" y2="20" />"#,
        );
        assert_eq!(icon.subpath_count(), 4);
        let bounds = icon.bounds();
        assert!((bounds.min.x - 2.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.max.x - 22.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.min.y - 4.0).abs() < 0.1, "{bounds:?}");
        assert!((bounds.max.y - 20.0).abs() < 0.1, "{bounds:?}");
        let shapes = icon.shapes(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(24.0, 24.0)),
            Color32::WHITE,
        );
        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, Shape::CubicBezier(_)))
        );
        assert!(shapes.iter().any(|shape| matches!(shape, Shape::Path(_))));
    }

    #[test]
    fn stroke_width_scales_with_the_target_rect() {
        let icon = parse(r#"<path d="M 2 12 h 20" />"#);
        let small = icon.shapes(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(24.0, 24.0)),
            Color32::WHITE,
        );
        let large = icon.shapes(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(72.0, 72.0)),
            Color32::WHITE,
        );
        let width = |shapes: &[Shape]| match shapes.first() {
            Some(Shape::Path(path)) => path.stroke.width,
            other => panic!("expected a path, got {other:?}"),
        };
        assert!((width(&small) - 2.0).abs() < 0.01);
        assert!((width(&large) - 6.0).abs() < 0.01);
    }

    #[test]
    fn unsupported_constructs_are_rejected() {
        assert!(matches!(
            VectorIcon::parse(&document(r#"<g><circle cx="12" cy="12" r="3" /></g>"#)),
            Err(VectorError::UnsupportedElement(name)) if name == "g"
        ));
        assert!(matches!(
            VectorIcon::parse(r#"<path d="M 2 2" />"#),
            Err(VectorError::MissingRoot)
        ));
        assert!(
            matches!(
                VectorIcon::parse(&document(r#"<path d="M 2 2 R 4 4" />"#)),
                Err(VectorError::UnsupportedCommand('R'))
            ),
            "unknown commands must be rejected"
        );
    }
}
