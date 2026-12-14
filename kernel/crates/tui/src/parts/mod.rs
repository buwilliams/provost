//! The parts the pages share, named as the HUD names them (`hud/src/parts/<Name>.tsx` is `parts/<name>.rs`).
//! A part gives the page items and screens ([`crate::pages::Item`], [`crate::pages::Screen`]) made from what
//! the kernel gave; where it has presses of its own it gives them an act name the page passes back to it.
//!
//! Two of the HUD's parts have no file of their own here, because each is used in one place. The plain boxes of
//! `boxes.tsx` (the figure that stands, shown in the box until he types) are in `pages/limits.rs`, which
//! Leaving uses too. The words of `changes.tsx` are in `pages/changed.rs` (a change's two sides, git's
//! difference), `words/frame.rs` (whether a line's DEV can be looked at) and `dev.rs` ("See it on DEV").

pub mod bring;
pub mod delete;
pub mod delivery;
pub mod detail;
pub mod doc;
pub mod docs;
pub mod head;
pub mod lines;
pub mod markdown;
pub mod newthing;
pub mod openclaude;
pub mod rows;
pub mod runs;
pub mod says;
pub mod work;
