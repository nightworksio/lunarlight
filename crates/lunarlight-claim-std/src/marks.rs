//! A holder's mark: a file it holds a lock on for as long as it lives.

use std::fmt;
use std::fs::{DirBuilder, File, TryLockError};
use std::future::{Future, ready};
use std::io;
use std::path::{Path, PathBuf};

use lunarlight_claim::{Life, Presence, PresenceError, Present};
use lunarlight_encoding::{decode_hex_lower, encode_hex};
use lunarlight_rand::Random;

/// How many bytes a mark is drawn from: enough that no two are ever alike.
const DRAWN: usize = 16;

/// The bit of a directory's mode that lets everybody write in it.
#[cfg(unix)]
const EVERYBODY_WRITES: u32 = 0o002;

/// What a mark's file ends in.
const ENDS: &str = "alive";

/// The [`Presence`] port over a directory of this machine: each holder a
/// file with a lock on it, as the crate says.
pub struct StdPresence<R> {
    directory: PathBuf,
    host: String,
    random: R,
}

/// The directory is not shown, which may name what the claims guard.
impl<R> fmt::Debug for StdPresence<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StdPresence")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

impl<R: Random> StdPresence<R> {
    /// The marks kept in `directory`, which is this machine's own and holds
    /// nothing else, each named by bytes `random` draws.
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>, random: R) -> Self {
        #[cfg(unix)]
        let host = rustix::system::uname()
            .nodename()
            .to_string_lossy()
            .into_owned();
        // Windows sets it for every process. A platform that does not has no
        // name to tell its holders by.
        #[cfg(not(unix))]
        let host = std::env::var("COMPUTERNAME").unwrap_or_default();
        Self::on(host, directory.into(), random)
    }

    /// The marks of a machine called `host`.
    fn on(host: String, directory: PathBuf, random: R) -> Self {
        Self {
            directory,
            host,
            random,
        }
    }

    /// A new holder's mark, locked as `locked` does and says it did.
    fn made(&self, locked: &dyn Fn(&File, &Path) -> bool) -> Result<Present, PresenceError> {
        if self.host.is_empty() {
            // Nothing would tell its holders from another machine's.
            return Ok(Present::unseen());
        }
        let drawn = self.random.bytes(DRAWN).map_err(PresenceError::new)?;
        let mark = encode_hex(&drawn);
        let path = self.file(&mark);
        let file = directory(&self.directory)
            .and_then(|()| File::create_new(&path))
            .map_err(PresenceError::new)?;
        if locked(&file, &path) {
            return Ok(Present::new(format!("{}/{mark}", self.host), file));
        }
        drop(file);
        std::fs::remove_file(&path).map_err(PresenceError::new)?;
        Ok(Present::unseen())
    }

    /// The file of `mark`.
    fn file(&self, mark: &str) -> PathBuf {
        self.directory.join(format!("{mark}.{ENDS}"))
    }

    /// The file of the holder `name`, where it is one this machine makes.
    /// The name was read from a claim and may be anything, a path that
    /// climbs out of the directory among it.
    fn known(&self, name: &str) -> Option<PathBuf> {
        let (host, mark) = name.rsplit_once('/')?;
        let drawn = decode_hex_lower(mark)?;
        (host == self.host && drawn.len() == DRAWN).then(|| self.file(mark))
    }
}

impl<R: Random> Presence for StdPresence<R> {
    fn enter(&self) -> impl Future<Output = Result<Present, PresenceError>> + Send {
        ready(self.made(&locked))
    }

    fn ask(&self, name: &str) -> impl Future<Output = Life> + Send {
        ready(self.known(name).map_or(Life::Unknown, |path| look(&path)))
    }

    fn forget(&self, name: &str) -> impl Future<Output = ()> + Send {
        if let Some(path) = self.known(name) {
            // One that cannot be taken away is left: it holds nothing.
            std::fs::remove_file(path).ok();
        }
        ready(())
    }
}

/// Locks `file`, which is at `path`, for as long as it is open, and answers
/// whether that is seen. It is looked at as another process would, so a file
/// system whose locks hold nobody off is found out as a claim is taken, and
/// not by losing one.
fn locked(file: &File, path: &Path) -> bool {
    file.try_lock().is_ok() && look(path) == Life::Lives
}

