use super::*;

/// The parts of a small app: a module, its glue, a snippet, a stylesheet with
/// a picture, and a file that keeps its name.
fn parts() -> Parts {
    let bytes = |text: &str| text.as_bytes().to_vec();
    Parts {
        name: "notes".to_owned(),
        under: String::new(),
        module: b"\0asm\x01\0\0\0".to_vec(),
        glue: concat!(
            "import * as a from './snippets/x-1/inline0.js';\n",
            "imports['./snippets/x-1/inline0.js'] = a;\n",
            "new URL('notes_bg.wasm', import.meta.url);\n",
        )
        .to_owned(),
        snippets: BTreeMap::from([("snippets/x-1/inline0.js".to_owned(), bytes("export {};"))]),
        page: concat!(
            "<link rel=\"stylesheet\" href=\"/style.css\">",
            "<link rel=\"preload\" as=\"fetch\" href=\"/notes_bg.wasm\">",
            "<script type=\"module\" src=\"/notes.js\"></script>",
        )
        .to_owned(),
        hashed: BTreeMap::from([
            ("/a.png".to_owned(), bytes("png")),
            (
                "/style.css".to_owned(),
                bytes("p { background: url(\"/a.png\") }"),
            ),
        ]),
        named: BTreeMap::from([("/robots.txt".to_owned(), bytes("User-agent: *"))]),
    }
}

fn text(made: &Assembled, name: &str) -> String {
    let bytes = made.files().get(name);
    String::from_utf8(bytes.unwrap().clone()).unwrap()
}

/// The one file of `made` whose name begins with `start` and ends in `end`.
fn named(made: &Assembled, start: &str, end: &str) -> String {
    let mut names = made
        .files()
        .keys()
        .filter(|name| name.starts_with(start) && name.ends_with(end));
    let name = names.next().unwrap().clone();
    assert_eq!(names.next(), None, "{start}…{end}");
    name
}

fn refused(change: impl FnOnce(&mut Parts)) -> (Step, String) {
    let mut parts = parts();
    change(&mut parts);
    let failed = assemble(&parts).unwrap_err();
    (failed.step(), failed.why().to_owned())
}

#[test]
fn each_file_is_named_by_its_hash_and_each_name_is_written_where_it_stands() {
    let made = assemble(&parts()).unwrap();
    let of = |text: &[u8]| Digest::of(text).hex()[..16].to_owned();
    let module = format!("notes_bg-{}.wasm", of(&parts().module));
    assert_eq!(made.module(), module);
    let snippet = format!("inline0-{}.js", of(b"export {};"));
    let glue = named(&made, "notes_glue-", ".js");
    let script = text(&made, &glue);
    assert_eq!(glue, format!("notes_glue-{}.js", of(script.as_bytes())));
    let start = named(&made, "notes-", ".js");
    let starts = text(&made, &start);
    assert_eq!(start, format!("notes-{}.js", of(starts.as_bytes())));
    assert_eq!(
        starts,
        format!("import start from './{glue}';\nexport * from './{glue}';\n\nawait start();\n")
    );
    // The module knows its import by the name it was bound with.
    assert_eq!(
        script,
        format!(
            "import * as a from './{snippet}';\nimports['./snippets/x-1/inline0.js'] = a;\nnew URL('{module}', import.meta.url);\n"
        )
    );
    let picture = format!("a-{}.png", of(b"png"));
    let sheet = named(&made, "style-", ".css");
    assert_eq!(
        text(&made, &sheet),
        format!("p {{ background: url(\"/{picture}\") }}")
    );
    let page = text(&made, "index.html");
    for name in [&sheet, &module, &start] {
        assert!(page.contains(&format!("\"/{name}\"")), "{name}\n{page}");
    }
    let kept = made.files().get("robots.txt").map(Vec::as_slice);
    assert_eq!(kept, Some(&b"User-agent: *"[..]));
    let list = List::read(&text(&made, LIST)).unwrap();
    assert_eq!(&list, made.list());
    assert_eq!(assemble(&parts()), Ok(made));
}

