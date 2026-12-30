#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

mod animatable;
mod animation;
mod curve;
mod policy;
mod spring;
mod timing;

pub use animatable::{
    Animatable, LEVEL_SETTLE_DISPLACEMENT, PIXEL_SETTLE_DISPLACEMENT, UNITLESS_SETTLE_DISPLACEMENT,
};
pub use animation::{Animation, Sample};
pub use curve::{Curve, Transaction};
pub use policy::MotionPolicy;
pub use spring::Spring;
pub use timing::{CubicBezier, TimingCurve};