/// What the mark at `path` says of its holder.
fn look(path: &Path) -> Life {
    let Ok(file) = File::open(path) else {
        return Life::Unknown;
    };
    // The lock asked for is one that many may hold, so of two that ask at
    // once neither takes the other for the holder.
    match file.try_lock_shared() {
        Ok(()) => Life::Gone,
        Err(refused) => unlocked(&refused),
    }
}

/// What a mark whose lock was `refused` says of its holder: that it lives,
/// where it has the lock, and nothing where the system could not say.
const fn unlocked(refused: &TryLockError) -> Life {
    match refused {
        TryLockError::WouldBlock => Life::Lives,
        TryLockError::Error(_) => Life::Unknown,
    }
}

/// Makes `directory` where it is not there, for its owner alone. One that
/// is there and that everybody may write in is refused: whoever puts a file
/// of their own in a mark's place has a holder that lives taken for gone.
fn directory(directory: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;

        if directory.metadata()?.permissions().mode() & EVERYBODY_WRITES != 0 {
            return Err(io::Error::other(
                "everybody may write in the directory of the marks",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::{FakeRandom, Scratch, answered};

    use super::*;

    /// The marks of a machine called `host` below `made`.
    fn marks(made: &Scratch, host: &str) -> StdPresence<lunarlight_rand::SystemRandom> {
        let directory = made.path().join("run/marks");
        StdPresence::on(host.to_owned(), directory, lunarlight_rand::SystemRandom)
    }

    fn entered<R: Random>(marks: &StdPresence<R>) -> Present {
        answered(marks.enter()).unwrap().unwrap()
    }

    fn asked<R: Random>(marks: &StdPresence<R>, name: &str) -> Life {
        answered(marks.ask(name)).unwrap()
    }

    fn files(made: &Scratch) -> usize {
        std::fs::read_dir(made.path().join("run/marks"))
            .unwrap()
            .count()
    }

    #[test]
    fn a_mark_lives_until_it_is_let_go_of_and_is_forgotten() {
        let made = Scratch::new("lunarlight-claim-std-marks").unwrap();
        let marks = marks(&made, "web-1");
        let present = entered(&marks);
        let name = present.name().unwrap().to_owned();
        assert_eq!(name.len(), "web-1/".len() + 2 * DRAWN);
        assert!(name.starts_with("web-1/"), "{name}");
        // However often and by whomever it is asked.
        let other = StdPresence::on(
            "web-1".to_owned(),
            made.path().join("run/marks"),
            lunarlight_rand::SystemRandom,
        );
        for _ in 0..2 {
            assert_eq!(asked(&marks, &name), Life::Lives);
            assert_eq!(asked(&other, &name), Life::Lives);
        }
        drop(present);
        for _ in 0..2 {
            assert_eq!(asked(&other, &name), Life::Gone);
        }
        assert_eq!(files(&made), 1);
        answered(marks.forget(&name)).unwrap();
        assert_eq!(files(&made), 0);
        assert_eq!(asked(&marks, &name), Life::Unknown);
    }

    #[test]
    fn a_lock_the_system_says_nothing_of_leaves_its_holder_unknown() {
        assert_eq!(unlocked(&TryLockError::WouldBlock), Life::Lives);
        let failed = TryLockError::Error(io::ErrorKind::Unsupported.into());
        assert_eq!(unlocked(&failed), Life::Unknown);
    }

    #[test]
    fn a_name_it_did_not_make_is_unknown_and_nothing_is_touched() {
        let made = Scratch::new("lunarlight-claim-std-stranger").unwrap();
        let marks = marks(&made, "web-1");
        let present = entered(&marks);
        let name = present.name().unwrap().to_owned();
        let mark = name.strip_prefix("web-1/").unwrap();
        drop(present);
        made.write("run/outside.alive", "").unwrap();
        let strangers = [
            format!("web-2/{mark}"),
            mark.to_owned(),
            format!("web-1/{}", mark.to_uppercase()),
            format!("web-1/{mark}00"),
            "web-1/".to_owned(),
            "web-1/../outside".to_owned(),
            String::new(),
        ];
        // A mark of digits alone reads the same in capitals.
        for stranger in strangers.into_iter().filter(|stranger| *stranger != name) {
            assert_eq!(asked(&marks, &stranger), Life::Unknown, "{stranger}");
            answered(marks.forget(&stranger)).unwrap();
        }
        assert_eq!(asked(&marks, &name), Life::Gone);
        assert!(made.path().join("run/outside.alive").exists());
    }

    #[test]
    fn a_machine_with_no_name_marks_nobody() {
        let made = Scratch::new("lunarlight-claim-std-nameless").unwrap();
        let present = entered(&marks(&made, ""));
        assert_eq!(present.name(), None);
        assert!(!made.path().join("run").exists());
        // This one has a name, which its marks begin with.
        let own = StdPresence::new(made.path(), lunarlight_rand::SystemRandom);
        assert_ne!(own.host, "");
        let name = entered(&own).name().unwrap().to_owned();
        assert!(name.starts_with(&format!("{}/", own.host)), "{name}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_machine_is_called_what_its_kernel_calls_it() {
        let own = StdPresence::new("marks", lunarlight_rand::SystemRandom);
        let said = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap();
        assert_eq!(own.host, said.trim_end());
    }

    #[test]
    fn what_cannot_be_made_is_refused() {
        let made = Scratch::new("lunarlight-claim-std-refused").unwrap();
        made.write("run", "a file where the directory goes")
            .unwrap();
        let refused = answered(marks(&made, "web-1").enter()).unwrap();
        assert_eq!(refused.unwrap_err().kind(), "no_presence");

        // Without bytes to draw there is no name, and nothing is made.
        let undrawn = StdPresence::on(
            "web-1".to_owned(),
            made.path().join("other"),
            lunarlight_rand::Undrawn,
        );
        let refused = answered(undrawn.enter()).unwrap();
        assert_eq!(refused.unwrap_err().kind(), "no_presence");
        assert!(!made.path().join("other").exists());
    }

    #[test]
    fn a_mark_that_is_there_already_is_not_taken_for_its_own() {
        let made = Scratch::new("lunarlight-claim-std-twice").unwrap();
        let drawn = FakeRandom::of([7; 32]);
        let twice = StdPresence::on("web-1".to_owned(), made.path().to_owned(), drawn);
        let first = entered(&twice);
        assert_eq!(first.name(), Some("web-1/07070707070707070707070707070707"));
        assert!(answered(twice.enter()).unwrap().is_err());
    }

    #[test]
    fn a_disk_whose_locks_hold_nobody_off_marks_nobody() {
        let made = Scratch::new("lunarlight-claim-std-lockless").unwrap();
        let marks = marks(&made, "web-1");
        let present = marks.made(&|_, _| false).unwrap();
        assert_eq!(present.name(), None);
        assert_eq!(files(&made), 0);
        // One nobody holds a lock on is not taken for locked.
        made.write("run/marks/free", "").unwrap();
        let path = made.path().join("run/marks/free");
        assert_eq!(look(&path), Life::Gone);
        let (first, second) = (File::open(&path).unwrap(), File::open(&path).unwrap());
        first.try_lock().unwrap();
        assert!(!locked(&second, &path));
    }

    #[cfg(unix)]
    #[test]
    fn the_directory_is_its_owner_s_alone() {
        use std::os::unix::fs::PermissionsExt as _;

        let made = Scratch::new("lunarlight-claim-std-mode").unwrap();
        drop(entered(&marks(&made, "web-1")));
        for path in ["run", "run/marks"] {
            let held = made.path().join(path).metadata().unwrap().permissions();
            assert_eq!(held.mode() & 0o777, 0o700, "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_everybody_may_write_in_holds_no_mark() {
        use std::fs::{Permissions, set_permissions};
        use std::os::unix::fs::PermissionsExt as _;

        let made = Scratch::new("lunarlight-claim-std-everybody").unwrap();
        let marks = marks(&made, "web-1");
        drop(entered(&marks));
        let directory = made.path().join("run/marks");
        for bits in [0o777, 0o1777, 0o702] {
            set_permissions(&directory, Permissions::from_mode(bits)).unwrap();
            let refused = answered(marks.enter()).unwrap().unwrap_err();
            assert!(refused.to_string().contains("everybody"), "{refused}");
            assert_eq!(files(&made), 1, "{bits:o}");
        }
        // Those its owner lets in by a group are trusted with it.
        set_permissions(&directory, Permissions::from_mode(0o775)).unwrap();
        assert!(entered(&marks).name().is_some());
    }

    #[test]
    fn the_directory_is_not_shown() {
        let made = Scratch::new("lunarlight-claim-std-shown").unwrap();
        assert_eq!(
            format!("{:?}", marks(&made, "web-1")),
            r#"StdPresence { host: "web-1", .. }"#
        );
    }
}
