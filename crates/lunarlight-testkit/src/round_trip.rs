//! A file format as the golden files and the mutator see it: a reader and a
//! writer of bytes.

use std::fmt;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::difference::first_difference;

/// A format whose writer gives back the bytes its reader was given.
///
/// [`Golden`](crate::golden::Golden) holds it to files kept for the purpose, and
/// [`Mutator`](crate::mutate::Mutator) to damaged copies of them. Both only read
/// and write, so the same implementation serves either.
///
/// A writer that edits the text it was read from, rather than writing the value
/// afresh, keeps that text in its [`Value`](RoundTrip::Value). A writer that is
/// asked to apply changes is held to its promise by handing it the changes that
/// change nothing, such as every entry put back as it was read.
pub trait RoundTrip {
    /// What the reader makes of the bytes.
    type Value;
    /// Why bytes were not read, or a value was not written.
    type Error: fmt::Display;

    /// Reads `bytes`.
    ///
    /// # Errors
    ///
    /// When they are not in the format. A reader that refuses is not at fault:
    /// a reader that panics, or that reads what its writer cannot give back, is.
    fn read(&self, bytes: &[u8]) -> Result<Self::Value, Self::Error>;

    /// Writes `value`, which the reader made.
    ///
    /// # Errors
    ///
    /// When it cannot be written. A value that was read and is not written back
    /// fails the round trip.
    fn write(&self, value: &Self::Value) -> Result<Vec<u8>, Self::Error>;
}

/// The format of a reader and a writer that are closures, for the format that is
/// a pair of functions and no type.
pub fn round_trip<V, E: fmt::Display>(
    read: impl Fn(&[u8]) -> Result<V, E>,
    write: impl Fn(&V) -> Result<Vec<u8>, E>,
) -> impl RoundTrip<Value = V, Error = E> {
    Closures {
        read,
        write,
        kinds: PhantomData,
    }
}

struct Closures<R, W, V, E> {
    read: R,
    write: W,
    kinds: PhantomData<fn() -> (V, E)>,
}

impl<R, W, V, E> RoundTrip for Closures<R, W, V, E>
where
    R: Fn(&[u8]) -> Result<V, E>,
    W: Fn(&V) -> Result<Vec<u8>, E>,
    E: fmt::Display,
{
    type Value = V;
    type Error = E;

    fn read(&self, bytes: &[u8]) -> Result<V, E> {
        (self.read)(bytes)
    }

    fn write(&self, value: &V) -> Result<Vec<u8>, E> {
        (self.write)(value)
    }
}

/// What came of reading bytes and writing back what was read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Trip {
    /// The reader refused them, and why.
    Refused(String),
    /// They were read, and the writer refused what was read.
    Unwritten(String),
    /// They were read and written as these bytes.
    Written(Vec<u8>),
    /// The reader or the writer panicked, and with what.
    Panicked(String),
}

/// Reads `bytes` with `format`, and writes back what was read.
pub(crate) fn trip<F: RoundTrip>(format: &F, bytes: &[u8]) -> Trip {
    let value = match guarded(|| format.read(bytes)) {
        Err(panic) => return Trip::Panicked(format!("the reader panicked: {panic}")),
        Ok(Err(refused)) => return Trip::Refused(refused.to_string()),
        Ok(Ok(value)) => value,
    };
    match guarded(|| format.write(&value)) {
        Err(panic) => Trip::Panicked(format!("the writer panicked: {panic}")),
        Ok(Err(refused)) => Trip::Unwritten(refused.to_string()),
        Ok(Ok(written)) => Trip::Written(written),
    }
}

/// Whether `format` refuses `bytes` or gives them back unchanged, and if it does
/// neither, why not: the property every damaged copy of a file is held to.
pub(crate) fn refused_or_returned<F: RoundTrip>(format: &F, bytes: &[u8]) -> Result<(), String> {
    match trip(format, bytes) {
        Trip::Refused(_) => Ok(()),
        Trip::Written(written) => first_difference(bytes, &written).map_or(Ok(()), |at| {
            Err(format!("it was read, and written otherwise, at {at}"))
        }),
        Trip::Unwritten(why) => Err(format!("it was read, and not written: {why}")),
        Trip::Panicked(why) => Err(why),
    }
}

/// What `work` gives, or the message it panicked with.
///
/// A harness that names the file or the seed that made a reader panic is worth
/// more than the panic alone, which names neither. The panic is still printed by
/// the process's hook as it happens.
pub(crate) fn guarded<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| {
        payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic without a message".to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of text, given back as they were. It refuses a NUL, panics on
    /// `boom` and cannot write `stuck`.
    fn lines() -> impl RoundTrip<Value = String, Error = String> {
        round_trip(
            |bytes: &[u8]| {
                let text = String::from_utf8(bytes.to_vec()).map_err(|error| error.to_string())?;
                assert!(!text.contains("boom"), "it went boom");
                if text.contains('\0') {
                    return Err("a NUL".to_owned());
                }
                Ok(text)
            },
            |text: &String| {
                if text.contains("stuck") {
                    return Err("it is stuck".to_owned());
                }
                if text.contains("bang") {
                    std::panic::panic_any(String::from("it went bang"));
                }
                if text.contains("thud") {
                    std::panic::panic_any(3_u8);
                }
                Ok(text.replace("lossy", "lost").into_bytes())
            },
        )
    }

    #[test]
    fn a_trip_says_what_came_of_it() {
        let lines = lines();
        assert_eq!(trip(&lines, b"one\n"), Trip::Written(b"one\n".to_vec()));
        assert_eq!(trip(&lines, b"a\0"), Trip::Refused("a NUL".to_owned()));
        assert_eq!(
            trip(&lines, b"stuck"),
            Trip::Unwritten("it is stuck".to_owned())
        );
        assert_eq!(
            trip(&lines, b"boom"),
            Trip::Panicked("the reader panicked: it went boom".to_owned())
        );
        assert_eq!(
            trip(&lines, b"bang"),
            Trip::Panicked("the writer panicked: it went bang".to_owned())
        );
        assert_eq!(
            trip(&lines, b"thud"),
            Trip::Panicked("the writer panicked: a panic without a message".to_owned())
        );
    }

    #[test]
    fn refused_or_given_back_is_the_property() {
        let lines = lines();
        assert_eq!(refused_or_returned(&lines, b"one\ntwo\n"), Ok(()));
        assert_eq!(refused_or_returned(&lines, b"\0"), Ok(()));
        assert_eq!(
            refused_or_returned(&lines, b"one\nlossy\n"),
            Err(
                "it was read, and written otherwise, at line 2, column 4:\n  \
                 expected \"lossy\\n\"\n  written  \"lost\\n\""
                    .to_owned()
            )
        );
        assert_eq!(
            refused_or_returned(&lines, b"stuck"),
            Err("it was read, and not written: it is stuck".to_owned())
        );
        assert_eq!(
            refused_or_returned(&lines, b"boom"),
            Err("the reader panicked: it went boom".to_owned())
        );
    }

    #[test]
    fn a_closure_pair_reads_and_writes() {
        let lines = lines();
        assert_eq!(lines.read(b"x"), Ok("x".to_owned()));
        assert_eq!(lines.write(&"lossy".to_owned()), Ok(b"lost".to_vec()));
    }
}
