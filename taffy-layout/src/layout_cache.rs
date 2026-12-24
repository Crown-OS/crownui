use taffy::{AvailableSpace, LayoutInput, LayoutOutput, RequestedAxis, RunMode, Size, SizingMode};

/// Sizes that a node keeps for later passes, even when this pass did not ask for them.
const RETAINED_SIZES: usize = 16;

/// The answers a node gave to its parent.
///
/// A parent asks for the size of a child several times in one pass, and each new question goes
/// down the whole subtree. An answer that this pass used is thus never evicted: with a fixed
/// number of slots, nested containers that switch direction evict answers they need again, and
/// the cost of a pass is exponential in the depth. The number of different questions per node
/// does not depend on the depth, so the list stays short.
#[derive(Default)]
pub(crate) struct LayoutCache {
    placement: Option<Placement>,
    sizes: Vec<MeasuredSize>,
}

/// The answer to the last request to lay out the children of the node.
struct Placement {
    space: OfferedSpace,
    parent_height: Option<u32>,
    output: LayoutOutput,
}

struct MeasuredSize {
    space: OfferedSpace,
    axis: RequestedAxis,
    last_pass: u32,
    size: Size<f32>,
}

/// The inputs that decide the size of a node.
#[derive(Clone, Copy, PartialEq, Eq)]
struct OfferedSpace {
    width: Offer,
    height: Offer,
    parent_width: Option<u32>,
    /// Whether the parent asks for the size of the content, whatever size the style sets.
    sizing_mode: SizingMode,
}

/// One axis of an offer. Lengths are compared by their bits, so a NaN equals itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Offer {
    Known { length: u32, is_definite: bool },
    AtMost(u32),
    MinContent,
    MaxContent,
}

impl LayoutCache {
    pub(crate) fn is_empty(&self) -> bool {
        self.placement.is_none() && self.sizes.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.placement = None;
        self.sizes.clear();
    }

    pub(crate) fn get(&mut self, input: &LayoutInput, pass: u32) -> Option<LayoutOutput> {
        let space = OfferedSpace::new(input);
        match input.run_mode {
            RunMode::PerformLayout => self
                .placement
                .as_ref()
                .filter(|placement| {
                    placement.space == space && placement.parent_height == parent_height(input)
                })
                .map(|placement| placement.output),
            RunMode::ComputeSize => {
                let known = self
                    .sizes
                    .iter_mut()
                    .find(|known| known.space == space && known.answers(input.axis))?;
                known.last_pass = pass;
                Some(LayoutOutput::from_outer_size(known.size))
            }
            RunMode::PerformHiddenLayout => None,
        }
    }

    pub(crate) fn store(&mut self, input: &LayoutInput, output: LayoutOutput, pass: u32) {
        let space = OfferedSpace::new(input);
        match input.run_mode {
            RunMode::PerformLayout => {
                self.placement = Some(Placement {
                    space,
                    parent_height: parent_height(input),
                    output,
                });
            }
            RunMode::ComputeSize => self.store_size(MeasuredSize {
                space,
                axis: input.axis,
                last_pass: pass,
                size: output.size,
            }),
            RunMode::PerformHiddenLayout => {}
        }
    }

    fn store_size(&mut self, measured: MeasuredSize) {
        if self.sizes.len() >= RETAINED_SIZES
            && let Some(unused) = self
                .sizes
                .iter_mut()
                .find(|known| known.last_pass != measured.last_pass)
        {
            *unused = measured;
        } else {
            self.sizes.push(measured);
        }
    }
}

impl MeasuredSize {
    /// A size asked for one axis can hold an approximate value on the other one.
    fn answers(&self, axis: RequestedAxis) -> bool {
        self.axis == RequestedAxis::Both || self.axis == axis
    }
}

impl OfferedSpace {
    fn new(input: &LayoutInput) -> Self {
        let LayoutInput {
            known_dimensions: known,
            known_dimensions_are_definite: is_definite,
            available_space: available,
            ..
        } = input;
        Self {
            width: Offer::new(known.width, is_definite.width, available.width),
            height: Offer::new(known.height, is_definite.height, available.height),
            parent_width: input.parent_size.width.map(f32::to_bits),
            sizing_mode: input.sizing_mode,
        }
    }
}

impl Offer {
    fn new(known: Option<f32>, is_definite: bool, available: AvailableSpace) -> Self {
        match (known, available) {
            (Some(length), _) => Self::Known {
                length: length.to_bits(),
                is_definite,
            },
            (None, AvailableSpace::Definite(length)) => Self::AtMost(length.to_bits()),
            (None, AvailableSpace::MinContent) => Self::MinContent,
            (None, AvailableSpace::MaxContent) => Self::MaxContent,
        }
    }
}

fn parent_height(input: &LayoutInput) -> Option<u32> {
    input.parent_size.height.map(f32::to_bits)
}
