//! What a tool writes, told to the job's log as it writes it.
//!
//! A report is written once the last tool has ended, so a job that is
//! killed before that leaves none, and a CI that kills a job for its
//! silence would kill every long tier. So each line a tool writes is told
//! as it ends, with every credential in it withheld and no command of a
//! CI's log in it, as a report shows it.
//!
//! A tool may write a line that never ends. The [`Stream`] that withholds the
//! credentials reads a line of 64 KiB whole at most: of a longer one it
//! answers a marker and forgets the rest, whatever is in it. So a line is
//! bounded there, and by nothing here.

use std::sync::mpsc::SyncSender;

use lunarlight_ci::inert;
use lunarlight_redact::Stream;

/// How many pieces of what tools wrote wait to be told before a tool waits
/// for the log: a log slower than a tool holds no more than these in
/// memory.
pub(crate) const MOST_WAITING: usize = 64;

/// One stream of a tool, told line by line.
pub(crate) struct Live {
    stream: Stream,
    /// The start of a line whose end is not written yet. The stream holds
    /// a line back until it ends, so this is the marker of one that is too
    /// long, or nothing, and is looked through for each piece at little cost.
    open: Vec<u8>,
    to: SyncSender<String>,
}

impl Live {
    pub(crate) const fn new(stream: Stream, to: SyncSender<String>) -> Self {
        Self {
            stream,
            open: Vec::new(),
            to,
        }
    }

    /// Takes the next `bytes` the tool wrote, and tells each line they end.
    pub(crate) fn wrote(&mut self, bytes: &[u8]) {
        let read = self.stream.push(bytes);
        self.open.extend(read);
        // A command of a CI's log may start anywhere in a line, so a line is
        // never told in parts.
        let end = self
            .open
            .iter()
            .rposition(|byte| matches!(byte, b'\n' | b'\r'));
        if let Some(end) = end {
            let rest = self.open.split_off(end.saturating_add(1));
            let lines = std::mem::replace(&mut self.open, rest);
            self.tell(&lines);
        }
    }

    /// Tells what is left, as a line of its own: the tool writes no more.
    pub(crate) fn ended(mut self) {
        let mut rest = std::mem::take(&mut self.open);
        rest.extend(self.stream.finish());
        if rest.is_empty() {
            return;
        }
        if !rest.ends_with(b"\n") {
            rest.push(b'\n');
        }
        self.tell(&rest);
    }

    fn tell(&self, lines: &[u8]) {
        // Where nobody reads the log any more, the report still shows the
        // end of what the tool wrote.
        let _ = self.to.send(inert(&String::from_utf8_lossy(lines)));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::sync_channel;

    use lunarlight_ci::Variables;
    use lunarlight_redact::Redactor;
    use lunarlight_secret::REDACTED;

    use super::*;
    use crate::output::Withholder;

    /// Each piece told of a stream that arrives in `pieces`.
    fn told(pieces: &[&str]) -> Vec<String> {
        let (to, from) = sync_channel(MOST_WAITING);
        let redactor = Redactor::builder().build().unwrap();
        let mut live = Live::new(redactor.stream(), to);
        for piece in pieces {
            live.wrote(piece.as_bytes());
        }
        live.ended();
        from.iter().collect()
    }

    #[test]
    fn a_line_is_told_once_it_ends_and_what_is_left_at_the_end() {
        assert_eq!(
            told(&["one\ntw", "o\n", "thr", "ee"]).concat(),
            "one\ntwo\nthree\n"
        );
        assert_eq!(told(&["one\n"]).concat(), "one\n");
        assert_eq!(told(&["10%\r", "20%\r\n"]).concat(), "10%\r20%\r\n");
        assert_eq!(told(&[]), [""; 0]);
        for piece in told(&["one\ntw", "o\nthree\nfo", "ur\n"]) {
            assert!(piece.ends_with('\n'), "{piece:?}");
        }
    }

    #[test]
    fn no_credential_is_told_and_no_command_wherever_the_text_is_cut() {
        let text = "postgres://app:hunter2@db/app\n::add-mask::forged\na ##vso[task.complete]\n";
        for at in 0..text.len() {
            let (one, other) = text.split_at(at);
            let all = told(&[one, other]).concat();
            assert!(!all.contains("hunter2"), "{at}: {all}");
            assert!(!all.contains("\n::add-mask"), "{at}: {all}");
            assert!(!all.contains("##vso["), "{at}: {all}");
            assert!(all.contains("forged"), "{at}: {all}");
        }
    }

    /// The stream each tool is told by, in a job whose own secret is
    /// `hunter2hunter2`.
    fn withheld() -> Stream {
        let job: Variables<'_> = [("API_TOKEN", "hunter2hunter2")].into_iter().collect();
        Withholder::new(&job).stream().unwrap()
    }

    #[test]
    fn of_a_line_that_never_ends_no_more_is_held_than_the_marker_it_is_told_as() {
        let (to, from) = sync_channel(MOST_WAITING);
        let mut live = Live::new(withheld(), to);
        let piece = "a word ".repeat(1024);
        for _ in 0..64 {
            live.wrote(piece.as_bytes());
            assert!(live.open.len() <= REDACTED.len(), "{}", live.open.len());
        }
        live.ended();
        let told: Vec<String> = from.iter().collect();
        assert_eq!(told, [format!("{REDACTED}\n")]);
    }

    #[test]
    fn a_secret_over_the_place_where_a_line_grows_too_long_is_not_told() {
        let secret = "hunter2hunter2";
        // It begins six bytes before the 64 KiB a line is read whole for.
        let before = "a ".repeat(32 * 1024 - 3);
        for at in 0..=secret.len() {
            let (one, other) = secret.split_at(at);
            let (to, from) = sync_channel(MOST_WAITING);
            let mut live = Live::new(withheld(), to);
            for piece in [before.as_str(), one, other, " b", "\nafter\n"] {
                live.wrote(piece.as_bytes());
            }
            live.ended();
            let told: String = from.iter().collect();
            assert_eq!(told, format!("{REDACTED}\nafter\n"), "{at}");
        }
    }

    #[test]
    fn a_log_nobody_reads_stops_no_tool() {
        let (to, from) = sync_channel(1);
        drop(from);
        let redactor = Redactor::builder().build().unwrap();
        let mut live = Live::new(redactor.stream(), to);
        live.wrote(b"one\ntwo\n");
        live.ended();
    }
}
