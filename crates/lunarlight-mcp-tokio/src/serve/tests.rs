use std::future::ready;
use std::io;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use lunarlight_mcp::{Content, Info, Limits, List, Tool, ToolResult};
use tokio::io::{
    AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, DuplexStream, Lines as Read, ReadHalf,
    WriteHalf, duplex, split,
};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, spawn, yield_now};
use tokio::time::timeout;

use super::*;

/// How long a test waits for what has to come: long enough for a machine
/// that does much else.
const LONG: Duration = Duration::from_secs(20);

/// A question the application was asked, answered by the test.
struct Question {
    name: String,
    caller: Caller,
    answer: oneshot::Sender<Outcome>,
}

/// A client of a server that is served, and the application behind it.
struct Client {
    input: WriteHalf<DuplexStream>,
    output: Read<BufReader<ReadHalf<DuplexStream>>>,
    questions: mpsc::UnboundedReceiver<Question>,
    stop: Option<oneshot::Sender<()>>,
    notes: Arc<Mutex<Vec<Note>>>,
    serving: JoinHandle<Result<Ended, ServeError>>,
}

fn offered(limits: Limits) -> Server {
    let any = r#"{"type":"object"}"#;
    let sum = r#"{"type":"object","required":["sum"]}"#;
    Server::new(Info::new("acme", "1"), limits)
        .changing()
        .tool(Tool::new("echo", any))
        .unwrap()
        .tool(Tool::new("add", any).output(sum))
        .unwrap()
}

/// A tool's answer of one text.
fn text(said: &str) -> Outcome {
    let content = vec![Content::text(said)];
    Outcome::Tool(ToolResult::new(content))
}

impl Client {
    /// A client that was greeted and said it is ready, of `server` with
    /// `grace`, over a pair that holds `room` bytes each way. The tool named
    /// in its question is answered by the test, unless its arguments have it
    /// panic, `at once` or `later`.
    async fn greeted(server: Server, grace: Duration, room: usize) -> Self {
        Self::greeted_in("2025-11-25", server, grace, room).await
    }

    /// The same, greeted in `revision`.
    async fn greeted_in(revision: &str, server: Server, grace: Duration, room: usize) -> Self {
        let mut client = Self::begun(server, grace, grace, room);
        client.greet(revision).await;
        client
    }

    /// The same, which said nothing yet, with a grace for either end.
    fn begun(server: Server, end: Duration, stopping: Duration, room: usize) -> Self {
        let (near, far) = duplex(room);
        let (input, output) = split(far);
        let (ask, questions) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel::<()>();
        let notes = Arc::new(Mutex::new(Vec::new()));
        let told = Arc::clone(&notes);
        let serve = Serve::new(server)
            .end_grace(end)
            .stop_grace(stopping)
            .noting(move |note| told.lock().unwrap().push(note.clone()));
        let stop_told = async move {
            // A sender that is gone says nothing.
            if stopped.await.is_err() {
                pending::<()>().await;
            }
        };
        let serving = spawn(serve.over(input, output, stop_told, move |asked, caller| {
            let Ask::Tool { name, arguments } = asked else {
                panic!("only tools are offered");
            };
            assert!(!arguments.contains("at once"), "as it is called");
            let (answer, answered) = oneshot::channel();
            let question = Question {
                name,
                caller,
                answer,
            };
            ask.send(question).ok();
            async move {
                yield_now().await;
                assert!(!arguments.contains("later"), "as it runs");
                answered.await.unwrap_or(Outcome::Failed)
            }
        }));
        let (output, input) = split(near);
        Self {
            input,
            output: BufReader::new(output).lines(),
            questions,
            stop: Some(stop),
            notes,
            serving,
        }
    }

