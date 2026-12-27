//! A program that serves on its own standard input and output, as a client
//! sees it: this test binary run again as that program, with pipes for its
//! streams.
//!
//! The harness writes lines of its own to the output before the program takes
//! it and after it is given back, so a client here goes by the lines that are
//! JSON.

#![cfg(unix)]

/// The example, whose `main` alone is not run here.
#[cfg(test)]
#[allow(
    dead_code,
    reason = "the example's `main` runs `serve` on a runtime, as the program here does"
)]
#[path = "../examples/weather.rs"]
mod weather;

#[cfg(test)]
mod process {
    use std::future::pending;
    use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
    use std::process::{Child, ChildStdin, ChildStdout, Command};
    use std::sync::{Arc, mpsc};
    use std::thread;
    use std::time::Duration;

    use lunarlight_mcp::{Ask, Content, Info, Limits, Outcome, Server, Tool, ToolResult};
    use lunarlight_mcp_tokio::{Caller, Ended, Serve};
    use lunarlight_testkit::Program;
    use rustix::process::{Pid, Signal, kill_process};
    use tokio::sync::Notify;

    use super::weather;

    /// Which program this binary is, where it is run as one.
    const PROGRAM: &str = "LUNARLIGHT_TEST_PROGRAM";

    /// How long a program is given to answer or to end.
    const LONG: Duration = Duration::from_secs(30);

