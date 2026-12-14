//! Read the local checkout for a line or for a Run working separately.

use crate::Front;
use provost_store::{run_copy, working_copy};
pub(crate) use provost_store::workspace::Workspace;

pub(crate) fn inspect(front: &Front, product: &str, line: u32, run: Option<&str>) -> Option<Workspace> {
    let work = front.home().work();
    let dir = match run {
        Some(id) => run_copy(&work, product, line, id),
        None => working_copy(&work, product, line),
    };
    Workspace::read(&dir, run)
}
