//! The map's lettering.

use std::borrow::Cow;
use std::path::Path;

/// The font at `path`, or else the bundled one.
pub fn load(path: Option<&Path>) -> std::io::Result<Cow<'static, [u8]>> {
    match path {
        Some(path) => std::fs::read(path).map(Cow::Owned),
        None => Ok(Cow::Borrowed(map_core::label::FONT)),
    }
}

pub fn face(data: &[u8]) -> Option<rustybuzz::Face<'_>> {
    rustybuzz::Face::from_slice(data, 0)
}
