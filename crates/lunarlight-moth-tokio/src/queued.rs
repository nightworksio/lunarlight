//! An application's lines written on a thread of their own, so that an
//! output that takes them slowly holds no request up.

use std::fmt;
use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use lunarlight_moth::{Level, Line, Log, LogForm, host_line};
use lunarlight_redact::Redactor;

/// How many lines wait to be written before one more is lost.
const MOST: usize = 4096;

/// How long what is left to write is waited for as the process ends.
const ENDING: Duration = Duration::from_secs(1);

/// A sink for [`App::log`](lunarlight_moth::App::log) that writes each line,
/// in the form it is given, to an output that may take it slowly: a pipe a
/// container's runtime reads, a terminal, a file on a disk that is full.
///
/// A line is handed to a thread that writes it, and whoever logs it goes on
/// at once. As many as 4096 lines wait for the output. A line that comes
/// while so many do is lost, rather than a request held up or memory
/// filled, and once the output takes lines again, one at `warning` says how
/// many were.
///
/// Dropped, as the application is once its host has stopped, it waits a
/// second at most for what is left to be written.
///
/// ```
/// use lunarlight_moth::{App, LogForm};
/// use lunarlight_moth_tokio::Queued;
///
/// let app = App::new(()).log(Queued::stderr(LogForm::Json)?);
/// # drop(app);
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct Queued {
    form: LogForm,
    /// Where lines are handed to the thread, until this is dropped.
    lines: Option<SyncSender<String>>,
    /// How many were lost since the thread last said so.
    lost: Arc<AtomicU64>,
    /// What the thread drops once it has written its last.
    written: Mutex<Receiver<()>>,
    /// How long this waits for that.
    ending: Duration,
}

impl Queued {
    /// A sink that writes each line in `form` to the process's standard
    /// error, which a container's runtime collects.
    ///
    /// # Errors
    ///
    /// The operating system's, where it starts no thread.
    pub fn stderr(form: LogForm) -> io::Result<Self> {
        Self::new(form, io::stderr())
    }

    /// A sink that writes each line in `form` to `out`.
    ///
    /// # Errors
    ///
    /// As [`Queued::stderr`].
    pub fn new(form: LogForm, out: impl Write + Send + 'static) -> io::Result<Self> {
        Self::holding(form, out, MOST, ENDING)
    }

    /// The same, holding at most `most` lines, and waiting `ending` at most
    /// for the last to be written.
    fn holding(
        form: LogForm,
        out: impl Write + Send + 'static,
        most: usize,
        ending: Duration,
    ) -> io::Result<Self> {
        let (lines, taken) = sync_channel(most);
        let (open, written) = channel();
        let lost = Arc::new(AtomicU64::new(0));
        let losing = Arc::clone(&lost);
        thread::Builder::new()
            .name("moth-log".to_owned())
            .spawn(move || {
                writing(form, out, &taken, &losing);
                drop(open);
            })?;
        Ok(Self {
            form,
            lines: Some(lines),
            lost,
            written: Mutex::new(written),
            ending,
        })
    }
}

/// Writes each of `lines` to `out` until none can come, and after each, in
/// `form`, how many were `lost` where any was. What cannot be written is
/// lost too, as there is nowhere else to say so.
fn writing(form: LogForm, mut out: impl Write, lines: &Receiver<String>, lost: &AtomicU64) {
    // The rules of a redactor are compiled once, for the few lines that are
    // this sink's own.
    let redactor = Redactor::builder().build().ok();
    while let Ok(line) = lines.recv() {
        out.write_all(line.as_bytes()).ok();
        let count = lost.swap(0, Ordering::Relaxed);
        if count > 0 {
            let said = format!("lines of the log lost, as its output was slow: {count}");
            let said = host_line(redactor.as_ref(), Level::Warning, &said);
            out.write_all(ended(&said, form).as_bytes()).ok();
        }
    }
    out.flush().ok();
}

/// `line` in `form`, with its line end.
fn ended(line: &Line, form: LogForm) -> String {
    let mut written = line.written(form);
    written.push('\n');
    written
}

impl Log for Queued {
    fn write(&self, line: &Line) {
        let written = ended(line, self.form);
        let taken = self.lines.as_ref().map(|lines| lines.try_send(written));
        if !matches!(taken, Some(Ok(()))) {
            self.lost.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Lets go of the thread, once it has written what is left or has taken too
/// long to.
impl Drop for Queued {
    fn drop(&mut self) {
        self.lines = None;
        let written = self.written.get_mut();
        let written = written.unwrap_or_else(PoisonError::into_inner);
        // Nothing is sent: the thread drops its end as it is done.
        written.recv_timeout(self.ending).ok();
    }
}

/// Its form, and how many lines were lost and not said yet.
impl fmt::Debug for Queued {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Queued")
            .field("form", &self.form)
            .field("lost", &self.lost.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
