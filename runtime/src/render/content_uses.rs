use std::hash::Hash;

use graphics::{ImageId, TextLayoutId};
use rustc_hash::FxHashMap;
use view::RenderContent;

/// How many times the tree draws each text layout and image, so a released one is freed without a
/// look at every node.
#[derive(Debug, Default)]
pub(crate) struct ContentUses {
    texts: FxHashMap<TextLayoutId, u32>,
    images: FxHashMap<ImageId, u32>,
}

impl ContentUses {
    pub(crate) fn add(&mut self, content: &RenderContent) {
        match content {
            RenderContent::None => {}
            RenderContent::Text { layout, .. } => *self.texts.entry(*layout).or_default() += 1,
            RenderContent::Image(image) => *self.images.entry(*image).or_default() += 1,
            RenderContent::Canvas(list) => {
                for layout in list.text_layouts() {
                    *self.texts.entry(layout).or_default() += 1;
                }
                for image in list.images() {
                    *self.images.entry(image).or_default() += 1;
                }
            }
        }
    }

    pub(crate) fn remove(&mut self, content: &RenderContent) {
        match content {
            RenderContent::None => {}
            RenderContent::Text { layout, .. } => remove_one(&mut self.texts, *layout),
            RenderContent::Image(image) => remove_one(&mut self.images, *image),
            RenderContent::Canvas(list) => {
                for layout in list.text_layouts() {
                    remove_one(&mut self.texts, layout);
                }
                for image in list.images() {
                    remove_one(&mut self.images, image);
                }
            }
        }
    }

    pub(crate) fn draws_text(&self, id: TextLayoutId) -> bool {
        self.texts.contains_key(&id)
    }

    pub(crate) fn draws_image(&self, id: ImageId) -> bool {
        self.images.contains_key(&id)
    }
}

fn remove_one<Id: Eq + Hash>(uses: &mut FxHashMap<Id, u32>, id: Id) {
    if let Some(count) = uses.get_mut(&id) {
        *count -= 1;
        if *count == 0 {
            uses.remove(&id);
        }
    }
}
