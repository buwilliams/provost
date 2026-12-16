//! Provost's runner: the part of the kernel that starts, watches, wakes,
//! caps and ends runs. It is not a surface: it may run child processes, and
//! git in the working copies.
//!
//! A run is an agent tool started as a child process by its command line,
//! behind an adaptor that is one row of a table (`adaptor`), with the
//! reading of that tool's stream beside it (`stream`, and `codex` with
//! its `rates`). Autonomous runs use a Product working copy. The Provost Agent
//! works in the Provost workspace. `local`
//! is the loop on the kernel's own machine; `wake` says when a line's
//! coordinating turn is woken; `restart` puts right what a stop left;
//! `talk` is Provost's turns on words of his; `lines` clears the working
//! copy of a line that is set aside or deleted; `bring` starts the study
//! and the formalizing run of a Product started from a spec or brought in.
//! `remote` is `provost runner`, the same work on another machine, which
//! holds no record and dials out with the two calls of `wire`; `far` is the
//! kernel's side of those calls, and what it does when a machine is not heard.
//!
//! The front door declares the port (`RunnerPort`). The program makes a
//! `Runner`, sets it on the front door, and runs its loop on a thread of
//! its own until it stops the kernel (`provost/src/serve.rs`).

pub mod adaptor;
pub mod antigravity;
mod bring;
pub mod codex;
pub mod copies;
mod far;
mod host;
mod lines;
mod local;
mod profile;
pub mod machine;
pub mod rates;
pub mod remote;
mod restart;
mod source_media;
pub mod stream;
pub mod talk;
mod wake;
pub mod wire;

pub use local::{Runner, Tuning};

/// One cleanup request must fit alongside shutdown of the Runs and the final push.
pub const CLEANUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
