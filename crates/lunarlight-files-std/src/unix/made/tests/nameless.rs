//! A file system that gives no name by a link or by a rename that replaces
//! nothing.

use rustix::fs::Mode;

use super::*;

fn none(_: &OwnedFd, _: &OsStr, _: &OwnedFd, _: &OsStr) -> rustix::io::Result<()> {
    Err(Errno::NOSYS)
}

#[test]
fn a_name_that_is_taken_first_and_refused_is_refused_as_any_other() {
    let (_dir, root, _elsewhere) = project("nameless");
    let create = |here: &OwnedFd, name: &OsStr, mode: Mode| {
        if name == "claim" {
            Err(Errno::NOTSUP)
        } else {
            (SYSTEM.create)(here, name, mode)
        }
    };
    let calls = Calls {
        place: &none,
        link: &none,
        create: &create,
        ..SYSTEM
    };
    let files = Directory::new(&root);
    let made = |kept| {
        let made = created_new(&files, &below("claim"), b"ours", kept, &|| (), &calls);
        made.unwrap_err().to_string()
    };
    // Only one that is named whole needs a file system that does it.
    let (any, whole) = (made(Kept::OWNER), made(Kept::OWNER.named_whole(true)));
    assert_ne!(any, whole);
}
