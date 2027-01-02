use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_browser::{ACT, CLOSE, FIND, Frame, HIGHLIGHT, Plan, Step};
use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Received, SocketError};
use lunarlight_testkit::{Program, Scratch, ScriptedWebSocket, ScriptedWebSockets};
use serde_json::{Value as Json, json};

use super::*;

/// The eight bytes every PNG begins with, in base64.
const PNG: &str = "iVBORw0KGgo=";

/// A clock that only a socket's waits move.
#[derive(Clone)]
struct Waited(Arc<Mutex<Timestamp>>);

impl Clock for Waited {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

/// A browser that speaks the `DevTools` Protocol well enough for a run, but
/// for what a test asks of it.
struct Browser {
    clock: Waited,
    /// What is received next, in turn.
    receives: VecDeque<Result<Received, UnansweredKind>>,
    /// The methods of the commands sent, in their order.
    sent: Vec<String>,
    /// The method whose command cannot be sent.
    unsendable: Option<&'static str>,
    /// The code it was closed with.
    closed: Option<u16>,
}

impl Browser {
    fn new() -> Self {
        Self {
            clock: Waited(Arc::new(Mutex::new(Timestamp::UNIX_EPOCH))),
            receives: VecDeque::new(),
            sent: Vec::new(),
            unsendable: None,
            closed: None,
        }
    }

    /// The reply to the command `sent`, none where the page is the slow
    /// one, which never loads.
    fn result(sent: &Json) -> Option<Json> {
        let measure = r#"{"width":10,"height":20,"elements":[["hero",0,0,5,5],["gone",0,0,0,1]]}"#;
        Some(match sent["method"].as_str().unwrap() {
            "Target.createTarget" => json!({ "targetId": "T" }),
            "Target.attachToTarget" => json!({ "sessionId": "S" }),
            "Page.navigate" if sent["params"]["url"] == "https://slow.example/" => return None,
            "Page.navigate" => json!({ "frameId": "F" }),
            "Page.createIsolatedWorld" => json!({ "executionContextId": 1 }),
            "Runtime.callFunctionOn" => {
                let script = sent["params"]["functionDeclaration"].as_str().unwrap();
                let said = match script {
                    FIND => found(),
                    HIGHLIGHT | ACT => "done".to_owned(),
                    _ => measure.to_owned(),
                };
                json!({ "result": { "type": "string", "value": said } })
            }
            "DOMSnapshot.captureSnapshot" => json!({ "strings": [], "documents": [] }),
            "Page.captureScreenshot" => json!({ "data": PNG }),
            _ => json!({}),
        })
    }
}

/// What a page with a text that is seen and one that is not answers with.
fn found() -> String {
    let marker = |name: &str| {
        let both = lunarlight_textmark::mark("", name).unwrap();
        both[..both.rfind('\u{200C}').unwrap()].to_owned()
    };
    let texts = json!([
        [marker("../a b"), "title", 1, 2, 3, 4, true, true],
        [marker("menu"), "text", 0, 0, 0, 0, false, false],
        ["", "text", 0, 0, 1, 1, true, true],
    ]);
    json!({ "texts": texts, "frames": 1 }).to_string()
}

fn broken(kind: UnansweredKind) -> SocketError {
    SocketError::new(kind, &SecretText::plain("ws://127.0.0.1:9222/"), "gone")
}

impl Socket for Browser {
    fn send(&mut self, frame: Frame) -> Result<(), SocketError> {
        let sent: Json = serde_json::from_str(frame.as_str()).unwrap();
        let method = sent["method"].as_str().unwrap();
        if self.unsendable == Some(method) {
            return Err(broken(UnansweredKind::Broken));
        }
        self.sent.push(method.to_owned());
        if let Some(result) = Self::result(&sent) {
            let reply = json!({ "id": sent["id"], "result": result });
            self.receives
                .push_back(Ok(Received::Text(reply.to_string())));
        }
        Ok(())
    }

