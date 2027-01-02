//! The shared vectors of `vectors/queue/`, run through this crate.
//!
//! They hold the event a message is sent as, byte for byte, what is read of
//! an event another system wrote, and the letter a message set aside is: a
//! queue is a contract between programs, and one of another language may
//! stand at either end. When a message is tried again, and where it is
//! kept, are held by tests over a clock and a database.
//!
//! # The shapes
//!
//! A queue is `{ "source", "type" }`, what its messages say of themselves,
//! with `"also"`, a list of the other types it takes.
//!
//! - `envelope/sent/…`: `input` is `{ "queue", "id", "message" }`, the
//!   message as the text of its JSON, and `"trace"`, the `traceparent` and
//!   the `tracestate` of the span it is sent from. `expect` is
//!   `{ "ok": <text> }`, the event as a queue carries it, or
//!   `{ "error": "refused" }`.
//! - `envelope/read/…`: `input` is `{ "queue", "body" }`, what a queue
//!   carried. `expect` is `{ "ok": { "id", "type", "message" } }`, the id
//!   the message is known by, the type of its event and the text of its
//!   JSON, with `"trace"`, the `traceparent` it carries, where there is
//!   one; or `{ "error": <kind> }`, `unreadable` or `unknown`, the kind it
//!   is set aside as, on its last try at the latest.
//! - `envelope/letter/…`: `input` is `{ "from", "id", "body", "attempts",
//!   "aside", "reason" }`, the name of the queue it was set aside from
//!   first, and the body `null` where it was no text. `expect` is
//!   `{ "ok": <text> }`, the letter.

#[cfg(test)]
mod runner {
    use std::sync::{Arc, Mutex};

    use lunarlight_http::trace_context::SpanContext;
    use lunarlight_json::{New, Node};
    use lunarlight_queue::{
        Aside, AsideKind, Consumer, DeadLetter, Envelope, Message, MessageId, Queue, QueueName,
        Queues, Received, STANDARD_TRIES, Unfit, Verdict, WorkError,
    };
    use lunarlight_rand::Undrawn;
    use lunarlight_testkit::answered;
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    /// A message that is whatever JSON it is written as.
    struct Raw(String);

    impl Message for Raw {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Raw(&self.0))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self(node.raw().to_owned()))
        }
    }

    /// The queue `input` describes, which tries a message once, so that what
    /// is set aside after its last try is set aside at its first.
    fn queue(input: &Json) -> Queue<Raw> {
        let given = &input["queue"];
        let envelope = Envelope::new(
            given["source"].as_str().unwrap(),
            given["type"].as_str().unwrap(),
        )
        .unwrap();
        let also = given["also"].as_array().into_iter().flatten();
        let envelope = also.fold(envelope, |envelope, named| {
            envelope.also(named.as_str().unwrap())
        });
        Queue::new(QueueName::new("vectors").unwrap(), envelope).tries(STANDARD_TRIES.once())
    }

    fn sent(input: &Json) -> Json {
        let id = MessageId::new(input["id"].as_str().unwrap()).unwrap();
        let message = Raw(input["message"].as_str().unwrap().to_owned());
        let trace = &input["trace"];
        let headers = ["traceparent", "tracestate"]
            .into_iter()
            .filter_map(|name| Some((name, trace[name].as_str()?)));
        let context = SpanContext::received(headers);
        match queue(input).outgoing(id, &message) {
            Ok(outgoing) => json!({ "ok": outgoing.traced(context.as_ref()).envelope() }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    fn read(input: &Json) -> Json {
        let handled = Arc::new(Mutex::new(Json::Null));
        let kept = Arc::clone(&handled);
        let keeps = move |received: Received<Raw>| {
            let mut ok = json!({
                "id": received.id().as_str(),
                "type": received.event().event_type(),
                "message": received.message().0,
            });
            if let Some(trace) = received.trace() {
                ok["trace"] = trace.traceparent().into();
            }
            *kept.lock().unwrap() = json!({ "ok": ok });
            async { Ok::<(), WorkError>(()) }
        };
        let queue = queue(input);
        let name = queue.name().clone();
        let queues = Queues::new()
            .with(Consumer::new(queue, keeps, Undrawn))
            .unwrap();
        let verdict = match queues
            .open(&name, input["body"].as_str().unwrap(), 1)
            .unwrap()
        {
            Ok(delivery) => answered(queues.deliver(&name, delivery)).unwrap().unwrap(),
            Err(aside) => Verdict::Aside(aside),
        };
        match verdict {
            Verdict::Aside(aside) => json!({ "error": aside.kind().name() }),
            _ => handled.lock().unwrap().clone(),
        }
    }

    fn letter(input: &Json) -> Json {
        let kind = AsideKind::named(input["aside"].as_str().unwrap()).unwrap();
        let attempts = input["attempts"].as_u64().unwrap();
        let letter = DeadLetter::new(
            QueueName::new(input["from"].as_str().unwrap()).unwrap(),
            MessageId::new(input["id"].as_str().unwrap()).unwrap(),
            input["body"].as_str().map(str::to_owned),
            u32::try_from(attempts).unwrap(),
            Aside::new(kind, input["reason"].as_str().unwrap()),
        );
        json!({ "ok": letter.envelope() })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let ran = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/queue"),
            "queue",
            |vector: Vector| {
                let (case, input) = (vector.case.as_str(), &vector.input);
                let answer = if case.starts_with("envelope/sent/") {
                    sent(input)
                } else if case.starts_with("envelope/read/") {
                    read(input)
                } else {
                    assert!(
                        case.starts_with("envelope/letter/"),
                        "{case}: no such kind of case"
                    );
                    letter(input)
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(ran >= 25, "{ran}");
    }
}
