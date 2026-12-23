use std::sync::LazyLock;

use glam::{Affine2, Vec2};
use kurbo::{BezPath, PathEl, Shape as _};
use lyon::path::Path as LyonPath;
use lyon::tessellation::{
    BuffersBuilder, StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers,
};
use ttf_parser::{Face, GlyphId, OutlineBuilder};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::layout::{Frame, FrameItem, Transform};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook, TextItem};
use typst::utils::LazyHash;
use typst::visualize::{Color as TypstColor, CurveItem, Geometry, Paint};
use typst::{Library, LibraryExt as _, World};

use crate::Result;
use crate::geometry::{combine_paths, transformed_path};
use crate::object::{Color, GlyphPath};

const WORLD_PER_PT: f32 = 1.0 / 50.0;

struct Resources {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

fn resources() -> &'static Resources {
    static RESOURCES: LazyLock<Resources> = LazyLock::new(|| {
        let mut fonts = Vec::new();
        for data in typst_assets::fonts() {
            fonts.extend(Font::iter(Bytes::new(data)));
        }
        let book = FontBook::from_fonts(fonts.iter());
        Resources {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
        }
    });
    &RESOURCES
}

struct TypstWorld {
    resources: &'static Resources,
    source: Source,
    main: FileId,
}

impl TypstWorld {
    fn new(source: String) -> Self {
        let source = Source::detached(source);
        let main = source.id();
        Self {
            resources: resources(),
            source,
            main,
        }
    }
}