    /// Greets it in `revision`, and says that the client is ready.
    async fn greet(&mut self, revision: &str) {
        let who = r#""capabilities":{},"clientInfo":{"name":"host","version":"1"}"#;
        let params = format!(r#"{{"protocolVersion":"{revision}",{who}}}"#);
        self.say(&format!(
            r#"{{"jsonrpc":"2.0","id":0,"method":"initialize","params":{params}}}"#
        ))
        .await;
        assert!(self.read().await.contains(revision));
        self.say(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .await;
    }

    /// One of the usual limits, a long grace and room for much.
    async fn usual() -> Self {
        Self::greeted(offered(Limits::new()), LONG, 1024 * 1024).await
    }

    async fn say(&mut self, message: &str) {
        let line = format!("{message}\n");
        let wrote = timeout(LONG, self.input.write_all(line.as_bytes())).await;
        wrote.unwrap().unwrap();
    }

    /// Calls `tool` with `arguments` as the request `id`.
    async fn call(&mut self, id: u32, tool: &str, arguments: &str) {
        let params = format!(
            r#"{{"name":"{tool}","arguments":{arguments},"_meta":{{"progressToken":{id}}}}}"#
        );
        self.say(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{params}}}"#
        ))
        .await;
    }

    async fn cancel(&mut self, id: u32) {
        self.say(&format!(
            r#"{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":{id}}}}}"#
        ))
        .await;
    }

    async fn ping(&mut self, id: u32) {
        self.say(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"ping"}}"#))
            .await;
    }

    async fn read(&mut self) -> String {
        self.line().await.unwrap()
    }

    /// The next line, or none where the output ended.
    async fn line(&mut self) -> Option<String> {
        timeout(LONG, self.output.next_line())
            .await
            .unwrap()
            .unwrap()
    }

    async fn question(&mut self) -> Question {
        timeout(LONG, self.questions.recv()).await.unwrap().unwrap()
    }

    fn stop(&mut self) {
        self.stop.take().unwrap().send(()).unwrap();
    }

    fn notes(&self) -> Vec<Note> {
        self.notes.lock().unwrap().clone()
    }

    /// Closes the input, and answers the lines written after and how it ended.
    async fn closed(mut self) -> (Vec<String>, Ended) {
        self.input.shutdown().await.unwrap();
        self.ended().await
    }

    async fn ended(mut self) -> (Vec<String>, Ended) {
        let mut lines = Vec::new();
        while let Some(line) = self.line().await {
            lines.push(line);
        }
        (lines, self.serving.await.unwrap().unwrap())
    }
}

