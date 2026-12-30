//! A virtual list whose rows take the height their content lays out to.

mod anchored_rows;
mod height_index;
mod kind;
mod row;

pub use kind::{VariableListKind, variable_list};
