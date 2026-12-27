//! The files `lunarlight-bundle` wrote of a real crate, served by an
//! application: the page, and its module under the type a browser compiles
//! as it arrives.

#[cfg(test)]
mod built {
    use std::path::Path;

    use lunarlight_moth::{App, TestHost};
    use lunarlight_moth_spa::AppSpa;
    use lunarlight_spa::{List, Spa};
    use lunarlight_testkit::answered;

    /// The directory of a build, read as the tests are built, so that they
    /// read no environment of their own. The test of `lunarlight-bundle` over
    /// the real tools leaves one there: nothing here may start a tool, whose
    /// layer is above.
    ///
    /// ```text
    /// export LUNARLIGHT_TEST_APP=/tmp/app
    /// cargo nextest run -p lunarlight-bundle --run-ignored only
    /// cargo nextest run -p lunarlight-moth-spa --run-ignored only
    /// ```
    const APP: Option<&str> = option_env!("LUNARLIGHT_TEST_APP");

    #[test]
    #[ignore = "it needs a build, in the directory LUNARLIGHT_TEST_APP names as the tests are built"]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test serves the files a build wrote"
    )]
    fn the_page_of_a_real_build_and_its_module_are_served() {
        let directory = Path::new(APP.expect("LUNARLIGHT_TEST_APP names a build"));
        let read = |name: &str| std::fs::read(directory.join(name));
        let list = String::from_utf8(read("list.json").unwrap()).unwrap();
        let spa = Spa::of(&List::read(&list).unwrap(), |name| read(name).ok()).unwrap();
        let site = spa.path("/").path("/notes/{id}").site().unwrap();
        let paths: Vec<String> = site.paths().map(str::to_owned).collect();
        let app = App::new(())
            .get("/api/notes", || async { "notes" })
            .unwrap();
        let host = answered(TestHost::start(app.spa(site).unwrap()));
        let host = host.unwrap().unwrap();

        let page = read("index.html").unwrap();
        for path in ["/", "/notes/7"] {
            let answer = host.get(path).answer().unwrap();
            answer.status(200).unwrap().body(&page).unwrap();
            answer
                .header("content-type", "text/html; charset=utf-8")
                .unwrap();
            let response = answer.into_response();
            let policy = response.headers().get("content-security-policy");
            let policy = policy.unwrap().to_str().unwrap();
            // The app starts by a file, so its policy holds no script's hash.
            let scripts = "script-src 'self' 'wasm-unsafe-eval';";
            assert!(policy.contains(scripts), "{policy}");
        }

        let module = paths.iter().find(|path| {
            let kind = path.rsplit_once('.').map(|(_, kind)| kind);
            kind == Some("wasm")
        });
        let module = module.unwrap();
        assert!(String::from_utf8(page).unwrap().contains(module.as_str()));
        let file = module.trim_start_matches('/');
        let whole = host.get(module).answer().unwrap();
        whole
            .status(200)
            .unwrap()
            .body(&read(file).unwrap())
            .unwrap();
        whole.header("content-type", "application/wasm").unwrap();
        let packed = host.get(module).header("accept-encoding", "gzip, br");
        let packed = packed.answer().unwrap();
        let bytes = read(&format!("{file}.br")).unwrap();
        packed.status(200).unwrap().body(&bytes).unwrap();
        packed.header("content-encoding", "br").unwrap();
        packed.header("content-type", "application/wasm").unwrap();

        host.get("/api/notes")
            .answer()
            .unwrap()
            .text("notes")
            .unwrap();
        let gone = host.get("/assets/notes_bg.wasm").answer().unwrap();
        gone.status(404)
            .unwrap()
            .problem("about:blank")
            .unwrap()
            .member("kind", &"not_found".into())
            .unwrap();
    }
}
