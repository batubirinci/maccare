use eframe::egui::{
    Color32, Mesh, Pos2, Rect,
    epaint::{Vertex, WHITE_UV},
};
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers, path::Path,
};
use usvg::{Node, Tree};

#[derive(Clone, Debug)]
pub struct CompiledLayer {
    pub id: String,
    pub mesh: Mesh,
    pub bounds: Rect,
}

pub fn compile_svg(svg_str: &str) -> Result<Vec<CompiledLayer>, String> {
    let opt = usvg::Options::default();
    let tree = Tree::from_str(svg_str, &opt).map_err(|e| format!("usvg parse error: {e}"))?;

    let mut layers = Vec::new();
    let root = tree.root();

    for node in root.children() {
        let id_str = match node {
            Node::Group(group) => group.id(),
            Node::Path(path) => path.id(),
            _ => continue,
        };

        let id = if id_str.is_empty() {
            "default".to_string()
        } else {
            id_str.to_string()
        };

        let mut mesh = Mesh::default();
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        tessellate_node(
            node, 1.0, &mut mesh, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
        );

        if !mesh.is_empty() {
            let bounds = if min_x <= max_x && min_y <= max_y {
                Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y))
            } else {
                Rect::ZERO
            };

            layers.push(CompiledLayer { id, mesh, bounds });
        }
    }

    if layers.is_empty() && root.has_children() {
        let mut mesh = Mesh::default();
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for child in root.children() {
            tessellate_node(
                child, 1.0, &mut mesh, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
            );
        }

        if !mesh.is_empty() {
            let bounds = if min_x <= max_x && min_y <= max_y {
                Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y))
            } else {
                Rect::ZERO
            };
            layers.push(CompiledLayer {
                id: "default".to_string(),
                mesh,
                bounds,
            });
        }
    }

    Ok(layers)
}

