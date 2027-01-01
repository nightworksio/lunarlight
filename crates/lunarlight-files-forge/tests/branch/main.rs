//! The suite of every files port over a branch, in a stand-in for the
//! three forges' APIs in this process, and what the handle does where a
//! forge refuses, answers late, or holds what the handle did not write.

#![cfg(test)]

use std::future::Future;

use lunarlight_files::Below;
use lunarlight_files_forge::BranchFiles;
use lunarlight_forge::Forge;
use lunarlight_testkit::StoppedTimer;

use self::stand::{BRANCH, Stand};

mod commit;
mod guard;
mod many;
mod port;
mod remembered;
mod staged;
mod stand;
mod suite;
mod walked;

/// Each forge a branch's files are kept on.
const FORGES: [Forge; 3] = [Forge::GitHub, Forge::GitLab, Forge::Forgejo];

/// What `future` answers. Nothing here waits on anything but its own turn,
/// so it is polled again at once, and one that waits for anything else
/// fails the test in place of hanging it.
fn driven<F: Future>(future: F) -> F::Output {
    StoppedTimer::default().ran(future).unwrap()
}

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

/// The files at the root of the stand-in's branch.
fn files(stand: &Stand) -> BranchFiles<&Stand> {
    BranchFiles::new(stand.repository(), BRANCH, stand).unwrap()
}
