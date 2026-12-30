//! The marked texts of a page behind a sign-in, shot by the whole command in
//! the browsers that are installed here: Chrome, and Firefox where there is
//! one.
//!
//! `.github/scripts/page.sh` serves the directory `LUNARLIGHT_PAGE_FILES`,
//! which the test writes its pages into, at `LUNARLIGHT_PAGE`. One of them is
//! shot with its markers and without, and the two pictures are the same: a
//! marker moves nothing, in a text that is read from the right too.

// The helpers of a test are test code, which clippy does not tell from
// other code outside a test's own body, so the crate says it is one.
#![cfg(test)]

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

#[path = "chrome/variable.rs"]
mod variable;

use lunarlight_shots::{FAILED, Host, Kind, SHOT, find, run};
use lunarlight_testkit::Scratch;
use lunarlight_textmark::mark;
use serde_json::{Value as Json, json};

use crate::variable::variable;

/// What the sign-in takes, which nothing but the browser is to be told.
const WORD: &str = "correct horse";

/// A page of `body`.
fn html(body: &str) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><style>body{{font:16px sans-serif;margin:40px}}\
         p,h1{{width:260px}}</style>{body}"
    )
}

/// The sign-in: its button works once the page heard the word being typed,
/// and the right word leads on, with a cookie that says so.
fn sign_in() -> String {
    html(&format!(
        "<form><input name=word type=password><button disabled>Go</button></form><script>\
         const [form, word, button] = ['form', 'input', 'button'].map((one) => document.querySelector(one));\
         word.addEventListener('input', () => setTimeout(() => {{ button.disabled = false; }}, 100));\
         form.addEventListener('submit', (event) => {{ event.preventDefault();\
         if (word.value === '{WORD}') {{ document.cookie = 'in=1; path=/';\
         setTimeout(() => {{ location.href = 'home.html?from=in'; }}, 200); }} }});</script>"
    ))
}

/// The page behind the sign-in, with each text as `told` tells it.
fn home(told: impl Fn(&str, &str) -> String) -> String {
    let [title, hint, gone, inner, framed, scrolled] = [
        ("home.title", "Welcome back"),
        ("home.search/hint", "Search"),
        ("home.gone", "Nobody sees this"),
        ("home.inner", "In a shadow"),
        ("home.framed", "In a frame"),
        ("home.scrolled", "Below what the frame shows"),
    ]
    .map(|(name, text)| told(text, name));
    html(&format!(
        "<h1 id=title>{title}</h1><input placeholder='{hint}'><p style='display:none'>{gone}</p>\
         <div id=open></div><div id=closed></div>\
         <iframe style='height:60px' srcdoc='<b>{framed}</b><p style=\"margin-top:200px\">{scrolled}'></iframe><script>\
         if (!document.cookie.includes('in=1')) document.body.textContent = 'signed out';\
         document.querySelector('#open').attachShadow({{mode:'open'}}).innerHTML='<b>{inner}</b>';\
         document.querySelector('#closed').attachShadow({{mode:'closed'}}).innerHTML='x';</script>"
    ))
}

/// Texts read from the right, some with a name read from the left in them,
/// each as `told` tells it.
fn right(told: impl Fn(&str, &str) -> String) -> String {
    let texts = [
        "\u{645}\u{631}\u{62D}\u{628}\u{627} \u{628}\u{643} \u{641}\u{64A} Acme 24 (\u{62C}\u{62F}\u{64A}\u{62F})",
        "\u{5E9}\u{5DC}\u{5D5}\u{5DD} Alice, \u{5D9}\u{5E9} \u{5DC}\u{5DA} 3 \u{5D4}\u{5D5}\u{5D3}\u{5E2}\u{5D5}\u{5EA} \u{5D7}\u{5D3}\u{5E9}\u{5D5}\u{5EA}",
        "Hello \u{645}\u{631}\u{62D}\u{628}\u{627}, 12 new messages!",
    ];
    let told = |text: &&str| told(text, "a.text");
    let all: Vec<String> = texts.iter().map(told).collect();
    let paragraphs = |dir: &str| {
        let each = all.iter().map(|text| format!("<p dir={dir}>{text}</p>"));
        each.collect::<String>()
    };
    html(&["auto", "rtl", "ltr"].map(paragraphs).concat())
}