/// `list` with nothing said of what each file is packed in: how small a text
/// packs is its packer's, and no part of what a build and a server agree on.
fn unpacked(list: &mut serde_json::Value) {
    list["page"].as_object_mut().unwrap().remove("packed");
    for file in list["files"].as_array_mut().unwrap() {
        file["content"].as_object_mut().unwrap().remove("packed");
    }
}

#[test]
fn the_list_is_the_one_a_server_s_vector_reads() {
    let vector = include_str!("../../../../vectors/spa/list/a-build-of-a-crate.json");
    let vector: serde_json::Value = serde_json::from_str(vector).unwrap();
    let made = assemble(&parts()).unwrap();
    let mut written: serde_json::Value = serde_json::from_str(&made.list().write()).unwrap();
    unpacked(&mut written);
    assert_eq!(written, vector["input"]["list"]);
    for (name, content) in vector["input"]["files"].as_object().unwrap() {
        assert_eq!(content.as_str(), Some(text(&made, name).as_str()), "{name}");
    }
}

#[test]
fn a_file_that_packs_smaller_is_written_packed_and_listed_so() {
    let mut parts = parts();
    parts.module.extend(std::iter::repeat_n(7, 4000));
    let made = assemble(&parts).unwrap();
    let packed = |ending: &str| made.files()[&format!("{}.{ending}", made.module())].len();
    let smallest = packed("br").min(packed("gz"));
    assert!(smallest < 100, "{smallest}");
    assert_eq!(made.downloaded(), smallest);
    let names: Vec<&str> = made.list().names().collect();
    for ending in ["br", "gz"] {
        let name = format!("{}.{ending}", made.module());
        assert!(names.contains(&name.as_str()), "{names:?}");
        assert!(
            text(&made, FILES)
                .contains(&format!("        {name:?} => include_bytes!({name:?}),\n"))
        );
    }
    assert_eq!(assemble(&self::parts()).unwrap().downloaded(), 8);
}

#[test]
fn a_file_nothing_names_or_that_names_nothing_is_refused() {
    let (step, why) = refused(|parts| parts.page = "<p>".to_owned());
    assert_eq!((step, why.contains("`/notes.js`")), (Step::Name, true));
    let (step, why) = refused(|parts| parts.glue = String::new());
    assert_eq!((step, why.contains("`notes_bg.wasm`")), (Step::Name, true));
    let (step, why) = refused(|parts| {
        parts.hashed.insert("/b.png".to_owned(), Vec::new());
    });
    assert_eq!((step, why.contains("names `/b.png`")), (Step::Name, true));
}

#[test]
fn a_stylesheet_or_a_script_that_is_no_text_is_refused() {
    for path in ["/style.css", "/more.js"] {
        let (step, why) = refused(|parts| {
            parts.hashed.insert(path.to_owned(), vec![0xff]);
        });
        let said = format!("`{path}` is no text in UTF-8");
        assert_eq!((step, why), (Step::Name, said));
    }
}

#[test]
fn an_app_starts_by_a_file_under_a_policy_of_no_script_s_hash() {
    let made = assemble(&parts()).unwrap();
    let site = Spa::of(made.list(), |name| made.files().get(name).cloned());
    let site = site.unwrap().path("/").site().unwrap();
    let policy = &site.security_headers()[0].1;
    assert!(
        policy.contains("script-src 'self' 'wasm-unsafe-eval';"),
        "{policy}"
    );

    let inline = "<script type=\"module\">import { a } from '/notes.js'; a();</script>";
    for page in [inline.to_owned(), format!("{}{inline}", parts().page)] {
        let (step, why) = refused(|parts| parts.page = page);
        assert_eq!(step, Step::Name);
        let begins = "an inline script of the page names `/notes.js`, and a policy";
        assert!(why.starts_with(begins), "{why}");
        let instead = "write `<script type=\"module\" src=\"/notes.js\"></script>`";
        assert!(why.contains(instead), "{why}");
    }
    // One that starts nothing is the page's own, which its server hashes.
    let mut own = parts();
    own.page.push_str("<script>show(\"/a.png\")</script>");
    let made = assemble(&own).unwrap();
    let shown = format!("show(\"/{}\")", named(&made, "a-", ".png"));
    assert!(text(&made, "index.html").contains(&shown));
}