    /// The programs, run by the tests below in a process of their own. The
    /// runtime is dropped before each returns, which waits for its threads.
    #[test]
    fn program() {
        let Some(program) = std::env::var_os(PROGRAM) else {
            return;
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let ended = match program.to_str() {
            Some("weather") => runtime.block_on(weather::serve()).unwrap(),
            Some("twice") => runtime.block_on(twice()),
            Some("patient") => runtime.block_on(patient()),
            _ => runtime.block_on(untidy()),
        };
        drop(runtime);
        writeln!(io::stdout(), "\nended by {ended:?}").unwrap();
    }

    /// A program that prints before it serves and while it answers, and starts
    /// another that prints and reads.
    async fn untidy() -> Ended {
        write!(io::stdout(), "printed before").unwrap();
        let server = Server::new(Info::new("untidy", "1"), Limits::new())
            .tool(Tool::new("print", r#"{"type":"object"}"#))
            .unwrap()
            .tool(Tool::new("fail", r#"{"type":"object"}"#))
            .unwrap();
        let print = |ask: Ask, _: Caller| async move {
            let fails = matches!(&ask, Ask::Tool { name, .. } if name == "fail");
            assert!(!fails, "asked to");
            writeln!(io::stdout(), "printed meanwhile").unwrap();
            let started = Command::new("sh")
                .args(["-c", "echo printed by another; cat"])
                .status();
            assert!(started.unwrap().success());
            Outcome::Tool(ToolResult::new(vec![Content::text("printed")]))
        };
        Serve::new(server).stdio(print).await.unwrap()
    }

    /// A program whose tool is never done, which waits an hour for it once the
    /// input ended and not at all once it is told to stop.
    async fn patient() -> Ended {
        let server = Server::new(Info::new("patient", "1"), Limits::new())
            .tool(Tool::new("wait", r#"{"type":"object"}"#))
            .unwrap();
        Serve::new(server)
            .end_grace(Duration::from_secs(3600))
            .stop_grace(Duration::ZERO)
            .stdio(|_: Ask, _: Caller| pending())
            .await
            .unwrap()
    }

    /// A program that serves on its streams a second time as it answers a
    /// call, and once more as the one that had them is done.
    async fn twice() -> Ended {
        let (asked, refused) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let server = Server::new(Info::new("twice", "1"), Limits::new())
            .tool(Tool::new("again", r#"{"type":"object"}"#))
            .unwrap();
        let first = Serve::new(server).stdio({
            let (asked, refused) = (Arc::clone(&asked), Arc::clone(&refused));
            move |_: Ask, _: Caller| {
                let (asked, refused) = (Arc::clone(&asked), Arc::clone(&refused));
                async move {
                    asked.notify_one();
                    refused.notified().await;
                    Outcome::Tool(ToolResult::new(vec![Content::text("refused")]))
                }
            }
        });
        let another = || {
            let server = Server::new(Info::new("another", "1"), Limits::new());
            Serve::new(server).stdio(|_: Ask, _: Caller| async { Outcome::Failed })
        };
        // The call is under way until the second was made, so the first has
        // the streams then however the threads are run.
        let second = async {
            asked.notified().await;
            let second = another().await;
            refused.notify_one();
            second
        };
        let (ended, second) = tokio::join!(first, second);
        assert_eq!(second.unwrap_err().kind(), "taken");
        let ended = ended.unwrap();
        assert_eq!(another().await.unwrap(), ended, "the input is at its end");
        ended
    }

    /// A program under way, and a client's ends of its streams.
    struct Running {
        child: Child,
        input: Option<ChildStdin>,
        output: BufReader<ChildStdout>,
    }

    impl Running {
        /// `program`, greeted.
        fn started(program: &str) -> Self {
            let mut running = Self::begun(program);
            running.say(concat!(
                r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"#,
                r#""protocolVersion":"2025-11-25","capabilities":{},"#,
                r#""clientInfo":{"name":"host","version":"1"}}}"#,
            ));
            assert!(running.reply().contains("2025-11-25"));
            running.say(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
            running
        }

        /// `program`, to which nothing was said yet.
        fn begun(program: &str) -> Self {
            let mut child = Program::new(std::env::current_exe().unwrap())
                .arguments(["--exact", "process::program", "--nocapture"])
                .variable(PROGRAM, program)
                .started()
                .unwrap();
            let input = child.stdin.take();
            let output = BufReader::new(child.stdout.take().unwrap());
            Self {
                child,
                input,
                output,
            }
        }

        fn say(&mut self, message: &str) {
            writeln!(self.input.as_mut().unwrap(), "{message}").unwrap();
        }

        /// The next message, past what the harness wrote.
        fn reply(&mut self) -> String {
            loop {
                let mut line = String::new();
                assert!(self.output.read_line(&mut line).unwrap() > 0, "it ended");
                if line.starts_with('{') {
                    return line;
                }
            }
        }

        /// What was written on the output and on the standard error until the
        /// program ended, which it does within [`LONG`]. One that does not is
        /// ended here.
        fn ended(mut self) -> (String, String) {
            let pid = Pid::from_child(&self.child);
            let mut errors = self.child.stderr.take().unwrap();
            let (done, over) = mpsc::channel::<()>();
            let guard = thread::spawn(move || {
                let late = over.recv_timeout(LONG).is_err();
                if late {
                    kill_process(pid, Signal::KILL).ok();
                }
                late
            });
            let mut output = String::new();
            self.output.read_to_string(&mut output).unwrap();
            let mut said = String::new();
            errors.read_to_string(&mut said).unwrap();
            done.send(()).ok();
            assert!(!guard.join().unwrap(), "it did not end: {said}");
            self.child.wait().unwrap();
            (output, said)
        }
    }

    #[test]
    fn what_a_program_prints_never_reaches_its_client() {
        let mut running = Running::started("untidy");
        running.say(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"print","arguments":{}}}"#,
        );
        running.say(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);
        let mut replies = [running.reply(), running.reply()];
        replies.sort_unstable();
        assert!(replies[0].contains("printed\""), "{replies:?}");
        assert!(replies[1].contains(r#""id":2"#), "{replies:?}");
        drop(running.input.take());
        let (output, said) = running.ended();
        assert!(output.contains("ended by Input"), "given back: {output}");
        assert!(!output.contains("printed"), "{output}");
        for printed in ["before", "meanwhile", "by another"] {
            assert!(said.contains(&format!("printed {printed}")), "{said}");
        }
    }

    #[test]
    fn what_went_wrong_is_noted_on_the_standard_error() {
        let mut running = Running::started("untidy");
        running.say(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"fail","arguments":{}}}"#,
        );
        assert!(running.reply().contains(r#""id":1"#));
        drop(running.input.take());
        let (_, said) = running.ended();
        assert!(said.contains("the tool `fail` panicked"), "{said}");
    }

    #[test]
    fn a_second_call_leaves_the_streams_with_the_first() {
        let mut running = Running::started("twice");
        running.say(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"again","arguments":{}}}"#,
        );
        assert!(running.reply().contains(r#""id":1"#));
        drop(running.input.take());
        let (output, said) = running.ended();
        assert!(output.contains("ended by Input"), "{output}{said}");
    }

    #[test]
    fn a_client_of_the_newest_revision_is_served_without_a_greeting() {
        let mut running = Running::begun("weather");
        let mut ask = |method: &str, params: &str| {
            running.say(&format!(
                concat!(
                    r#"{{"jsonrpc":"2.0","id":"{method}","method":"{method}","params":{{{params}"#,
                    r#""_meta":{{"io.modelcontextprotocol/protocolVersion":"2026-07-28","#,
                    r#""io.modelcontextprotocol/clientCapabilities":{{}}}}}}}}"#,
                ),
                method = method,
                params = params,
            ));
            running.reply()
        };
        let discovered = ask("server/discover", "");
        assert!(
            discovered.contains(r#""supportedVersions":["2026-07-28","#),
            "{discovered}"
        );
        let called = ask(
            "tools/call",
            r#""name":"forecast","arguments":{"city":"Ee"},"#,
        );
        for part in [
            r#""resultType":"complete""#,
            r#""text":"Rain.""#,
            r#""id":"tools/call""#,
        ] {
            assert!(called.contains(part), "{called}");
        }
        drop(running.input.take());
        let (output, _) = running.ended();
        assert!(output.contains("ended by Input"), "{output}");
    }

    #[test]
    fn a_program_that_is_told_to_stop_has_the_grace_of_a_stop() {
        for closes in [false, true] {
            let mut running = Running::started("patient");
            running
                .say(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"wait"}}"#);
            // The call is under way once what was asked after it is answered.
            running.say(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);
            assert!(running.reply().contains(r#""id":2"#));
            if closes {
                drop(running.input.take());
            }
            kill_process(Pid::from_child(&running.child), Signal::TERM).unwrap();
            let (output, said) = running.ended();
            assert!(output.contains("ended by "), "{output}");
            assert!(
                said.contains("requests stopped as the grace ended: 1"),
                "{said}"
            );
        }
    }

    #[test]
    fn a_signal_ends_a_program_whose_input_is_left_open() {
        let mut running = Running::started("weather");
        running.say(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"forecast","arguments":{"city":"Ee"}}}"#,
        );
        kill_process(Pid::from_child(&running.child), Signal::TERM).unwrap();
        let (output, _) = running.ended();
        assert!(output.contains("ended by Stopped"), "{output}");
    }
}