fn usvg_color_to_color32(c: usvg::Color, opacity: f32) -> Color32 {
    let a = (opacity * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(c.red, c.green, c.blue, a)
}

fn resolve_color(
    paint: &usvg::Paint,
    elem_opacity: usvg::Opacity,
    inherited_opacity: f32,
    default_color: Color32,
) -> Color32 {
    let combined_opacity = (elem_opacity.get() * inherited_opacity).clamp(0.0, 1.0);
    match paint {
        usvg::Paint::Color(c) => usvg_color_to_color32(*c, combined_opacity),
        usvg::Paint::LinearGradient(lg) => {
            if let Some(stop) = lg.stops().first() {
                let a = (stop.opacity().get() * combined_opacity * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                Color32::from_rgba_unmultiplied(
                    stop.color().red,
                    stop.color().green,
                    stop.color().blue,
                    a,
                )
            } else {
                default_color
            }
        }
        usvg::Paint::RadialGradient(rg) => {
            if let Some(stop) = rg.stops().first() {
                let a = (stop.opacity().get() * combined_opacity * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                Color32::from_rgba_unmultiplied(
                    stop.color().red,
                    stop.color().green,
                    stop.color().blue,
                    a,
                )
            } else {
                default_color
            }
        }
        _ => default_color,
    }
}

fn tessellate_node(
    node: &Node,
    inherited_opacity: f32,
    mesh: &mut Mesh,
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
) {
    match node {
        Node::Path(path) => {
            if !path.is_visible() {
                return;
            }

            let mut builder = Path::builder();
            let transform = path.abs_transform();
            let mut in_subpath = false;
            for seg in path.data().segments() {
                match seg {
                    usvg::tiny_skia_path::PathSegment::MoveTo(p) => {
                        if in_subpath {
                            builder.end(false);
                        }
                        let mut pt = p;
                        transform.map_point(&mut pt);
                        builder.begin(lyon_tessellation::geom::point(pt.x, pt.y));
                        in_subpath = true;
                    }
                    usvg::tiny_skia_path::PathSegment::LineTo(p) => {
                        if !in_subpath {
                            builder.begin(lyon_tessellation::geom::point(0.0, 0.0));
                            in_subpath = true;
                        }
                        let mut pt = p;
                        transform.map_point(&mut pt);
                        builder.line_to(lyon_tessellation::geom::point(pt.x, pt.y));
                    }
                    usvg::tiny_skia_path::PathSegment::QuadTo(p1, p2) => {
                        if !in_subpath {
                            builder.begin(lyon_tessellation::geom::point(0.0, 0.0));
                            in_subpath = true;
                        }
                        let mut pt1 = p1;
                        let mut pt2 = p2;
                        transform.map_point(&mut pt1);
                        transform.map_point(&mut pt2);
                        builder.quadratic_bezier_to(
                            lyon_tessellation::geom::point(pt1.x, pt1.y),
                            lyon_tessellation::geom::point(pt2.x, pt2.y),
                        );
                    }
                    usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => {
                        if !in_subpath {
                            builder.begin(lyon_tessellation::geom::point(0.0, 0.0));
                            in_subpath = true;
                        }
                        let mut pt1 = p1;
                        let mut pt2 = p2;
                        let mut pt3 = p3;
                        transform.map_point(&mut pt1);
                        transform.map_point(&mut pt2);
                        transform.map_point(&mut pt3);
                        builder.cubic_bezier_to(
                            lyon_tessellation::geom::point(pt1.x, pt1.y),
                            lyon_tessellation::geom::point(pt2.x, pt2.y),
                            lyon_tessellation::geom::point(pt3.x, pt3.y),
                        );
                    }
                    usvg::tiny_skia_path::PathSegment::Close => {
                        if in_subpath {
                            builder.end(true);
                            in_subpath = false;
                        }
                    }
                }
            }
            if in_subpath {
                builder.end(false);
            }
            let lyon_path = builder.build();

            // Fill
            if let Some(fill) = path.fill() {
                let color = resolve_color(
                    fill.paint(),
                    fill.opacity(),
                    inherited_opacity,
                    Color32::WHITE,
                );
                let fill_rule = match fill.rule() {
                    usvg::FillRule::NonZero => lyon_tessellation::FillRule::NonZero,
                    usvg::FillRule::EvenOdd => lyon_tessellation::FillRule::EvenOdd,
                };
                let fill_opts = FillOptions::default().with_fill_rule(fill_rule);

                let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
                let mut tessellator = FillTessellator::new();
                let _ = tessellator.tessellate_path(
                    &lyon_path,
                    &fill_opts,
                    &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| {
                        let pos = Pos2::new(v.position().x, v.position().y);
                        Vertex {
                            pos,
                            uv: WHITE_UV,
                            color,
                        }
                    }),
                );
                append_buffers(buffers, mesh, min_x, min_y, max_x, max_y);
            }

            // Stroke
            if let Some(stroke) = path.stroke() {
                let color = resolve_color(
                    stroke.paint(),
                    stroke.opacity(),
                    inherited_opacity,
                    Color32::BLACK,
                );
                let width = stroke.width().get();
                let mut stroke_opts = StrokeOptions::default()
                    .with_line_width(width)
                    .with_miter_limit(stroke.miterlimit().get());

                stroke_opts.start_cap = match stroke.linecap() {
                    usvg::LineCap::Butt => lyon_tessellation::LineCap::Butt,
                    usvg::LineCap::Round => lyon_tessellation::LineCap::Round,
                    usvg::LineCap::Square => lyon_tessellation::LineCap::Square,
                };
                stroke_opts.end_cap = stroke_opts.start_cap;

                stroke_opts.line_join = match stroke.linejoin() {
                    usvg::LineJoin::Miter => lyon_tessellation::LineJoin::Miter,
                    usvg::LineJoin::MiterClip => lyon_tessellation::LineJoin::MiterClip,
                    usvg::LineJoin::Round => lyon_tessellation::LineJoin::Round,
                    usvg::LineJoin::Bevel => lyon_tessellation::LineJoin::Bevel,
                };

                let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
                let mut tessellator = StrokeTessellator::new();
                let _ = tessellator.tessellate_path(
                    &lyon_path,
                    &stroke_opts,
                    &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| {
                        let pos = Pos2::new(v.position().x, v.position().y);
                        Vertex {
                            pos,
                            uv: WHITE_UV,
                            color,
                        }
                    }),
                );
                append_buffers(buffers, mesh, min_x, min_y, max_x, max_y);
            }
        }
        Node::Group(g) => {
            let next_opacity = inherited_opacity * g.opacity().get();
            for child in g.children() {
                tessellate_node(child, next_opacity, mesh, min_x, min_y, max_x, max_y);
            }
        }
        _ => {}
    }
}

fn append_buffers(
    buffers: VertexBuffers<Vertex, u32>,
    mesh: &mut Mesh,
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
) {
    let index_offset = mesh.vertices.len() as u32;
    mesh.vertices.reserve(buffers.vertices.len());
    mesh.indices.reserve(buffers.indices.len());
    for v in buffers.vertices {
        *min_x = min_x.min(v.pos.x);
        *min_y = min_y.min(v.pos.y);
        *max_x = max_x.max(v.pos.x);
        *max_y = max_y.max(v.pos.y);
        mesh.vertices.push(v);
    }
    for idx in buffers.indices {
        mesh.indices.push(index_offset + idx);
    }
}