    fn receive(&mut self, wait: Duration) -> Result<Option<Received>, SocketError> {
        if let Some(received) = self.receives.pop_front() {
            return received.map(Some).map_err(broken);
        }
        let mut now = self.clock.0.lock().unwrap();
        *now = now.checked_add(wait).unwrap();
        Ok(None)
    }

    fn close(&mut self, code: u16) {
        self.closed = Some(code);
    }
}

/// The files a run wrote, by name, and the name that cannot be written.
#[derive(Default)]
struct Kept {
    written: BTreeMap<String, Vec<u8>>,
    unwritable: Option<&'static str>,
}

impl Files for Kept {
    fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        if self.unwritable == Some(name) {
            return Err(io::Error::other("the disk is full"));
        }
        self.written.insert(name.to_owned(), bytes.to_vec());
        Ok(())
    }
}

/// A run of `urls` over `browser` into `files`: its code, and what it
/// wrote to its output and of what went wrong.
fn shot(browser: &mut Browser, files: &mut Kept, urls: &[&str]) -> (u8, String, String) {
    shot_by(browser, files, Plan::new(urls).unwrap())
}

/// The same, of `plan`.
fn shot_by(browser: &mut Browser, files: &mut Kept, plan: Plan) -> (u8, String, String) {
    let shots = Shots::new(plan, Protocol::Cdp);
    let clock = browser.clock.clone();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = shoot(
        shots,
        Protocol::Cdp,
        browser,
        &clock,
        files,
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

const URLS: [&str; 2] = ["https://a.example/x?token=t-1", "https://b.example/"];

#[test]
fn every_page_is_written_whole_and_by_its_elements_with_a_manifest() {
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    // A ping and bytes say nothing to a run.
    browser.receives.push_back(Ok(Received::Heard));
    browser.receives.push_back(Ok(Received::Binary(vec![1])));
    let (code, out, err) = shot(&mut browser, &mut files, &URLS);
    assert_eq!((code, err.as_str()), (SHOT, ""));
    assert_eq!(
        out,
        "shot 0 https://a.example/x\nshot 1 https://b.example/\n"
    );
    assert_eq!(browser.closed, Some(CLOSE));
    assert_eq!(browser.clock.now(), Timestamp::UNIX_EPOCH);
    let names: Vec<&str> = files.written.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "manifest.json",
            "page-0-0-hero.png",
            "page-0.png",
            "page-1-0-hero.png",
            "page-1.png"
        ]
    );
    let png = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    assert_eq!(files.written["page-0.png"], png);
    assert_eq!(files.written["page-1-0-hero.png"], png);
    let manifest = String::from_utf8(files.written["manifest.json"].clone()).unwrap();
    // A member to a line, and a line end at the end.
    assert!(manifest.contains("\n  \"protocol\": \"cdp\""), "{manifest}");
    assert!(manifest.ends_with("}\n"), "{manifest}");
    assert!(!manifest.contains("t-1"));
    let page = |index: usize, url: &str| {
        json!({
            "index": index,
            "url": url,
            "width": 10,
            "height": 20,
            "truncated": false,
            "file": format!("page-{index}.png"),
            "elements": [
                {
                    "name": "hero",
                    "rect": { "x": 0, "y": 0, "width": 5, "height": 5 },
                    "file": format!("page-{index}-0-hero.png"),
                },
                {
                    "name": "gone",
                    "rect": { "x": 0, "y": 0, "width": 0, "height": 1 },
                    "skipped": "zero_size",
                },
            ],
        })
    };
    assert_eq!(
        serde_json::from_str::<Json>(&manifest).unwrap(),
        json!({
            "protocol": "cdp",
            "pages": [page(0, "https://a.example/x"), page(1, "https://b.example/")],
            "failed": [],
        })
    );
}

