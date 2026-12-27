//! The sessions of `vectors/mcp/session/`, spoken by a client over a pair in
//! memory: what the crate `lunarlight-mcp` answers to each message is what a
//! client reads on a line of its own.
//!
//! The head of `lunarlight-mcp`'s own runner says the shapes. A session that
//! is taken up in a phase is first brought there, as a client does: greeted
//! in its revision, and told that the client is ready. Each case is spoken up
//! to the first step an application on this crate has no way to do:
//!
//! - an answer that is refused and given again, as a refused one is answered
//!   with a failure here;
//! - a list that changed where nothing was asked;
//! - a question cancelled in the batch that asks it, which is dropped before
//!   the application sees it.
//!
//! A case whose lines are too short for a greeting is not spoken, nor one
//! that asks before it greets on a transport that has headers, which is
//! refused otherwise here. The cases of another kind are not this crate's.

#[cfg(test)]
#[path = "../../lunarlight-mcp/tests/vectors/given.rs"]
mod given;

#[cfg(test)]
mod runner {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::future::pending;
    use std::time::Duration;

    use lunarlight_mcp::{Ask, Outcome};
    use lunarlight_mcp_tokio::{Caller, Ended, Serve};
    use lunarlight_testkit::vectors::{Vector, answer_vectors_with};
    use serde_json::{Value as Json, json};
    use tokio::io::{
        AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, DuplexStream, Lines, ReadHalf,
        WriteHalf, duplex, split,
    };
    use tokio::sync::{mpsc, oneshot};
    use tokio::time::timeout;

    use super::given::{each, outcome, question, server, text, word};

    /// How long the client waits for a line or a question.
    const LONG: Duration = Duration::from_secs(20);

    /// The case whose lines are too short for a greeting.
    const SHORT: &str = "/a-message-longer-than-the-limits";

    /// The case that asks before it greets where a transport has headers. The
    /// cases of `session/lines/` ask on this one.
    const HEADED: &str = "/only-ping-before-it-is-greeted";

    /// What an application was asked, and where its answer goes.
    struct Question {
        ask: Ask,
        caller: Caller,
        answer: oneshot::Sender<Outcome>,
    }

    /// A client's two ends, and the application behind the server.
    struct Client {
        input: WriteHalf<DuplexStream>,
        output: Lines<BufReader<ReadHalf<DuplexStream>>>,
        questions: mpsc::UnboundedReceiver<Question>,
        /// The questions that are open, each by its ticket.
        open: HashMap<u64, Question>,
    }

    impl Client {
        async fn write(&mut self, message: &str) {
            self.input.write_all(message.as_bytes()).await.unwrap();
            self.input.write_all(b"\n").await.unwrap();
        }

        /// The next line, or `null` where none comes.
        async fn reply(&mut self) -> Json {
            match timeout(LONG, self.output.next_line()).await {
                Ok(line) => json!(line.unwrap()),
                Err(_) => Json::Null,
            }
        }

        /// Brings the session to where `resumed` has it.
        async fn begin(&mut self, resumed: &Json) {
            let phase = word(resumed, "phase");
            if phase == "new" {
                return;
            }
            let greeting = json!({ "jsonrpc": "2.0", "id": "begin", "method": "initialize",
                "params": {
                    "protocolVersion": resumed["revision"],
                    "capabilities": {},
                    "clientInfo": { "name": "host", "version": "1" },
                } });
            self.write(&greeting.to_string()).await;
            let greeted = self.reply().await.to_string();
            assert!(greeted.contains(word(resumed, "revision")), "{greeted}");
            if phase == "ready" {
                self.write(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
                    .await;
            }
        }

        /// What the message `sent` came to, each of its steps as `expected`
        /// has one of its kind.
        async fn received(&mut self, sent: &str, expected: &Json) -> Json {
            self.write(sent).await;
            let mut steps = Vec::new();
            for step in each(expected, "steps") {
                if step.get("reply").is_some() {
                    steps.push(json!({ "reply": self.reply().await }));
                } else if let Some(ask) = step.get("ask") {
                    let asked = timeout(LONG, self.questions.recv()).await;
                    let asked = asked.unwrap().unwrap();
                    // An application is not told the ticket, which only counts
                    // the questions.
                    let mut said = question(&asked.ask, asked.caller.wants_progress());
                    said["ticket"] = ask["ticket"].clone();
                    self.open.insert(ask["ticket"].as_u64().unwrap(), asked);
                    steps.push(json!({ "ask": said }));
                } else {
                    let ticket = step["cancelled"].as_u64().unwrap();
                    let mut cancelled = self.open.remove(&ticket).unwrap();
                    timeout(LONG, cancelled.answer.closed()).await.unwrap();
                    steps.push(json!({ "cancelled": ticket }));
                }
            }
            json!({
                "steps": steps,
                "phase": expected["phase"],
                "pending": self.open.len(),
            })
        }

        /// What is written once `step` was done, where `expected` has a reply.
        async fn done(&mut self, step: &Json, expected: &Json) -> Json {
            if let Some(answer) = step.get("answer") {
                let ticket = answer["ticket"].as_u64().unwrap();
                let open = self.open.remove(&ticket).unwrap();
                open.answer.send(outcome(&answer["outcome"])).unwrap();
            } else {
                let told = &step["progress"];
                let total = told.get("total").and_then(Json::as_f64);
                let came = told["progress"].as_f64().unwrap();
                let open = &self.open[&told["ticket"].as_u64().unwrap()];
                open.caller.progress(came, total, text(told, "message"));
            }
            if expected["reply"].is_null() {
                return json!({ "reply": null });
            }
            json!({ "reply": self.reply().await })
        }
    }

