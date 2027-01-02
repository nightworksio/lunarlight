//! The panic hook a host sets, which is the process's, so its tests are a
//! binary of their own, and one test.

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, panic_any, set_hook};
    use std::sync::{Arc, Mutex};

    use lunarlight_log::{Level, Line};
    use lunarlight_moth::{App, Feature, Logger, Runs, note_panics};
    use lunarlight_redact::Redactor;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::answered;

    const ALPHA: &str = "alpha horse battery staple";
    const BETA: &str = "beta zebra lantern orchard";

    /// Where one application's host writes.
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<Line>>>);

    impl Kept {
        /// What writes here.
        fn write(&self) -> impl Fn(&Line) + Send + Sync + 'static + use<> {
            let lines = Arc::clone(&self.0);
            move |line: &Line| lines.lock().unwrap().push(line.clone())
        }

        /// The text of each line written since it was last asked.
        fn taken(&self) -> Vec<String> {
            let lines = std::mem::take(&mut *self.0.lock().unwrap());
            for line in &lines {
                assert_eq!(line.level(), Level::Error, "{line}");
                assert!(line.text().starts_with("a panic at "), "{line}");
                assert!(line.text().contains("panics.rs:"), "{line}");
            }
            lines.iter().map(|line| line.text().to_owned()).collect()
        }
    }

    /// What a function that holds nothing wrote.
    static SHARED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn shared(line: &Line) {
        SHARED.lock().unwrap().push(line.text().to_owned());
    }

    /// Each since it was last asked.
    fn shared_by_now() -> Vec<String> {
        std::mem::take(&mut *SHARED.lock().unwrap())
    }

    /// A panic that says `words`.
    fn broken(words: &str) {
        let words = words.to_owned();
        assert!(catch_unwind(move || panic_any(words)).is_err());
    }

    /// An application whose redactor knows `secret`.
    fn knowing(secret: &str) -> App<()> {
        let known = vec![Secret::new(secret.to_owned())];
        let redactor = Redactor::builder().known(known).build().unwrap();
        App::new(()).redactor(redactor)
    }

    /// An application that keeps in `logger` the one its handler is given.
    fn logging(logger: &Arc<Mutex<Option<Logger>>>) -> App<()> {
        let held = Arc::clone(logger);
        let app = App::new(()).get("/", move |logger: Logger| {
            *held.lock().unwrap() = Some(logger);
            async {}
        });
        app.unwrap()
    }

    /// A part of an application no host runs.
    struct Tapes;

    impl Feature for Tapes {
        fn work(&self) -> Option<&'static str> {
            Some("its tapes")
        }
    }

    /// What is said in place of words two applications would write differently.
    const DIFFERING: &str = "what it said is withheld";

    #[test]
    fn a_panic_passes_through_the_rules_of_every_application_the_process_started() {
        // None started: the rules that ship, and the first place it was told.
        let first = Kept::default();
        let second = Kept::default();
        note_panics(first.write());
        note_panics(second.write());
        broken(&format!("{ALPHA} sent password=hunter2"));
        let said = first.taken();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains(ALPHA), "{said:?}");
        assert!(!said[0].contains("hunter2"), "{said:?}");
        assert_eq!(second.taken(), [""; 0]);

        // One that started withholds what it knows, and writes in its own place.
        let (at_alpha, at_beta) = (Kept::default(), Kept::default());
        let alpha = answered(knowing(ALPHA).start(Runs::nothing())).unwrap();
        let alpha = alpha.unwrap();
        alpha.note_panics(at_alpha.write());
        broken(&format!("it held {ALPHA} here"));
        let said = at_alpha.taken();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("it held ") && !said[0].contains(ALPHA));
        assert_eq!(first.taken(), [""; 0]);

        // A second that fails to start, its host having told where it writes before it
        // was built, takes none of its rules away.
        note_panics(second.write());
        let failing = knowing(BETA).keep(Tapes);
        let failed = answered(failing.start(Runs::nothing())).unwrap();
        assert_eq!(failed.map(drop).unwrap_err().kind(), "unrun");
        broken(&format!("it held {ALPHA} here"));
        let said = at_alpha.taken();
        assert!(said[0].contains("it held ") && !said[0].contains(ALPHA));
        assert_eq!(second.taken(), [""; 0]);

        // Two that started each withhold their own, whichever panicked, and so does one
        // whose secret a rule of the other took a part of.
        let beta = knowing(BETA);
        beta.note_panics(at_beta.write());
        for secret in [ALPHA, BETA] {
            for words in [
                format!("it held {secret}"),
                format!("password={secret}"),
                format!("it held {ALPHA} and {BETA}"),
            ] {
                broken(&words);
                for kept in [&at_alpha, &at_beta] {
                    let said = kept.taken();
                    assert_eq!(said.len(), 1, "{said:?}");
                    assert!(said[0].contains(DIFFERING), "{said:?}");
                    for part in secret.split(' ') {
                        assert!(!said[0].contains(part), "{said:?}");
                    }
                }
            }
        }
        // What neither withholds is said, and what both do is withheld alike.
        broken("nothing was found, password=hunter2");
        for kept in [&at_alpha, &at_beta] {
            let said = kept.taken();
            assert!(said[0].contains("nothing was found, password="));
            assert!(!said[0].contains("hunter2"), "{said:?}");
        }

        // One that stopped is written to no more, and its rules are read still.
        drop(beta);
        broken(&format!("it held {BETA}"));
        let said = at_alpha.taken();
        assert!(said[0].contains(DIFFERING), "{said:?}");
        assert_eq!(at_beta.taken(), [""; 0]);

        // Two whose hosts write by one function are written once.
        let (one, other) = (knowing("gamma"), knowing("delta"));
        one.note_panics(shared);
        other.note_panics(shared);
        broken("nothing was found");
        assert_eq!(at_alpha.taken().len(), 1);
        assert_eq!(shared_by_now().len(), 1);

        // Once each has stopped, the last that started is written to.
        drop((alpha, one, other));
        broken(&format!("it held {ALPHA}"));
        let said = shared_by_now();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains(DIFFERING), "{said:?}");

        // The rules of the last sixteen that stopped are read, and of no other. What
        // still logs through one has it run.
        let logger = Arc::new(Mutex::new(None::<Logger>));
        let (working, at_working) = (logging(&logger), Kept::default());
        working.note_panics(at_working.write());
        let request = http::Request::get("/").body(Vec::new()).unwrap();
        answered(working.answer(request)).unwrap();
        drop(working);
        for _ in 0..16 {
            App::new(()).note_panics(shared);
        }
        let last = App::new(());
        last.note_panics(shared);
        broken(&format!("it held {ALPHA}"));
        assert!(at_working.taken()[0].contains(ALPHA), "it is long gone");
        assert_eq!(shared_by_now().len(), 1);
        drop(logger.lock().unwrap().take());
        broken("nothing was found");
        assert_eq!(at_working.taken(), [""; 0]);
        assert_eq!(shared_by_now().len(), 1);

        // An application's own hook is left alone by it and by those after it.
        let own: Arc<Mutex<usize>> = Arc::default();
        let counted = Arc::clone(&own);
        set_hook(Box::new(move |_| *counted.lock().unwrap() += 1));
        App::new(()).keeping_panic_hook().note_panics(shared);
        knowing(ALPHA).note_panics(shared);
        note_panics(shared);
        broken("nothing was found");
        let heard = *own.lock().unwrap();
        assert_eq!(heard, 1);
        assert_eq!(shared_by_now(), [""; 0]);
    }
}