#[test]
fn a_page_that_is_not_shot_is_said_and_noted_and_the_run_fails() {
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    let urls = ["https://slow.example/", "https://b.example/"];
    let (code, out, err) = shot(&mut browser, &mut files, &urls);
    assert_eq!((code, err.as_str()), (FAILED, ""));
    assert_eq!(
        out,
        "failed 0 https://slow.example/: the page was not shot within its time\nshot 1 https://b.example/\n"
    );
    assert_eq!(browser.clock.now().as_millisecond(), 30_000);
    let manifest: Json = serde_json::from_slice(&files.written["manifest.json"]).unwrap();
    assert_eq!(
        manifest["failed"],
        json!([{ "index": 0, "url": "https://slow.example/", "reason": "timed_out" }])
    );
    assert_eq!(manifest["pages"][0]["index"], 1);
    assert!(files.written.contains_key("page-1.png"));
    assert!(!files.written.contains_key("page-0.png"));
}

#[test]
fn a_browser_that_is_lost_ends_the_run_and_is_said() {
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    browser.unsendable = Some("Page.navigate");
    let (code, out, err) = shot(&mut browser, &mut files, &URLS);
    assert_eq!(code, FAILED);
    assert!(
        err.starts_with("lunarlight-shots: the browser was lost: "),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1);
    assert_eq!(
        out,
        "failed 0 https://a.example/x: the connection to the browser ended\nfailed 1 https://b.example/: the connection to the browser ended\n"
    );
    assert_eq!(browser.closed, Some(CLOSE));
    assert_eq!(files.written.len(), 1);

    let (mut browser, mut files) = (Browser::new(), Kept::default());
    browser.receives.push_back(Err(UnansweredKind::Broken));
    let (code, out, err) = shot(&mut browser, &mut files, &URLS[..1]);
    assert_eq!(code, FAILED);
    assert!(
        err.starts_with("lunarlight-shots: the browser was lost: "),
        "{err}"
    );
    assert_eq!(out.lines().count(), 1);

    // A browser that closes the socket is not lost to an error, and the
    // pages left still fail.
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    browser.receives.push_back(Ok(Received::Closed(Some(1001))));
    let (code, out, err) = shot(&mut browser, &mut files, &URLS[..1]);
    assert_eq!((code, err.as_str()), (FAILED, ""));
    assert_eq!(
        out,
        "failed 0 https://a.example/x: the connection to the browser ended\n"
    );
}

#[test]
fn a_file_that_cannot_be_written_fails_the_run_and_the_manifest_is_still_written() {
    for (unwritable, noted) in [
        ("page-0.png", 1),
        ("page-0-0-hero.png", 1),
        ("manifest.json", 2),
    ] {
        let (mut browser, mut files) = (Browser::new(), Kept::default());
        files.unwritable = Some(unwritable);
        let (code, out, err) = shot(&mut browser, &mut files, &URLS);
        assert_eq!(code, FAILED, "{unwritable}");
        assert_eq!(
            err,
            "lunarlight-shots: a file could not be written: the disk is full\n"
        );
        assert_eq!(out.lines().count(), noted, "{unwritable}");
        assert_eq!(
            files.written.contains_key("manifest.json"),
            unwritable != "manifest.json"
        );
    }
}

