//! What a finished photo leaves behind so that its arrows, texts and numbers
//! can still be changed: its negative.
//!
//! The masks and the crop are not in it. They are in the pixels, see [`seal`]:
//! what they hide is not written anywhere, and nobody can lift them.

mod drawer;
mod form;
mod seal;

pub use drawer::{Drawer, Found, private_file};
pub use form::{FormError, from_bytes, to_bytes};
#[cfg(test)]
pub use seal::SHADES;
pub use seal::seal;

#[cfg(test)]
pub mod tests;