impl World for TypstWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.resources.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.resources.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound("main.typ".into()))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main {
            Ok(Bytes::from_string(self.source.text().to_owned()))
        } else {
            Err(FileError::NotFound("main.typ".into()))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.resources.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

struct OutlineBuilderImpl {
    path: BezPath,
    scale: f64,
}

impl OutlineBuilder for OutlineBuilderImpl {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path
            .move_to((f64::from(x) * self.scale, f64::from(y) * self.scale));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path
            .line_to((f64::from(x) * self.scale, f64::from(y) * self.scale));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(
            (f64::from(x1) * self.scale, f64::from(y1) * self.scale),
            (f64::from(x) * self.scale, f64::from(y) * self.scale),
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path.curve_to(
            (f64::from(x1) * self.scale, f64::from(y1) * self.scale),
            (f64::from(x2) * self.scale, f64::from(y2) * self.scale),
            (f64::from(x) * self.scale, f64::from(y) * self.scale),
        );
    }

    fn close(&mut self) {
        self.path.close_path();
    }
}

fn glyph_outline(face: &Face<'_>, id: u16, scale: f64) -> Option<BezPath> {
    let mut builder = OutlineBuilderImpl {
        path: BezPath::new(),
        scale,
    };
    face.outline_glyph(GlyphId(id), &mut builder)?;
    Some(builder.path)
}

fn typst_affine(transform: Transform) -> Affine2 {
    Affine2::from_cols_array(&[
        transform.sx.get() as f32,
        transform.ky.get() as f32,
        transform.kx.get() as f32,
        transform.sy.get() as f32,
        transform.tx.to_pt() as f32,
        transform.ty.to_pt() as f32,
    ])
}

fn typst_color(color: &TypstColor) -> Option<Color> {
    let rgb = color.to_rgb();
    Some(Color::rgba(rgb.red, rgb.green, rgb.blue, rgb.alpha))
}

fn paint_color(paint: &Paint) -> Option<Color> {
    match paint {
        Paint::Solid(color) => typst_color(color),
        Paint::Gradient(_) | Paint::Tiling(_) => None,
    }
}

struct Collected {
    path: BezPath,
    color: Option<Color>,
}

fn collect_text(text: &TextItem, base: Affine2, out: &mut Vec<Collected>) {
    let flip = Affine2::from_scale(Vec2::new(1.0, -1.0));
    let base = base * flip;
    let scale = text.size.to_pt() / text.font.units_per_em();
    let color = paint_color(&text.fill);
    let mut x = 0.0_f64;
    let mut y = 0.0_f64;
    for glyph in &text.glyphs {
        let x_offset = x + glyph.x_offset.at(text.size).to_pt();
        let y_offset = y + glyph.y_offset.at(text.size).to_pt();
        if let Some(path) = glyph_outline(text.font.ttf(), glyph.id, scale) {
            let affine =
                base * Affine2::from_translation(Vec2::new(x_offset as f32, y_offset as f32));
            out.push(Collected {
                path: transformed_path(&path, affine),
                color,
            });
        }
        x += glyph.x_advance.at(text.size).to_pt();
        y += glyph.y_advance.at(text.size).to_pt();
    }
}

fn geometry_path(geometry: &Geometry) -> Option<BezPath> {
    let mut path = BezPath::new();
    match geometry {
        Geometry::Line(end) => {
            path.move_to((0.0, 0.0));
            path.line_to((end.x.to_pt(), end.y.to_pt()));
        }
        Geometry::Rect(size) => {
            let w = size.x.to_pt();
            let h = size.y.to_pt();
            path.move_to((0.0, 0.0));
            path.line_to((w, 0.0));
            path.line_to((w, h));
            path.line_to((0.0, h));
            path.close_path();
        }
        Geometry::Curve(curve) => {
            for item in &curve.0 {
                match *item {
                    CurveItem::Move(p) => path.move_to((p.x.to_pt(), p.y.to_pt())),
                    CurveItem::Line(p) => path.line_to((p.x.to_pt(), p.y.to_pt())),
                    CurveItem::Cubic(a, b, c) => path.curve_to(
                        (a.x.to_pt(), a.y.to_pt()),
                        (b.x.to_pt(), b.y.to_pt()),
                        (c.x.to_pt(), c.y.to_pt()),
                    ),
                    CurveItem::Close => path.close_path(),
                }
            }
        }
    }
    if path.iter().next().is_some() {
        Some(path)
    } else {
        None
    }
}

fn stroke_path(path: &BezPath, width: f32) -> Option<BezPath> {
    if width <= 0.0 {
        return None;
    }
    let mut builder = LyonPath::builder();
    let mut open = false;
    for element in path.iter() {
        match element {
            PathEl::MoveTo(p) => {
                if open {
                    builder.end(false);
                }
                builder.begin(lyon::math::point(p.x as f32, p.y as f32));
                open = true;
            }
            PathEl::LineTo(p) => {
                builder.line_to(lyon::math::point(p.x as f32, p.y as f32));
            }
            PathEl::QuadTo(ctrl, p) => {
                builder.quadratic_bezier_to(
                    lyon::math::point(ctrl.x as f32, ctrl.y as f32),
                    lyon::math::point(p.x as f32, p.y as f32),
                );
            }
            PathEl::CurveTo(a, b, p) => {
                builder.cubic_bezier_to(
                    lyon::math::point(a.x as f32, a.y as f32),
                    lyon::math::point(b.x as f32, b.y as f32),
                    lyon::math::point(p.x as f32, p.y as f32),
                );
            }
            PathEl::ClosePath => {
                builder.close();
                open = false;
            }
        }
    }
    if open {
        builder.end(false);
    }
    let lyon_path = builder.build();
    let mut buffers: VertexBuffers<lyon::math::Point, u32> = VertexBuffers::new();
    let mut output = BuffersBuilder::new(&mut buffers, |vertex: StrokeVertex| vertex.position());
    let options = StrokeOptions::default()
        .with_line_width(width)
        .with_tolerance(0.02);
    StrokeTessellator::new()
        .tessellate_path(&lyon_path, &options, &mut output)
        .ok()?;
    let mut filled = BezPath::new();
    for triangle in buffers.indices.as_chunks::<3>().0 {
        let Some(&a) = buffers.vertices.get(triangle[0] as usize) else {
            continue;
        };
        let Some(&b) = buffers.vertices.get(triangle[1] as usize) else {
            continue;
        };
        let Some(&c) = buffers.vertices.get(triangle[2] as usize) else {
            continue;
        };
        filled.move_to((a.x as f64, a.y as f64));
        filled.line_to((b.x as f64, b.y as f64));
        filled.line_to((c.x as f64, c.y as f64));
        filled.close_path();
    }
    if filled.iter().next().is_some() {
        Some(filled)
    } else {
        None
    }
}

fn collect_frame(frame: &Frame, affine: Affine2, out: &mut Vec<Collected>) {
    for (pos, item) in frame.items() {
        let base = affine
            * Affine2::from_translation(Vec2::new(pos.x.to_pt() as f32, pos.y.to_pt() as f32));
        match item {
            FrameItem::Text(text) => collect_text(text, base, out),
            FrameItem::Shape(shape, _) => {
                let Some(path) = geometry_path(&shape.geometry) else {
                    continue;
                };
                let path = transformed_path(&path, base);
                if let Some(color) = shape.fill.as_ref().and_then(paint_color) {
                    out.push(Collected {
                        path: path.clone(),
                        color: Some(color),
                    });
                }
                if let Some(stroke) = &shape.stroke
                    && let Some(color) = paint_color(&stroke.paint)
                {
                    let scale = base.matrix2.determinant().abs().sqrt();
                    let width = stroke.thickness.to_pt() as f32 * scale;
                    if let Some(filled) = stroke_path(&path, width) {
                        out.push(Collected {
                            path: filled,
                            color: Some(color),
                        });
                    }
                }
            }
            FrameItem::Group(group) => {
                let group_base = base * typst_affine(group.transform);
                collect_frame(&group.frame, group_base, out);
            }
            FrameItem::Image(_, _, _) | FrameItem::Link(_, _) | FrameItem::Tag(_) => {}
        }
    }
}

#[derive(Clone)]
pub(super) struct Layout {
    pub(super) glyphs: Vec<GlyphPath>,
    pub(super) geometry: BezPath,
}

pub(super) fn compile_layout(source: &str) -> Result<Layout> {
    let world = TypstWorld::new(source.to_owned());
    let warned = typst::compile::<typst_layout::PagedDocument>(&world);
    let document = warned.output.map_err(|errors| {
        let message = errors
            .iter()
            .map(|error| error.message.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        crate::Error::Text(message)
    })?;
    let mut collected = Vec::new();
    if let Some(page) = document.pages().first() {
        collect_frame(&page.frame, Affine2::IDENTITY, &mut collected);
    }
    let mut bounds = kurbo::Rect::new(0.0, 0.0, 0.0, 0.0);
    let mut has_bounds = false;
    for item in &collected {
        if item.path.iter().next().is_none() {
            continue;
        }
        let rect = item.path.bounding_box();
        if rect.is_finite() {
            bounds = if has_bounds {
                bounds.union(rect)
            } else {
                has_bounds = true;
                rect
            };
        }
    }
    let cx = ((bounds.x0 + bounds.x1) * 0.5) as f32;
    let cy = ((bounds.y0 + bounds.y1) * 0.5) as f32;
    let normalize = Affine2::from_cols_array(&[
        WORLD_PER_PT,
        0.0,
        0.0,
        -WORLD_PER_PT,
        -cx * WORLD_PER_PT,
        cy * WORLD_PER_PT,
    ]);
    let mut glyphs = Vec::new();
    for item in collected {
        if item.path.iter().next().is_none() {
            continue;
        }
        let path = transformed_path(&item.path, normalize);
        glyphs.push(GlyphPath {
            geometry: path,
            color: item.color,
        });
    }
    let paths: Vec<BezPath> = glyphs.iter().map(|glyph| glyph.geometry.clone()).collect();
    let geometry = combine_paths(&paths);
    Ok(Layout { glyphs, geometry })
}