#[test]
fn a_script_of_the_page_s_own_names_what_it_loads_and_may_start_the_app() {
    let mut parts = parts();
    let mut script = |path: &str, script: &str| {
        let script = script.as_bytes().to_vec();
        parts.hashed.insert(path.to_owned(), script);
    };
    // `/a.js` comes before what it imports, and `/more.mjs` after.
    script(
        "/a.js",
        "import '/b.js';\nimport { greeted } from '/notes.js';",
    );
    script("/b.js", "show(`/c.png`, \"/style.css\")");
    script("/more.mjs", "import \"/a.js\";");
    script("/c.png", "c");
    parts.page = "<script type=\"module\" src=\"/more.mjs\"></script>".to_owned();
    let made = assemble(&parts).unwrap();
    let name = |start: &str, end: &str| named(&made, start, end);
    let page = text(&made, "index.html");
    let more = name("more-", ".mjs");
    assert!(page.contains(&format!("src=\"/{more}\"")), "{page}");
    let a = name("a-", ".js");
    assert_eq!(text(&made, &more), format!("import \"/{a}\";"));
    let b = name("b-", ".js");
    assert_eq!(
        text(&made, &a),
        format!(
            "import '/{b}';\nimport {{ greeted }} from '/{}';",
            name("notes-", ".js")
        )
    );
    assert_eq!(
        text(&made, &b),
        format!(
            "show(`/{}`, \"/{}\")",
            name("c-", ".png"),
            name("style-", ".css")
        )
    );

    let (step, why) = refused(|parts| {
        for (path, script) in [("/a.js", "import '/b.js'"), ("/b.js", "import '/a.js'")] {
            let script = script.as_bytes().to_vec();
            parts.hashed.insert(path.to_owned(), script);
        }
    });
    let said = "scripts name each other, so none has its hash first: `/a.js`, `/b.js`";
    assert_eq!((step, why.as_str()), (Step::Name, said));
}

#[test]
fn an_app_under_a_directory_is_named_there_and_kept_for_good() {
    let mut parts = parts();
    parts.under = "static/app".to_owned();
    for file in ["/notes.js", "/notes_bg.wasm"] {
        parts.page = parts.page.replace(file, &format!("/static/app{file}"));
    }
    let made = assemble(&parts).unwrap();
    let there = |start: &str, end: &str| named(&made, &format!("static/app/{start}"), end);
    let (start, glue) = (there("notes-", ".js"), there("notes_glue-", ".js"));
    let (snippet, module) = (there("inline0-", ".js"), there("notes_bg-", ".wasm"));
    assert_eq!(made.module(), module);
    assert_eq!(made.downloaded(), 8);
    let page = text(&made, "index.html");
    for name in [&start, &module] {
        assert!(page.contains(&format!("\"/{name}\"")), "{name}\n{page}");
    }
    // Each names the one beside it by its name alone.
    let beside = |name: &str| name.rsplit_once('/').unwrap().1.to_owned();
    let imports = format!("import start from './{}';", beside(&glue));
    assert!(text(&made, &start).starts_with(&imports));
    let script = text(&made, &glue);
    assert!(script.contains(&format!("from './{}'", beside(&snippet))));
    assert!(script.contains(&format!("new URL('{}'", beside(&module))));

    let list: serde_json::Value = serde_json::from_str(&made.list().write()).unwrap();
    let kept = |name: &str| {
        let path = format!("/{name}");
        let mut files = list["files"].as_array().unwrap().iter();
        files.find(|file| file["path"] == path.as_str()).unwrap()["kept"].clone()
    };
    for name in [&start, &glue, &snippet, &module] {
        assert_eq!(kept(name), "year", "{name}");
    }
    // What the page's own files are called is said with each.
    assert!(named(&made, "style-", ".css").starts_with("style-"));

    let (step, why) = refused(|parts| parts.under = "static/app".to_owned());
    let says = "the page names no `/static/app/notes.js`, so nothing starts the app";
    assert_eq!((step, why.as_str()), (Step::Name, says));
}

