use std::sync::{LazyLock, Mutex};

use kurbo::BezPath;

use crate::object::{Code, Color, Math, Shape, Text};

mod typst;

use typst::{Layout, compile_layout};

const CACHE_CAPACITY: usize = 32;

struct CacheEntry {
    source: String,
    layout: Layout,
    used: u64,
}

struct LayoutCache {
    entries: Vec<CacheEntry>,
    tick: u64,
    capacity: usize,
}

impl LayoutCache {
    fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            tick: 0,
            capacity: capacity.max(1),
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }

    fn get(&mut self, source: &str) -> Option<Layout> {
        self.tick += 1;
        let tick = self.tick;
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.source == source)?;
        entry.used = tick;
        Some(entry.layout.clone())
    }

    fn insert(&mut self, source: String, layout: Layout) {
        self.tick += 1;
        let tick = self.tick;
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.source == source) {
            entry.layout = layout;
            entry.used = tick;
            return;
        }
        if self.entries.len() >= self.capacity
            && let Some((index, _)) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, entry)| entry.used)
        {
            self.entries.remove(index);
        }
        self.entries.push(CacheEntry {
            source,
            layout,
            used: tick,
        });
    }
}

fn cache() -> &'static Mutex<LayoutCache> {
    static CACHE: LazyLock<Mutex<LayoutCache>> =
        LazyLock::new(|| Mutex::new(LayoutCache::new(CACHE_CAPACITY)));
    &CACHE
}

fn shape_from_source<T>(source: &str) -> Shape<T> {
    compile_shape(source, |layout| {
        Shape::from_text(layout.geometry.clone(), layout.glyphs.clone(), Color::WHITE)
    })
}

fn compile_shape<T>(source: &str, build: impl Fn(&Layout) -> Shape<T>) -> Shape<T> {
    if let Ok(mut guard) = cache().lock()
        && let Some(layout) = guard.get(source)
    {
        return build(&layout);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_cache_stays_bounded_for_changing_readouts() {
        for value in 0..(CACHE_CAPACITY * 3) {
            let _ = text(&format!("value = {value}"));
        }
        let guard = cache().lock().expect("cache lock");
        assert_eq!(guard.len(), CACHE_CAPACITY);
        drop(guard);
        let mut cache = LayoutCache::new(2);
        cache.insert(
            "old".into(),
            Layout {
                glyphs: Vec::new(),
                geometry: BezPath::new(),
            },
        );
        cache.insert(
            "recent".into(),
            Layout {
                glyphs: Vec::new(),
                geometry: BezPath::new(),
            },
        );
        assert!(cache.get("old").is_some());
        cache.insert(
            "new".into(),
            Layout {
                glyphs: Vec::new(),
                geometry: BezPath::new(),
            },
        );
        assert!(cache.get("recent").is_none());
        assert!(cache.get("old").is_some());
    }
}
