use std::{collections::HashMap, sync::Arc};

use reactive::Runtime;

use crate::svg::{SvgPicture, picture};

const VIEW_BOX_SIZE: f32 = 24.0;

/// A Lucide icon: the shapes inside its SVG, and how thick their lines are in its view box.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Glyph {
    pub(crate) body: &'static str,
    pub(crate) stroke_width: f32,
}

/// The glyphs parsed so far, by body and stroke width. Apps repeat a few of the icons built into
/// the binary, so nothing is ever dropped.
#[derive(Default)]
struct ParsedGlyphs(HashMap<(&'static str, u32), Arc<SvgPicture>>);

impl Glyph {
    /// The glyph's parsed SVG, parsed once per window.
    pub(crate) fn picture(self, runtime: &mut Runtime) -> Option<Arc<SvgPicture>> {
        let parsed = runtime
            .environment::<ParsedGlyphs>()
            .unwrap_or_else(|| Self::share_parsed(runtime));
        let key = (self.body, self.stroke_width.to_bits());
        if let Some(known) = parsed.with_untracked(runtime, |parsed| parsed.0.get(&key).cloned()) {
            return Some(known);
        }
        let glyph = picture(&self.source())?;
        parsed.update(runtime, |parsed| {
            parsed.0.insert(key, Arc::clone(&glyph));
        });
        Some(glyph)
    }

    fn share_parsed(runtime: &mut Runtime) -> reactive::Signal<ParsedGlyphs> {
        let root = runtime.root_scope();
        runtime.with_scope(root, |runtime| runtime.provide(ParsedGlyphs::default()))
    }

    fn source(self) -> String {
        let Self { body, stroke_width } = self;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{VIEW_BOX_SIZE}" height="{VIEW_BOX_SIZE}" viewBox="0 0 {VIEW_BOX_SIZE} {VIEW_BOX_SIZE}" fill="none" stroke="#000000" stroke-width="{stroke_width}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = r#"<path d="M4 12h16"/>"#;

    fn drawn(runtime: &mut Runtime, stroke_width: f32) -> Arc<SvgPicture> {
        let glyph = Glyph {
            body: LINE,
            stroke_width,
        };
        glyph
            .picture(runtime)
            .unwrap_or_else(|| panic!("valid glyph"))
    }

    #[test]
    fn a_glyph_is_parsed_once_even_when_its_first_page_is_gone() {
        let mut runtime = Runtime::new();
        let page = runtime.create_scope();
        let first = runtime.with_scope(page, |runtime| drawn(runtime, 2.0));
        runtime.dispose_scope(page);
        assert!(Arc::ptr_eq(&first, &drawn(&mut runtime, 2.0)));
        assert!(!Arc::ptr_eq(&first, &drawn(&mut runtime, 1.5)));
    }
}