#[test]
fn a_page_may_have_the_glue_fetched_ahead() {
    let mut parts = parts();
    parts
        .page
        .push_str("<link rel=\"modulepreload\" href=\"/notes_glue.js\">");
    let made = assemble(&parts).unwrap();
    let glue = named(&made, "notes_glue-", ".js");
    let page = text(&made, "index.html");
    assert!(page.contains(&format!("href=\"/{glue}\"")), "{page}");
}

#[test]
fn a_stylesheet_is_named_before_one_that_imports_it() {
    let sheets = |sheets: &[(&str, &str)]| {
        let mut parts = parts();
        for (path, sheet) in sheets {
            let sheet = sheet.as_bytes().to_vec();
            parts.hashed.insert((*path).to_owned(), sheet);
        }
        parts
    };
    // The page names both, so nothing else would tell of a name left as it
    // was. `/a.css` comes before what it imports, and `/style.css` after.
    let mut imported = sheets(&[
        ("/a.css", "@import '/b.css';"),
        (
            "/b.css",
            "@import \"/c.css\"; p { background: url(\"/a.png\") }",
        ),
        ("/c.css", "p { margin: 0 }"),
        ("/style.css", "@import \"/a.css\";"),
    ]);
    imported
        .page
        .push_str("<link rel=\"stylesheet\" href=\"/b.css\">");
    let made = assemble(&imported).unwrap();
    for (sheet, imports, quote) in [("style-", "a-", '"'), ("a-", "b-", '\''), ("b-", "c-", '"')] {
        let import = format!("@import {quote}/{}{quote};", named(&made, imports, ".css"));
        let sheet = text(&made, &named(&made, sheet, ".css"));
        assert!(sheet.starts_with(&import), "{import}: {sheet}");
    }

    let round = sheets(&[
        ("/a.css", "@import \"/b.css\";"),
        ("/b.css", "@import \"/a.css\";"),
    ]);
    let failed = assemble(&round).unwrap_err();
    assert_eq!(failed.step(), Step::Name);
    assert_eq!(
        failed.why(),
        "stylesheets name each other, so none has its hash first: `/a.css`, `/b.css`"
    );
}

#[test]
fn two_files_of_one_name_and_a_name_that_leads_out_are_refused() {
    for name in ["/index.html", "/list.json", "/files.rs"] {
        let (step, why) = refused(|parts| {
            parts.named.insert(name.to_owned(), b"a".to_vec());
        });
        let said = format!("two files are named `{}`", &name[1..]);
        assert_eq!((step, why), (Step::Name, said));
    }
    for name in ["/../a", "/./a", "/a//b", "/", "/a b", "/a\\b"] {
        let (step, why) = refused(|parts| {
            parts.named.insert(name.to_owned(), b"a".to_vec());
        });
        assert_eq!(
            (step, why.contains("no path of a file")),
            (Step::Name, true),
            "{name}"
        );
    }
    assert!(is_below("a/b-1_c~2.txt"));
}

#[test]
fn a_hidden_file_is_refused_and_what_every_site_keeps_at_one_address_is_not() {
    let mut parts = parts();
    let kept = "/.well-known/security.txt".to_owned();
    parts.named.insert(kept.clone(), b"Contact: a".to_vec());
    let made = assemble(&parts).unwrap();
    assert_eq!(text(&made, &kept[1..]), "Contact: a");
    assert!(
        made.list()
            .write()
            .contains(&format!("\"path\": \"{kept}\""))
    );
    for name in [
        "/.env",
        "/a/.git/config",
        "/a/.well-known/b",
        "/.well-known/.env",
        "/.well-known",
        "/.well-known.txt",
    ] {
        let (step, why) = refused(|parts| {
            parts.named.insert(name.to_owned(), b"a".to_vec());
        });
        let said = format!("`{}` has a part that begins with a dot", &name[1..]);
        assert_eq!((step, why.starts_with(&said)), (Step::Name, true), "{why}");
    }
    assert!(!is_below(".well-known/"));
}

