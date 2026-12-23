use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use kurbo::BezPath;

use crate::object::{Code, Color, Math, Shape, Text};

mod typst;

use typst::{Layout, compile_layout};

fn cache() -> &'static Mutex<HashMap<String, Layout>> {
    static CACHE: LazyLock<Mutex<HashMap<String, Layout>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    &CACHE
}

fn shape_from_source<T>(source: &str) -> Shape<T> {
    compile_shape(source, |layout| {
        Shape::from_text(layout.geometry.clone(), layout.glyphs.clone(), Color::WHITE)
    })
}

fn compile_shape<T>(source: &str, build: impl Fn(&Layout) -> Shape<T>) -> Shape<T> {
    if let Ok(guard) = cache().lock()
        && let Some(layout) = guard.get(source)
    {
        return build(layout);
    }
    let layout = match compile_layout(source) {
        Ok(layout) => layout,
        Err(_) => Layout {
            glyphs: Vec::new(),
            geometry: BezPath::new(),
        },
    };
    if let Ok(mut guard) = cache().lock() {
        guard.insert(source.to_owned(), layout.clone());
    }
    build(&layout)
}

fn typst_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Typesets plain text with Typst and converts its glyphs to paths.
pub fn text(content: &str) -> Shape<Text> {
    let source = format!(
        "#set page(width: auto, height: auto, margin: 0pt)\n#set text(fill: white, size: 48pt)\n#let body = {}\n#body\n",
        typst_string(content)
    );
    shape_from_source(&source)
}

/// Typesets a Typst math expression and converts its glyphs to paths.
pub fn math(content: &str) -> Shape<Math> {
    let source = format!(
        "#set page(width: auto, height: auto, margin: 0pt)\n#set text(fill: white, size: 48pt)\n$ {} $\n",
        content
    );
    shape_from_source(&source)
}

/// Typesets a syntax-highlighted code block in `language` with Typst.
pub fn code(source: &str, language: &str) -> Shape<Code> {
    let typst_source = format!(
        "#set page(width: auto, height: auto, margin: 0pt)\n#set text(fill: white, size: 32pt)\n#raw(block: true, lang: {}, {})\n",
        typst_string(language),
        typst_string(source)
    );
    shape_from_source(&typst_source)
}