/// A text with its name around it.
fn marked(text: &str, name: &str) -> String {
    mark(text, name).unwrap()
}

/// A text as it is.
fn plain(text: &str, _: &str) -> String {
    text.to_owned()
}

/// Where the pages of `kind` are served, each written there: every browser
/// has its own, so that both are tried at once.
fn served(kind: Kind) -> String {
    let [files, base] = ["LUNARLIGHT_PAGE_FILES", "LUNARLIGHT_PAGE"].map(|name| {
        let named = variable(name).unwrap_or_else(|| panic!("page.sh names {name}"));
        named.into_string().unwrap()
    });
    let own = Path::new(&files).join(kind.name());
    std::fs::create_dir_all(&own).unwrap();
    // The same server by its other name, which is another origin.
    let other = base.replace("127.0.0.1", "localhost");
    let away = format!(
        "<script>addEventListener('load', () => setTimeout(() => {{\
         location.href = '{other}{}/in.html'; }}));</script>",
        kind.name()
    );
    // One that goes on before it is loaded.
    let moved = "<script>location.href = 'in.html';</script><img src=in.html>";
    for (name, page) in [
        ("in.html", sign_in()),
        ("away.html", html(&away)),
        ("moved.html", html(moved)),
        ("home.html", home(marked)),
        ("right.html", right(marked)),
        ("plain.html", right(plain)),
    ] {
        std::fs::write(own.join(name), page).unwrap();
    }
    format!("{base}{}", kind.name())
}

/// The command run in the browser `program` is, with `more` arguments and the
/// steps `listed`, into the directory `out`: its code and its manifest, neither
/// of which nor anything it says holds the word that is filled in.
fn ran(program: (Kind, &Path), out: &Path, listed: &Json, more: &[&str]) -> (u8, Json) {
    let (kind, program) = program;
    std::fs::create_dir_all(out).unwrap();
    let steps = out.join("in.json");
    std::fs::write(&steps, listed.to_string()).unwrap();
    let mut arguments = vec!["--browser".to_owned(), kind.name().to_owned()];
    for (option, path) in [("--out", out), ("--binary", program), ("--steps", &steps)] {
        arguments.extend([option.to_owned(), path.to_str().unwrap().to_owned()]);
    }
    arguments.extend(more.iter().map(|one| (*one).to_owned()));
    let host = Host {
        path: &variable("PATH").unwrap_or_default(),
        applications: &[],
        temp: out.parent().unwrap(),
        variable: &|name| (name == "APP_WORD").then(|| WORD.to_owned()),
    };
    let (mut said, mut wrong) = (Vec::new(), Vec::new());
    let code = run(&arguments, host, &mut said, &mut wrong);
    let [said, wrong] = [said, wrong].map(|told| String::from_utf8(told).unwrap());
    let manifest = std::fs::read_to_string(out.join("manifest.json"))
        .unwrap_or_else(|why| panic!("{}: {why}: {said}{wrong}", kind.name()));
    for told in [&said, &wrong, &manifest] {
        assert!(!told.contains(WORD), "{told}");
    }
    (code, serde_json::from_str(&manifest).unwrap())
}

