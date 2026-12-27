//! `lunarlight_mcp::Session` answers any messages in any order without
//! stopping the process, and keeps what it promises: every reply is JSON
//! on one line, it holds no more questions than its limits take, each
//! question has a ticket of its own that is answered once, a cancelled
//! one is answered no more, and a session never goes back a phase.
//!
//! The first byte chooses the revision the session speaks, or that it is on
//! a transport of lines, and whether its limits are small; the rest is the messages, one a line.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Options, parse};
use lunarlight_mcp::{
    Argument, Ask, Content, Contents, Info, Limits, Outcome, Phase, Prompt, Prompted, Resource,
    Revision, Server, Session, Step, Template, Ticket, Tool, ToolResult,
};

const SCHEMA: &str = r#"{"type":"object","properties":{"a":{"type":"integer"}}}"#;

fn server(limits: Limits) -> Server {
    let prompt = Prompt::new("p").argument(Argument::new("x").required());
    Server::new(Info::new("fuzz", "1"), limits)
        .changing()
        .tool(Tool::new("t", SCHEMA))
        .and_then(|server| server.tool(Tool::new("u", r#"{"type":"object"}"#)))
        .and_then(|server| server.resource(Resource::new("file:///a", "a")))
        .and_then(|server| server.template(Template::new("file:///{p}", "f")))
        .and_then(|server| server.prompt(prompt))
        .expect("the server is one the limits take")
}

/// What fits the question, so its answer is never refused.
fn outcome(ask: &Ask) -> Outcome {
    match ask {
        Ask::Tool { .. } => Outcome::Tool(ToolResult::new(vec![Content::text("a")])),
        Ask::Resource { uri } => Outcome::Resource(vec![Contents::text(uri, None, "a")]),
        Ask::Prompt { .. } => Outcome::Prompt(Prompted::new().user(Content::text("a"))),
        _ => Outcome::Failed,
    }
}

fn written(reply: &str) {
    assert!(!reply.contains('\n'), "a reply is one line");
    assert!(parse(reply, &Options::new()).is_ok(), "a reply is JSON");
}

const fn rank(phase: Phase) -> u8 {
    match phase {
        Phase::New => 0,
        Phase::Greeted => 1,
        _ => 2,
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let limits = if first & 0x80 == 0 {
        Limits::new()
    } else {
        Limits::new()
            .bytes(256)
            .depth(8)
            .page(1)
            .pending(2)
            .batch(2)
            .uri(16)
    };
    let revision = Revision::ALL[usize::from(first % 3)];
    let phase = [Phase::New, Phase::Greeted, Phase::Ready][usize::from((first >> 2) % 3)];
    let server = server(limits);
    let mut session = if first & 0x40 == 0 {
        Session::resumed(revision, phase)
    } else {
        Session::on_lines()
    };
    let mut seen = Vec::new();
    for line in rest.split(|byte| *byte == b'\n') {
        let Ok(message) = std::str::from_utf8(line) else {
            continue;
        };
        let before = rank(session.phase());
        let mut open: Vec<(Ticket, Outcome)> = Vec::new();
        for step in session.receive(&server, message) {
            match step {
                Step::Reply(reply) => written(&reply),
                Step::Ask(asked) => {
                    assert!(!seen.contains(&asked.ticket()), "a ticket is given once");
                    seen.push(asked.ticket());
                    open.push((asked.ticket(), outcome(asked.ask())));
                }
                Step::Cancelled(ticket) => {
                    assert!(seen.contains(&ticket), "only what was asked is cancelled");
                    open.retain(|(held, _)| *held != ticket);
                    let again = session.answer(&server, ticket, &Outcome::Failed);
                    assert_eq!(again.map_err(|error| error.kind()), Err("unasked"));
                }
            }
        }
        assert!(
            rank(session.phase()) >= before,
            "a session goes back no phase"
        );
        assert!(session.pending() <= limits.most_pending());
        // Half the lines leave their questions open for the next to cancel.
        if message.len() % 2 == 0 {
            continue;
        }
        for (ticket, outcome) in open {
            if let Ok(Some(told)) = session.progress(ticket, 1.0, None, None) {
                written(&told);
            }
            let reply = session.answer(&server, ticket, &outcome);
            match reply {
                Ok(Some(reply)) => written(&reply),
                Ok(None) => {
                    assert!(
                        session.revision().batches(),
                        "only a batch holds a reply back"
                    );
                }
                Err(error) => panic!("a fitting answer was refused: {}", error.kind()),
            }
            let again = session.answer(&server, ticket, &outcome);
            assert_eq!(again.map_err(|error| error.kind()), Err("unasked"));
        }
    }
});
