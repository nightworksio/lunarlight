use std::sync::mpsc::Sender;

use super::*;

/// An output that says it was asked to write, and writes once it is let.
struct Slow {
    asked: Sender<()>,
    let_go: Receiver<()>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Write for Slow {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.asked.send(()).ok();
        self.let_go.recv().ok();
        self.written.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A sink over a [`Slow`] output that holds two lines and waits `ending` for
/// its last, with what hears it is asked to write, what lets it, and what it
/// wrote.
struct Held {
    sink: Queued,
    asked: Receiver<()>,
    letting: Sender<()>,
    written: Arc<Mutex<Vec<u8>>>,
}

fn held(form: LogForm, ending: Duration) -> Held {
    holding(form, (2, MOST_BYTES), ending)
}

/// The same, of a sink that holds as many lines and bytes as `most` says.
fn holding(form: LogForm, most: (usize, usize), ending: Duration) -> Held {
    let ((asking, asked), (letting, let_go)) = (channel(), channel());
    let written = Arc::new(Mutex::new(Vec::new()));
    let out = Slow {
        asked: asking,
        let_go,
        written: Arc::clone(&written),
    };
    let sink = Queued::holding(form, out, most, ending).unwrap();
    Held {
        sink,
        asked,
        letting,
        written,
    }
}

/// The host's line of `text`.
fn line(text: &str) -> Line {
    let redactor = Redactor::builder().build().unwrap();
    host_line(Some(&redactor), Level::Info, text)
}

/// Long enough for any machine, and never waited out where all is well; and
/// short enough that a test that waits it out has failed soon.
const LONG: Duration = Duration::from_secs(10);

#[test]
fn a_line_that_comes_while_the_queue_is_full_is_lost_and_said_to_be() {
    let Held {
        sink,
        asked,
        letting,
        written,
    } = held(LogForm::Text, LONG);
    sink.write(&line("one"));
    // The first line is being written, so two more wait for it.
    asked.recv_timeout(LONG).unwrap();
    for text in ["two", "three", "four", "five"] {
        sink.write(&line(text));
    }
    assert_eq!(format!("{sink:?}"), "Queued { form: Text, lost: 2, .. }");
    assert_eq!(*written.lock().unwrap(), b"");
    // The output takes whatever it is handed from here on.
    drop(letting);
    drop(sink);
    assert_eq!(
        String::from_utf8(written.lock().unwrap().clone()).unwrap(),
        concat!(
            "info one\n",
            "warning lines of the log lost, as its output was slow: 2\n",
            "info two\n",
            "info three\n",
        )
    );
}

#[test]
fn a_line_that_does_not_fit_the_bytes_left_is_lost_alone_until_one_is_written() {
    // Each line is `info `, its text and a line end.
    let Held {
        sink,
        asked,
        letting,
        written,
    } = holding(LogForm::Text, (9, 14), LONG);
    sink.write(&line("a"));
    asked.recv_timeout(LONG).unwrap();
    // Seven bytes are left: eight do not fit, seven do, and then none.
    for text in ["bc", "d", "e"] {
        sink.write(&line(text));
    }
    assert_eq!(format!("{sink:?}"), "Queued { form: Text, lost: 2, .. }");
    // The first is written, and what was lost is said: three times asked.
    letting.send(()).unwrap();
    asked.recv_timeout(LONG).unwrap();
    // It gave its seven bytes back, and no more.
    for text in ["fg", "h"] {
        sink.write(&line(text));
    }
    assert_eq!(format!("{sink:?}"), "Queued { form: Text, lost: 1, .. }");
    drop(letting);
    drop(sink);
    let written = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    let said: Vec<&str> = written
        .lines()
        .filter(|line| line.starts_with("info"))
        .collect();
    assert_eq!(said, ["info a", "info d", "info h"]);
}

#[test]
fn a_line_there_is_no_place_for_takes_none_of_the_bytes() {
    let Held {
        sink,
        asked,
        letting,
        ..
    } = holding(LogForm::Text, (1, 21), LONG);
    sink.write(&line("a"));
    asked.recv_timeout(LONG).unwrap();
    sink.write(&line("b"));
    sink.write(&line("c"));
    assert_eq!(sink.waiting.load(Ordering::Relaxed), 14);
    drop(letting);
}

#[test]
fn an_output_that_never_takes_a_line_is_waited_for_no_longer_than_told() {
    let Held {
        sink,
        asked,
        letting,
        written,
    } = held(LogForm::Json, Duration::from_millis(1));
    sink.write(&line("one"));
    asked.recv_timeout(LONG).unwrap();
    drop(sink);
    assert_eq!(*written.lock().unwrap(), b"");
    drop(letting);
}

#[test]
fn each_line_is_written_in_the_form_it_is_given_before_the_sink_is_let_go_of() {
    let Held {
        sink,
        letting,
        written,
        ..
    } = held(LogForm::Json, LONG);
    drop(letting);
    sink.write(&line("one"));
    drop(sink);
    assert_eq!(
        *written.lock().unwrap(),
        b"{\"level\":\"INFO\",\"message\":\"one\",\"attributes\":{}}\n"
    );
}

#[test]
fn a_sink_over_the_standard_error_loses_no_line_it_has_room_for() {
    let sink = Queued::stderr(LogForm::Text).unwrap();
    sink.write(&line("a line of the sink's own tests"));
    assert_eq!(format!("{sink:?}"), "Queued { form: Text, lost: 0, .. }");
    assert_eq!((MOST_LINES, MOST_BYTES), (4096, 8_388_608));
    assert_eq!(ENDING, Duration::from_secs(1));
}