/// The page behind the sign-in and the page read from the right, as `kind`
/// shoots them; nothing where this machine has no such browser and is no
/// CI's.
fn tried(kind: Kind, named: &str) {
    let found = variable(named)
        .map(PathBuf::from)
        .or_else(|| find(kind, &variable("PATH").unwrap_or_default()));
    let Some(program) = found else {
        assert!(
            variable("CI").is_none(),
            "no {} is on the PATH, and CI skips none",
            kind.name()
        );
        // Written past the harness, which keeps what a test prints.
        let said = format!(
            "SKIPPED {}: none is on the PATH; {named} names one\n",
            kind.name()
        );
        io::stderr().write_all(said.as_bytes()).unwrap();
        return;
    };
    let scratch = Scratch::new(&format!("shots-texts-{}", kind.name())).unwrap();
    let base = served(kind);
    let program = (kind, program.as_path());

    // A page that leads to another origin is not told the word, though the
    // field it is for is there.
    let listed = json!([
        { "go": format!("{base}/away.html") },
        { "fill": "input[name=word]", "with": "APP_WORD" },
        { "wait": "#title" },
    ]);
    let page = format!("{base}/home.html");
    let away = scratch.path().join("away");
    // It is asked until its time is over, which a browser's first start is in.
    let (code, manifest) = ran(program, &away, &listed, &["--within", "20000", &page]);
    assert_eq!(code, FAILED);
    assert_eq!(
        manifest["unprepared"],
        json!({ "step": 1, "reason": "elsewhere" }),
        "{manifest:#}"
    );

    let listed = json!([
        { "go": format!("{base}/moved.html") },
        { "fill": "input[name=word]", "with": "APP_WORD" },
        { "click": "button" },
        { "at": format!("{base}/home.html") },
        { "wait": "#title" },
    ]);
    let out = scratch.path().join("out");
    let pages = ["home", "right", "plain"].map(|name| format!("{base}/{name}.html"));
    let more = [
        "--texts",
        "30",
        "--viewport",
        "600x700",
        &pages[0],
        &pages[1],
        &pages[2],
    ];
    let (code, manifest) = ran(program, &out, &listed, &more);
    assert_eq!(code, SHOT, "{manifest:#}");
    let page = &manifest["pages"][0];
    let texts = page["texts"].as_array().unwrap();
    let told = |text: &Json| {
        let shown = text["file"].is_string();
        (
            text["name"].clone(),
            text["place"].clone(),
            shown,
            text["whole"].clone(),
        )
    };
    let all: Vec<_> = texts.iter().map(told).collect();
    let text = |name: &str, place: &str, shown| (json!(name), json!(place), shown, json!(true));
    assert_eq!(
        all,
        [
            text("home.title", "text", true),
            text("home.search/hint", "placeholder", true),
            text("home.gone", "text", false),
            text("home.inner", "text", true),
            text("home.framed", "text", true),
            text("home.scrolled", "text", false),
        ],
        "{}: {page:#}",
        kind.name()
    );
    assert_eq!(texts[2]["skipped"], "hidden");
    assert_eq!(
        page["passed_over"],
        json!({ "frames": 0, "closed_roots": 1, "unreadable": 0 })
    );

    let picture = |name: &str| {
        let mut bytes = Vec::new();
        let mut file = std::fs::File::open(out.join(name)).unwrap();
        io::copy(&mut file, &mut bytes).unwrap();
        bytes
    };
    assert_eq!(manifest["pages"][1]["texts"].as_array().unwrap().len(), 9);
    assert!(
        picture("page-1.png") == picture("page-2.png"),
        "{}: a page looks another with its markers than without",
        kind.name()
    );
    // Each picture is of its own part of the page, with a box of its own.
    let [title, hint] = ["page-0-text-0.png", "page-0-text-1.png"].map(picture);
    assert_ne!(title, hint);
}

#[test]
#[ignore = "it needs Chrome, and the directory page.sh serves"]
fn the_texts_behind_a_sign_in_are_shot_in_chrome() {
    tried(Kind::Chrome, "LUNARLIGHT_CHROME");
}

#[test]
#[ignore = "it needs Firefox, and the directory page.sh serves"]
fn the_texts_behind_a_sign_in_are_shot_in_firefox() {
    tried(Kind::Firefox, "LUNARLIGHT_FIREFOX");
}