    /// Whether an application on this crate does `step`, which came to
    /// `expected`.
    fn is_done_here((step, expected): &(&Json, &Json)) -> bool {
        let came = |kind: &str| each(expected, "steps").any(|step| step.get(kind).is_some());
        step.get("list_changed").is_none()
            && expected.get("error").is_none()
            && !(came("ask") && came("cancelled"))
    }

    /// The steps of `given` that are spoken, each with what it came to.
    async fn spoken(given: &Json, expect: &Json) -> (Vec<Json>, Vec<Json>) {
        let (near, far) = duplex(1024 * 1024);
        let (read, write) = split(far);
        let (ask, questions) = mpsc::unbounded_channel();
        // The questions left open at the end are not waited for.
        let serve = Serve::new(server(&given["server"]).unwrap()).end_grace(Duration::ZERO);
        let serving = tokio::spawn(serve.over(read, write, pending(), move |asked, caller| {
            let (answer, answered) = oneshot::channel();
            let question = Question {
                ask: asked,
                caller,
                answer,
            };
            ask.send(question).ok();
            async move { answered.await.unwrap_or(Outcome::Failed) }
        }));
        let (output, input) = split(near);
        let mut client = Client {
            input,
            output: BufReader::new(output).lines(),
            questions,
            open: HashMap::new(),
        };
        if let Some(resumed) = given.get("resumed") {
            client.begin(resumed).await;
        }
        let (mut expected, mut answers) = (Vec::new(), Vec::new());
        let steps = each(given, "steps").zip(each(expect, "ok"));
        for (step, came) in steps.take_while(is_done_here) {
            expected.push(came.clone());
            answers.push(match text(step, "receive") {
                // An empty line is no message on this transport.
                Some("") => came.clone(),
                Some(message) => client.received(message, came).await,
                None => client.done(step, came).await,
            });
        }
        // Nothing was written that no step expected: the next line is this.
        client
            .write(r#"{"jsonrpc":"2.0","id":"end","method":"ping"}"#)
            .await;
        expected.push(json!(true));
        answers.push(json!(client.reply().await.to_string().contains("end")));
        client.input.shutdown().await.unwrap();
        let ended = timeout(LONG, serving).await.unwrap().unwrap();
        assert_eq!(ended.unwrap(), Ended::Input);
        (expected, answers)
    }

    #[test]
    fn every_session_is_spoken_as_the_vectors_expect_it() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let steps = Cell::new(0);
        let answered = answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/mcp"),
            "mcp",
            |case, text| {
                let other = case.ends_with(SHORT) || case.ends_with(HEADED);
                (case.starts_with("session/") && !other).then_some(text)
            },
            |vector: Vector| {
                let spoken = runtime.block_on(spoken(&vector.input, &vector.expect));
                steps.set(steps.get() + spoken.1.len());
                (Json::from(spoken.0), Json::from(spoken.1))
            },
        );
        if let Err(failures) = answered {
            panic!("{failures}");
        }
        assert!(steps.get() > 150, "only {} steps were spoken", steps.get());
    }
}
