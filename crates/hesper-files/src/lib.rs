//! One folder on this PC that chosen devices can send files to and take files
//! from. They can't see anything outside it, and can't change or delete what
//! is in it.

mod access;
mod name;
mod shelf;

pub use access::{Access, Device, Joined, Known};
pub use name::clean;
pub use shelf::{Begun, Entry, Progress, Shelf, Trouble};
