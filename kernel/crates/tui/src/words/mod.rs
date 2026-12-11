//! The HUD's words, held in Rust. The kernel gives figures and code words; the sentences are written by the
//! surface, so the HUD's two forms hold the same ones: the TUI's are ported one for one from `hud/src` and named as there.
//! `format` is `hud/src/format.ts`. A part's or a page's own `…Words` functions go in a file here named after
//! the HUD file they come from, so that two pages which say the same thing say it from one place.

pub mod agent;
pub mod budget;
pub mod format;
pub mod frame;
pub mod mark;
pub mod sign;
pub mod work;