/// What a call of the command with `arguments` answers, and what it
/// wrote and said went wrong, with nothing on its PATH, its profiles
/// under `temp` and the sockets `sockets` makes, which are asked all they
/// were scripted for and no more.
fn ran_over(
    arguments: &[&str],
    temp: &Path,
    sockets: impl FnOnce(Policy) -> Result<ScriptedWebSockets, String>,
) -> (u8, String, String) {
    let owned: Vec<String> = arguments
        .iter()
        .map(|argument| (*argument).to_owned())
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let host = Host {
        path: OsStr::new(""),
        applications: &[],
        temp,
        variable: &|name| (name == "APP_WORD").then(|| "hunter2".to_owned()),
    };
    let mut made = None;
    let code = run_over(&owned, host, &mut out, &mut err, |policy| {
        sockets(policy).map(|scripted| {
            let scripted = Arc::new(scripted);
            made = Some(Arc::clone(&scripted));
            scripted
        })
    });
    if let Some(scripted) = made {
        assert_eq!(scripted.finish(), Ok(()));
    }
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// What a call of the command with `arguments` answers, and says went
/// wrong, where it never comes to open a socket.
fn ran(arguments: &[&str], temp: &Path) -> (u8, String) {
    let (code, out, err) = ran_over(arguments, temp, |_| Err("sockets were made".to_owned()));
    assert_eq!(out, "");
    assert!(!err.contains("sockets were made"), "{err}");
    (code, err)
}

#[test]
fn a_browser_the_path_does_not_hold_is_started_as_its_app() {
    let scratch = Scratch::new("shots-app").unwrap();
    let applications = [scratch.path().join("Applications")];
    // A program whose shell is none, so that it is found and fails to start.
    let program = applications[0].join(Kind::Chrome.bundle());
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    Program::written(&program, "#!/no/such/shell\n").unwrap();
    let out = scratch.path().join("out");
    let arguments = ["--out".to_owned(), out.to_str().unwrap().to_owned()];
    let arguments = [&arguments[..], &["https://a.example/".to_owned()]].concat();
    let host = Host {
        path: OsStr::new(""),
        applications: &applications,
        temp: scratch.path(),
        variable: &|_| None,
    };
    let (mut said, mut err) = (Vec::new(), Vec::new());
    let code = run(&arguments, host, &mut said, &mut err);
    let err = String::from_utf8(err).unwrap();
    assert_eq!(code, UNBEGUN);
    assert!(
        err.starts_with("lunarlight-shots: the browser could not be started: "),
        "{err}"
    );
}

#[test]
fn a_command_that_cannot_begin_says_why() {
    let scratch = Scratch::new("shots-unbegun").unwrap();
    let temp = scratch.path();
    let (code, err) = ran(&["https://a.example/"], temp);
    assert_eq!(code, UNBEGUN);
    assert_eq!(
        err,
        format!("lunarlight-shots: --out names no directory\n\n{USAGE}\n")
    );

    let out = temp.join("out");
    let out = out.to_str().unwrap();
    let (code, err) = ran(&["--out", out, "https://a.example/"], temp);
    assert_eq!(code, UNBEGUN);
    assert_eq!(
        err,
        "lunarlight-shots: no chrome is on the PATH or among the applications: name its program with --binary\n"
    );
    assert!(Path::new(out).is_dir());

    let missing = format!("{out}/no-such-browser");
    let arguments = ["--out", out, "--binary", &missing, "https://a.example/"];
    let (code, err) = ran(&arguments, temp);
    assert_eq!(code, UNBEGUN);
    assert!(
        err.starts_with("lunarlight-shots: the browser could not be started: "),
        "{err}"
    );

    let under = format!("{out}/file/under");
    std::fs::write(format!("{out}/file"), "").unwrap();
    let (code, err) = ran(&["--out", &under, "https://a.example/"], temp);
    assert_eq!(code, UNBEGUN);
    assert!(
        err.starts_with("lunarlight-shots: the output directory cannot be made: "),
        "{err}"
    );

    // Sockets that cannot be made are said, and nothing is shot.
    let endpoint = "ws://127.0.0.1:9222/devtools/browser/guid-1";
    let arguments = ["--out", out, "--endpoint", endpoint, "https://a.example/"];
    let (code, wrote, err) = ran_over(&arguments, temp, |_| {
        Err("the policy cannot be kept".to_owned())
    });
    assert_eq!(code, UNBEGUN);
    assert_eq!(
        (wrote.as_str(), err.as_str()),
        ("", "lunarlight-shots: the policy cannot be kept\n")
    );

    // A socket that does not open is said too.
    let (code, wrote, err) = ran_over(&arguments, temp, |_| {
        Ok(ScriptedWebSockets::default().unreached(endpoint))
    });
    assert_eq!((code, wrote.as_str()), (UNBEGUN, ""));
    assert!(err.starts_with("lunarlight-shots: "), "{err}");
    assert!(err.len() > "lunarlight-shots: \n".len(), "{err}");
}

#[test]
fn a_command_runs_over_the_socket_to_the_endpoint_it_is_given() {
    let scratch = Scratch::new("shots-over").unwrap();
    let out = scratch.path().join("out");
    let endpoint = "ws://127.0.0.1:9222/devtools/browser/guid-1";
    let arguments = [
        "--out",
        out.to_str().unwrap(),
        "--endpoint",
        endpoint,
        "https://a.example/",
    ];
    let create = r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#;
    let (code, wrote, err) = ran_over(&arguments, scratch.path(), |policy| {
        let listed = policy
            .hosts
            .as_ref()
            .map(|hosts| hosts.iter().collect::<Vec<_>>());
        assert_eq!(listed, Some(vec!["127.0.0.1"]));
        let socket = ScriptedWebSocket::default()
            .expects(create)
            .receives(Received::Closed(None));
        Ok(ScriptedWebSockets::default().opening(endpoint, socket))
    });
    assert_eq!((code, err.as_str()), (FAILED, ""));
    assert_eq!(
        wrote,
        "failed 0 https://a.example/: the connection to the browser ended\n"
    );
    let manifest = std::fs::read_to_string(out.join(MANIFEST)).unwrap();
    assert!(manifest.contains("\"reason\": \"closed\""), "{manifest}");
}

#[cfg(unix)]
#[test]
fn a_command_starts_its_browser_and_takes_it_away_when_the_run_is_over() {
    let (home, program) = launch::tests::fake("shots-through", &launch::tests::listening());
    let (out, temp) = (home.path().join("out"), home.path().join("temp"));
    std::fs::create_dir_all(&temp).unwrap();
    let arguments = [
        "--out",
        out.to_str().unwrap(),
        "--binary",
        program.to_str().unwrap(),
        "https://a.example/",
    ];
    let create = r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#;
    let (code, wrote, err) = ran_over(&arguments, &temp, |_| {
        let socket = ScriptedWebSocket::default()
            .expects(create)
            .receives(Received::Closed(None));
        let endpoint = "ws://127.0.0.1:41327/devtools/browser/guid-1";
        Ok(ScriptedWebSockets::default().opening(endpoint, socket))
    });
    assert_eq!((code, err.as_str()), (FAILED, ""));
    assert_eq!(
        wrote,
        "failed 0 https://a.example/: the connection to the browser ended\n"
    );
    let left = temp.read_dir().unwrap().count();
    assert_eq!(left, 0, "the browser's profile was left behind");
}

#[test]
fn each_marked_text_is_written_by_its_number_and_named_in_the_manifest_alone() {
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    let plan = Plan::new(["https://a.example/"]).unwrap().texts(5).unwrap();
    let (code, _, err) = shot_by(&mut browser, &mut files, plan);
    assert_eq!((code, err.as_str()), (SHOT, ""));
    let names: Vec<_> = files.written.keys().map(String::as_str).collect();
    let all = [
        "manifest.json",
        "page-0-0-hero.png",
        "page-0-text-0.png",
        "page-0.png",
    ];
    assert_eq!(names, all);
    let manifest: Json = serde_json::from_slice(&files.written["manifest.json"]).unwrap();
    let page = &manifest["pages"][0];
    assert_eq!(
        page["texts"],
        json!([
            {
                "name": "../a b", "place": "title", "whole": true, "file": "page-0-text-0.png",
                "rect": { "x": 1, "y": 2, "width": 3, "height": 4 },
                "around": { "x": 0, "y": 0, "width": 9, "height": 11 },
            },
            {
                "name": "menu", "place": "text", "whole": false, "skipped": "hidden",
                "rect": { "x": 0, "y": 0, "width": 0, "height": 0 },
                "around": { "x": 0, "y": 0, "width": 0, "height": 0 },
            },
        ])
    );
    assert_eq!(
        page["passed_over"],
        json!({ "frames": 1, "closed_roots": 0, "unreadable": 1 })
    );
    assert_eq!(manifest["unprepared"], Json::Null);
}

#[test]
fn a_text_that_cannot_be_written_is_said() {
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    files.unwritable = Some("page-0-text-0.png");
    let plan = Plan::new(["https://a.example/"]).unwrap().texts(5).unwrap();
    let (code, _, err) = shot_by(&mut browser, &mut files, plan);
    let said = "lunarlight-shots: a file could not be written: the disk is full\n";
    assert_eq!((code, err.as_str()), (FAILED, said));
}

#[test]
fn a_step_that_is_not_carried_out_is_said_and_noted() {
    let (mut browser, mut files) = (Browser::new(), Kept::default());
    let steps = vec![Step::go("https://slow.example/").unwrap()];
    let plan = Plan::new(["https://a.example/?token=t-1"]).unwrap();
    let plan = plan.prepared_by(steps).unwrap();
    let (code, out, err) = shot_by(&mut browser, &mut files, plan);
    assert_eq!((code, err.as_str()), (FAILED, ""));
    assert_eq!(
        out,
        "step 0 was not carried out: the page was not shot within its time\n\
         failed 0 https://a.example/: a step before the pages was not carried out\n"
    );
    let manifest: Json = serde_json::from_slice(&files.written["manifest.json"]).unwrap();
    assert_eq!(
        manifest["unprepared"],
        json!({ "step": 0, "reason": "timed_out" })
    );
}

#[test]
fn the_steps_are_read_from_their_file_before_any_browser_is_started() {
    let scratch = Scratch::new("shots-steps").unwrap();
    let (out, file) = (scratch.path().join("out"), scratch.path().join("in.json"));
    let arguments = [
        "--out",
        out.to_str().unwrap(),
        "--endpoint",
        "ws://127.0.0.1:9222/devtools/browser/guid-1",
        "--steps",
        file.to_str().unwrap(),
        "https://a.example/",
    ];
    let (code, err) = ran(&arguments, scratch.path());
    assert_eq!(code, UNBEGUN);
    assert!(
        err.starts_with("lunarlight-shots: the steps cannot be read: "),
        "{err}"
    );

    let go = r#"{"go":"https://a.example/in"}"#;
    let filled = |name: &str| format!(r##"{{"fill":"#w","with":"{name}"}}"##);
    for (steps, said) in [
        (
            format!("[{go},{}]", filled("APP_MAIL")),
            "step 1 is filled with the variable APP_MAIL, which is not set",
        ),
        (
            format!("[{go},{}]", filled("APP_WORD")),
            "the steps do not begin by going somewhere and end by waiting",
        ),
    ] {
        std::fs::write(&file, steps).unwrap();
        let (code, err) = ran(&arguments, scratch.path());
        assert_eq!(
            (code, err),
            (UNBEGUN, format!("lunarlight-shots: {said}\n"))
        );
    }

    // Steps that are read are carried out first.
    std::fs::write(
        &file,
        format!(r#"[{go},{},{{"wait":"h1"}}]"#, filled("APP_WORD")),
    )
    .unwrap();
    let (code, wrote, err) = ran_over(&arguments, scratch.path(), |_| {
        let create = r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#;
        let socket = ScriptedWebSocket::default()
            .expects(create)
            .receives(Received::Closed(None));
        Ok(ScriptedWebSockets::default().opening(arguments[3], socket))
    });
    assert_eq!((code, err.as_str()), (FAILED, ""));
    assert_eq!(
        wrote,
        "failed 0 https://a.example/: the connection to the browser ended\n"
    );
}

#[test]
fn what_a_run_takes_from_its_process_shows_no_variable() {
    let host = Host {
        path: OsStr::new("/bin"),
        applications: &[PathBuf::from("/Applications")],
        temp: Path::new("/tmp"),
        variable: &|_| None,
    };
    assert_eq!(
        format!("{host:?}"),
        r#"Host { path: "/bin", applications: ["/Applications"], temp: "/tmp", .. }"#
    );
}
