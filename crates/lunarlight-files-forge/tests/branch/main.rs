//! The suite of every files port over a branch, in a stand-in for the
//! three forges' APIs in this process, and what the handle does where a
//! forge refuses, answers late, or holds what the handle did not write.

#![cfg(test)]

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use lunarlight_files::Below;
use lunarlight_files_forge::BranchFiles;
use lunarlight_forge::Forge;

use self::stand::{BRANCH, Stand};

mod guard;
mod port;
mod remembered;
mod staged;
mod stand;
mod suite;
mod walked;

/// Each forge a branch's files are kept on.
const FORGES: [Forge; 3] = [Forge::GitHub, Forge::GitLab, Forge::Forgejo];

/// What `future` answers. Nothing here waits on anything but its own turn,
/// so it is polled again at once, and one that never answers fails the
/// test in place of hanging it.
fn driven<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    let mut turns = 0_u32;
    loop {
        if let Poll::Ready(answered) = future.as_mut().poll(&mut context) {
            return answered;
        }
        turns += 1;
        assert!(turns < 1_000_000, "the future never answered");
    }
}

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

/// The files at the root of the stand-in's branch.
fn files(stand: &Stand) -> BranchFiles<&Stand> {
    BranchFiles::new(stand.repository(), BRANCH, stand).unwrap()
}
