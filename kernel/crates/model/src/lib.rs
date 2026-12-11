//! Provost's model: the contract as types, the entry of the flat files, and
//! the two measures as plain functions.
//!
//! It depends on serde alone. It reads no clock and does no I/O: every
//! function is given the moment it works at, and the rows it works from.

pub mod days;
pub mod entry;
pub mod load;
pub mod measures;
pub mod raw;
pub mod rows;
pub mod things;

pub use days::{Days, UtcDays, DAY_MS};
pub use entry::{Entry, EntryChange, EntryThing, Who, WhoKind};
pub use load::*;
pub use raw::{Extra, Raw};
pub use rows::Rows;
pub use things::*;
