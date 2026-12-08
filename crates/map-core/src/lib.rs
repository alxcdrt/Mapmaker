//! Map contents, geometry and editing, independent of any user interface.
//!
//! Coordinates are map units with x to the right and y downwards.

pub mod document;
pub mod editor;
pub mod file;
pub mod geometry;
pub mod label;
pub mod view;

/// A position or direction in map units.
pub type Point = [f32; 2];