/// The reply to the ping `id`.
fn pong(id: u32) -> String {
    format!(r#"{{"jsonrpc":"2.0","result":{{}},"id":{id}}}"#)
}

/// The reply that the tool called by `id` said `said`.
fn told(id: u32, said: &str) -> String {
    let result = format!(r#"{{"content":[{{"type":"text","text":"{said}"}}]}}"#);
    format!(r#"{{"jsonrpc":"2.0","result":{result},"id":{id}}}"#)
}

/// The reply that the tool called by `id` failed.
fn failed(id: u32) -> String {
    let result = r#"{"content":[{"type":"text","text":"The tool failed."}],"isError":true}"#;
    format!(r#"{{"jsonrpc":"2.0","result":{result},"id":{id}}}"#)
}

#[tokio::test]
async fn questions_run_at_once_and_each_is_answered_as_it_is_done() {
    let mut client = Client::usual().await;
    client.call(1, "echo", "{}").await;
    client.call(2, "echo", "{}").await;
    let (first, second) = (client.question().await, client.question().await);
    assert_eq!(first.name, "echo");
    client.ping(3).await;
    assert_eq!(client.read().await, pong(3), "lines are read as they run");
    second.answer.send(text("second")).unwrap();
    assert_eq!(client.read().await, told(2, "second"));
    first.answer.send(text("first")).unwrap();
    assert_eq!(client.read().await, told(1, "first"));
    let notes = Arc::clone(&client.notes);
    assert_eq!(client.closed().await, (vec![], Ended::Input));
    assert!(notes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_cancellation_drops_the_work_and_nothing_is_written_of_it() {
    let mut client = Client::usual().await;
    client.call(1, "echo", "{}").await;
    client.call(2, "echo", "{}").await;
    let (mut first, second) = (client.question().await, client.question().await);
    client.cancel(1).await;
    timeout(LONG, first.answer.closed()).await.unwrap();
    first.caller.progress(1.0, None, None);
    second.answer.send(text("b")).unwrap();
    assert_eq!(client.read().await, told(2, "b"));
    let notes = Arc::clone(&client.notes);
    assert_eq!(client.closed().await, (vec![], Ended::Input));
    assert!(
        notes.lock().unwrap().is_empty(),
        "a cancellation is no fault"
    );
}

#[tokio::test]
async fn a_question_cancelled_in_the_batch_that_asks_it_is_never_answered() {
    // The one revision that has batches.
    let server = offered(Limits::new());
    let mut client = Client::greeted_in("2025-03-26", server, LONG, 4096).await;
    client
        .say(concat!(
            r#"[{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"echo"}},"#,
            r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":8}},"#,
            r#"{"jsonrpc":"2.0","id":9,"method":"ping"}]"#,
        ))
        .await;
    assert_eq!(client.read().await, format!("[{}]", pong(9)));
    // The work was dropped before it began, and the next is run as ever.
    client.call(10, "add", "{}").await;
    let question = client.question().await;
    assert_eq!(question.name, "add");
    question.answer.send(Outcome::Failed).unwrap();
    assert!(client.read().await.contains(r#""id":10"#));
    let notes = Arc::clone(&client.notes);
    assert_eq!(client.closed().await, (vec![], Ended::Input));
    assert!(
        notes.lock().unwrap().is_empty(),
        "a cancellation is no fault"
    );
}

#[tokio::test]
async fn no_more_run_at_once_than_the_limits_let_a_session_hold() {
    let limits = Limits::new().pending(1);
    let mut client = Client::greeted(offered(limits), LONG, 4096).await;
    client.call(1, "echo", "{}").await;
    let question = client.question().await;
    client.call(2, "echo", "{}").await;
    assert!(client.read().await.contains("Too many requests in flight"));
    question.answer.send(text("a")).unwrap();
    assert_eq!(client.read().await, told(1, "a"));
    client.call(3, "echo", "{}").await;
    let question = client.question().await;
    question.answer.send(text("c")).unwrap();
    assert_eq!(client.closed().await, (vec![told(3, "c")], Ended::Input));
}

#[tokio::test]
async fn progress_that_rises_is_told_before_the_answer() {
    let mut client = Client::usual().await;
    client.call(7, "echo", "{}").await;
    let question = client.question().await;
    assert!(question.caller.wants_progress());
    question.caller.progress(1.0, Some(4.0), Some("one"));
    question.caller.progress(1.0, Some(4.0), Some("no further"));
    question.caller.progress(2.0, None, None);
    question.answer.send(text("a")).unwrap();
    let progress = |rest: &str| {
        let params = format!(r#"{{"progressToken":7,{rest}}}"#);
        format!(r#"{{"jsonrpc":"2.0","method":"notifications/progress","params":{params}}}"#)
    };
    let one = progress(r#""progress":1,"total":4,"message":"one""#);
    assert_eq!(client.read().await, one);
    assert_eq!(client.read().await, progress(r#""progress":2"#));
    assert_eq!(client.closed().await, (vec![told(7, "a")], Ended::Input));
}

#[tokio::test]
async fn what_is_under_way_as_a_list_changes_is_held_to_the_server_it_was_asked_of() {
    let mut client = Client::usual().await;
    client.call(7, "echo", "{}").await;
    let question = client.question().await;
    question.answer.send(text("a")).unwrap();
    assert_eq!(client.read().await, told(7, "a"));
    // The caller outlives its request, and what it offers is the server from
    // here on. The tool under way promised more than a text, and is not in it.
    let third = Server::new(Info::new("acme", "2"), Limits::new())
        .changing()
        .tool(Tool::new("third", r#"{"type":"object"}"#))
        .unwrap();
    client.call(8, "add", "{}").await;
    let add = client.question().await;
    question.caller.changed(List::Tools, third);
    assert_eq!(
        client.read().await,
        r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#
    );
    add.answer.send(text("off")).unwrap();
    assert_eq!(client.read().await, failed(8));
    client.call(9, "third", "{}").await;
    let asked = client.question().await;
    assert_eq!(asked.name, "third");
    asked.answer.send(text("c")).unwrap();
    assert_eq!(client.closed().await, (vec![told(9, "c")], Ended::Input));
}

#[tokio::test]
async fn work_that_panics_is_a_failure_and_the_rest_goes_on() {
    let mut client = Client::usual().await;
    client.call(1, "echo", "{}").await;
    let first = client.question().await;
    client.call(2, "echo", r#"{"panics":"later"}"#).await;
    client.question().await;
    assert_eq!(client.read().await, failed(2));
    client.call(3, "echo", r#"{"panics":"at once"}"#).await;
    assert_eq!(client.read().await, failed(3));
    let what = || "the tool `echo`".to_owned();
    let panicked = || Note::Panicked { what: what() };
    assert_eq!(client.notes(), [panicked(), panicked()]);
    first.answer.send(text("a")).unwrap();
    assert_eq!(client.closed().await, (vec![told(1, "a")], Ended::Input));
}

#[tokio::test]
async fn what_is_no_answer_is_a_failure_and_noted() {
    let mut client = Client::usual().await;
    client.call(1, "add", "{}").await;
    client.question().await.answer.send(text("off")).unwrap();
    assert_eq!(client.read().await, failed(1));
    client.call(2, "echo", "{}").await;
    let question = client.question().await;
    question.answer.send(Outcome::NotFound).unwrap();
    assert_eq!(client.read().await, failed(2));
    let notes: Vec<(String, &str)> = client
        .notes()
        .into_iter()
        .map(|note| match note {
            Note::Unanswered { what, why } => (what, why.kind()),
            other => panic!("{other}"),
        })
        .collect();
    let expected = [
        ("the tool `add`", "off_schema"),
        ("the tool `echo`", "mismatched"),
    ];
    let expected = expected.map(|(what, why)| (what.to_owned(), why));
    assert_eq!(notes, expected);
}

#[tokio::test]
async fn a_client_that_does_not_read_is_read_no_further_and_loses_nothing() {
    let mut client = Client::greeted(offered(Limits::new()), LONG, 512).await;
    let many = 20_000;
    let mut asked = 0;
    // It writes until nothing more is taken.
    while asked < many {
        let line = format!("{{\"jsonrpc\":\"2.0\",\"id\":{asked},\"method\":\"ping\"}}\n");
        let mut rest = line.as_bytes();
        let wrote = async {
            while !rest.is_empty() {
                let wrote = client.input.write(rest).await.unwrap();
                rest = &rest[wrote..];
            }
        };
        if timeout(Duration::from_millis(200), wrote).await.is_err() {
            break;
        }
        asked += 1;
    }
    assert!(
        asked < many,
        "a client that reads nothing is read without end"
    );
    assert!(asked > 100, "a client is read as long as there is room");
    for id in 0..asked {
        assert_eq!(client.read().await, pong(id));
    }
}

#[tokio::test]
async fn a_last_line_without_an_end_is_answered_and_a_line_too_long_is_refused() {
    let limits = Limits::new().bytes(256);
    let mut client = Client::greeted(offered(limits), LONG, 4096).await;
    client.say(&"a".repeat(300)).await;
    assert!(client.read().await.contains("Invalid Request"));
    client.ping(1).await;
    assert_eq!(client.read().await, pong(1), "the next line is read");
    let last = br#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
    client.input.write_all(last).await.unwrap();
    assert_eq!(client.closed().await, (vec![pong(2)], Ended::Input));
}

#[tokio::test]
async fn what_is_under_way_as_it_stops_has_its_grace_to_finish() {
    let mut client = Client::usual().await;
    client.call(1, "echo", "{}").await;
    let question = client.question().await;
    client.stop();
    // Nothing is read once it was told to stop, and the work goes on.
    yield_now().await;
    question.answer.send(text("a")).unwrap();
    assert_eq!(client.ended().await, (vec![told(1, "a")], Ended::Stopped));
}

#[tokio::test]
async fn what_outlasts_its_grace_is_dropped_and_counted() {
    let short = Duration::from_millis(50);
    let mut client = Client::greeted(offered(Limits::new()), short, 4096).await;
    client.call(1, "echo", "{}").await;
    client.call(2, "echo", "{}").await;
    let (mut first, _second) = (client.question().await, client.question().await);
    let notes = Arc::clone(&client.notes);
    assert_eq!(client.closed().await, (vec![], Ended::Input));
    timeout(LONG, first.answer.closed()).await.unwrap();
    assert_eq!(*notes.lock().unwrap(), [Note::Cut { requests: 2 }]);
}

/// How a server ends whose client left one call open and closed its input,
/// was told to stop, or both, with the graces `end` and `stopping`.
async fn left(end: Duration, stopping: Duration, closes: bool, stops: bool) -> Vec<Note> {
    let mut client = Client::begun(offered(Limits::new()), end, stopping, 4096);
    client.greet("2025-11-25").await;
    client.call(1, "echo", "{}").await;
    let mut question = client.question().await;
    if closes {
        client.input.shutdown().await.unwrap();
        // The end is read before it is told to stop, as nothing else runs.
        for _ in 0..8 {
            yield_now().await;
        }
    }
    if stops {
        client.stop();
    }
    let notes = Arc::clone(&client.notes);
    let expected = if closes { Ended::Input } else { Ended::Stopped };
    assert_eq!(client.ended().await, (vec![], expected));
    timeout(LONG, question.answer.closed()).await.unwrap();
    notes.lock().unwrap().clone()
}

#[tokio::test(start_paused = true)]
async fn each_end_has_a_grace_of_its_own_and_the_first_that_is_over_counts() {
    let (short, long) = (Duration::from_secs(2), Duration::from_secs(9));
    for (end, stopping, closes, stops, took) in [
        (short, long, true, false, short),
        (long, short, true, false, long),
        (short, long, false, true, long),
        (long, short, false, true, short),
        // A stop is heard while the end of the input has its grace.
        (long, short, true, true, short),
        (short, long, true, true, short),
        // A grace past what a clock holds is over never.
        (Duration::MAX, short, true, true, short),
        (short, Duration::MAX, true, true, short),
    ] {
        let began = Instant::now();
        let notes = left(end, stopping, closes, stops).await;
        assert_eq!(notes, [Note::Cut { requests: 1 }]);
        let over = began.elapsed();
        let case = format!("{end:?} {stopping:?} {closes} {stops}: {over:?}");
        assert!(
            over >= took && over < took + Duration::from_secs(1),
            "{case}"
        );
    }
}

#[tokio::test]
async fn a_client_that_reads_no_more_does_not_keep_it_from_ending() {
    let short = Duration::from_millis(50);
    let mut client = Client::greeted(offered(Limits::new()), short, 512).await;
    client.call(1, "echo", "{}").await;
    let question = client.question().await;
    question.answer.send(text(&"a".repeat(4096))).unwrap();
    // The answer is under way once its first bytes are here.
    let begun = timeout(LONG, client.output.get_mut().fill_buf()).await;
    assert_ne!(begun.unwrap().unwrap().len(), 0);
    client.stop();
    let ended = timeout(LONG, client.serving).await.unwrap();
    assert_eq!(ended.unwrap().unwrap(), Ended::Stopped);
    assert!(
        client.notes.lock().unwrap().is_empty(),
        "no request was cut"
    );
}

#[tokio::test]
async fn an_output_the_client_closed_ends_it_and_drops_the_work() {
    let (mut near, input) = duplex(4096);
    let (output, far) = duplex(4096);
    drop(far);
    let serving =
        spawn(
            Serve::new(offered(Limits::new()))
                .over(input, output, pending(), |_, _| ready(Outcome::Failed)),
        );
    near.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n")
        .await
        .unwrap();
    let ended = timeout(LONG, serving).await.unwrap().unwrap();
    assert_eq!(ended.unwrap(), Ended::Closed);
}

#[tokio::test]
async fn a_note_that_panics_is_lost_and_its_request_is_answered() {
    let asked = concat!(
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"#,
        r#""protocolVersion":"2025-11-25","capabilities":{},"#,
        r#""clientInfo":{"name":"host","version":"1"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"echo"}}"#,
        "\n",
    );
    let mut said = Vec::new();
    let serve = Serve::new(offered(Limits::new())).noting(|_: &Note| panic!("a broken log"));
    // It is no answer to a tool's question, so it is noted.
    let answer = |_: Ask, _: Caller| ready(Outcome::NotFound);
    let serving = serve.over(asked.as_bytes(), &mut said, pending(), answer);
    assert_eq!(serving.await.unwrap(), Ended::Input);
    let said = String::from_utf8(said).unwrap();
    assert_eq!(said.lines().last(), Some(failed(1).as_str()));
}

/// A stream that fails as it says, whatever it is asked.
struct Broken(ErrorKind);

impl AsyncRead for Broken {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Ready(Err(self.0.into()))
    }
}

impl AsyncWrite for Broken {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Ready(Err(self.0.into()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

#[tokio::test]
async fn a_stream_that_fails_ends_it_with_an_error_of_its_side() {
    let serve = || Serve::new(offered(Limits::new()));
    let answer = |_: Ask, _: Caller| ready(Outcome::Failed);
    let broken = || Broken(ErrorKind::Other);
    let reading = serve().over(broken(), Vec::new(), pending(), answer).await;
    assert_eq!(reading.unwrap_err().kind(), "input");
    let ping: &[u8] = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n";
    let writing = serve().over(ping, broken(), pending(), answer).await;
    assert_eq!(writing.unwrap_err().kind(), "output");
    // A client that is gone is no fault, by a pipe or by a socket.
    for kind in [
        ErrorKind::BrokenPipe,
        ErrorKind::ConnectionReset,
        ErrorKind::ConnectionAborted,
    ] {
        let closed = serve().over(ping, Broken(kind), pending(), answer).await;
        assert_eq!(closed.unwrap(), Ended::Closed, "{kind}");
    }
}

#[test]
fn a_server_to_be_served_shows_its_graces_alone() {
    let serve = Serve::new(offered(Limits::new()));
    let serve = serve.stop_grace(Duration::from_secs(2));
    assert_eq!(
        format!("{serve:?}"),
        "Serve { end_grace: 5s, stop_grace: 2s, .. }"
    );
}