#[test]
fn an_address_in_no_quotes_is_renamed_in_a_stylesheet_and_in_a_style_of_the_page() {
    let mut parts = parts();
    let sheet = "@import url(/b.css);p{background:url(a.png)}q{background:url(#a)}";
    let sheet = sheet.as_bytes().to_vec();
    parts.hashed.insert("/style.css".to_owned(), sheet);
    parts.hashed.insert("/b.css".to_owned(), b"p{}".to_vec());
    parts.hashed.insert("/c.png".to_owned(), b"c".to_vec());
    // The page names a picture and a stylesheet too, so nothing else would
    // tell of a name left as it was.
    parts.page.push_str(
        "<style>q{background:url(/c.png)}</style><img src=\"/a.png\"><link rel=\"stylesheet\" href=\"/b.css\">",
    );
    let made = assemble(&parts).unwrap();
    let name = |start: &str, end: &str| named(&made, start, end);
    assert_eq!(
        text(&made, &name("style-", ".css")),
        format!(
            "@import url(/{});p{{background:url(/{})}}q{{background:url(#a)}}",
            name("b-", ".css"),
            name("a-", ".png")
        )
    );
    let page = text(&made, "index.html");
    let style = format!(
        "<style>q{{background:url(/{})}}</style>",
        name("c-", ".png")
    );
    assert!(page.contains(&style), "{page}");
}

#[test]
fn what_the_page_loads_from_another_origin_is_the_application_s_to_name() {
    let outside = "<script src=\"https://cdn.example/a.js\"></script>";
    let mut with = parts();
    with.page.push_str(outside);
    let made = assemble(&with).unwrap();
    assert!(text(&made, "index.html").ends_with(outside));
    // Whatever else is wrong with such a page is told.
    let (step, why) = refused(|parts| {
        parts.page.push_str(outside);
        parts.page.push_str("<script src=\"/gone.js\"></script>");
    });
    assert_eq!((step, why.contains("/gone.js")), (Step::Check, true));
}

#[test]
fn one_snippet_that_two_crates_bring_is_one_file() {
    let mut parts = parts();
    let other = "snippets/y-2/inline0.js".to_owned();
    parts.snippets.insert(other, b"export {};".to_vec());
    parts
        .glue
        .push_str("import { b } from \"./snippets/y-2/inline0.js\";\n");
    let made = assemble(&parts).unwrap();
    let snippet = named(&made, "inline0-", ".js");
    let script = text(&made, &named(&made, "notes_glue-", ".js"));
    assert!(script.contains(&format!("import {{ b }} from \"./{snippet}\";")));
}

#[test]
fn what_a_server_would_refuse_is_refused_as_it_is_built() {
    let (step, why) = refused(|parts| parts.page.push_str("<script src=\"/gone.js\"></script>"));
    assert_eq!(
        (step, why.contains("/gone.js")),
        (Step::Check, true),
        "{why}"
    );
}

#[test]
fn a_file_keeps_its_directory_and_its_extension() {
    let hash = &Digest::of(b"a").hex()[..16];
    for (path, expected) in [
        ("/a/b.min.css", format!("/a/b.min-{hash}.css")),
        ("/LICENSE", format!("/LICENSE-{hash}")),
        ("a.js", format!("a-{hash}.js")),
    ] {
        assert_eq!(hashed_name(path, b"a"), expected);
    }
    assert_eq!(
        renamed("'/a' \"/a\" `/a` /a \"/a/b\"", "/a", "/c").unwrap(),
        "'/c' \"/c\" `/c` /a \"/a/b\""
    );
    assert_eq!(renamed("/a", "/a", "/c"), None);
}

#[test]
fn a_file_of_no_known_type_is_served_as_its_bytes() {
    let mut parts = parts();
    parts.named.insert("/notes.bin".to_owned(), b"a".to_vec());
    let written = assemble(&parts).unwrap().list().write();
    assert!(
        written.contains("\"media\": \"application/octet-stream\""),
        "{written}"
    );
}
