//! The shared vectors of `vectors/daemon/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case below `systemd/`, `launchd/` or `task/` is a program's definition
//! written for that manager. `input` holds its `name`, its `owner`, its
//! `program` and its `scope`, `user` or `machine`, and may hold a
//! `description`, `arguments`, `variables`, each a name and a value, a
//! `directory`, an `account`, an `output`, and a `restart`: `on_failure`
//! unless it says `always` or `never`. A task of a user's holds the `person`
//! too. `expect` is `{ "ok": … }`, the whole text, to the byte, or
//! `{ "error", "what" }`: the kind of the refusal by name, and the value it
//! names, where it names one.
//!
//! A case below `shown/`, `printed/` or `queried/` is what `systemctl show`,
//! `launchctl print` or `schtasks /Query /FO CSV /V /NH` said, as `text`, or
//! as `hex` where it is no text. Its answer is `{ "ok": { "running",
//! "starts", "last_exit", "place" } }`, each `null` where it is not said.
//!
//! A case below `owned/` is a task as `schtasks` hands it back, with an
//! `owner`. Its answer is the digest the task carries, or `null` where it is
//! not the owner's.
//!
//! # Where the cases come from
//!
//! The definitions were written by a second implementation, apart from the
//! crate's. macOS's `plutil` read each property list, and gave the arguments
//! and the variables back as they went in.

#[cfg(test)]
mod runner {
    use lunarlight_daemon::{Daemon, Error, Name, Restart, Scope, State, launchd, systemd, task};
    use lunarlight_testkit::vectors::{Vector, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Definition(Box<Definition>),
        Said(Said),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Definition {
        name: String,
        owner: String,
        program: String,
        scope: String,
        person: Option<String>,
        description: Option<String>,
        #[serde(default)]
        arguments: Vec<String>,
        #[serde(default)]
        variables: Vec<(String, String)>,
        directory: Option<String>,
        account: Option<String>,
        output: Option<String>,
        restart: Option<String>,
    }

    /// What a manager said, one of the two.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Said {
        text: Option<String>,
        hex: Option<String>,
        owner: Option<String>,
    }

    impl Said {
        fn bytes(&self) -> Vec<u8> {
            match (&self.text, &self.hex) {
                (Some(text), None) => text.clone().into_bytes(),
                (None, Some(hex)) => unhex(hex).unwrap(),
                _ => panic!("a case holds one of `text` and `hex`"),
            }
        }
    }

    impl Definition {
        fn scope(&self) -> Scope {
            match self.scope.as_str() {
                "user" => Scope::User,
                "machine" => Scope::Machine,
                other => panic!("{other} is no scope"),
            }
        }

        fn daemon(&self) -> Result<Daemon, Error> {
            let restart = match self.restart.as_deref() {
                None => Restart::default(),
                Some("always") => Restart::Always,
                Some("never") => Restart::Never,
                Some(other) => panic!("{other} is no way to start again"),
            };
            let mut daemon = Daemon::new(Name::new(&self.name)?, &self.program)
                .arguments(&self.arguments)
                .restart(restart);
            if let Some(description) = &self.description {
                daemon = daemon.described(description);
            }
            for (name, value) in &self.variables {
                daemon = daemon.variable(name, value);
            }
            if let Some(directory) = &self.directory {
                daemon = daemon.directory(directory);
            }
            if let Some(account) = &self.account {
                daemon = daemon.account(account);
            }
            if let Some(output) = &self.output {
                daemon = daemon.output(output);
            }
            Ok(daemon)
        }

        fn written(&self, manager: &str) -> Result<String, Error> {
            let daemon = self.daemon()?;
            let owner = Name::new(&self.owner)?;
            match manager {
                "systemd" => systemd::unit(&daemon, &owner, self.scope()),
                "launchd" => launchd::property_list(&daemon, &owner, self.scope()),
                "task" => {
                    let whom = match self.scope() {
                        Scope::User => task::For::Person(self.person.as_deref().unwrap()),
                        Scope::Machine => task::For::Machine,
                    };
                    task::task(&daemon, &owner, whom)
                }
                other => panic!("{other} is no manager"),
            }
        }
    }

    fn refusal(error: Error) -> Json {
        match error {
            Error::Unsaid { what } | Error::Unwritable { what } | Error::Relative { what } => {
                json!({ "error": error.kind(), "what": what })
            }
            _ => json!({ "error": error.kind() }),
        }
    }

    fn state(state: &State) -> Json {
        json!({ "ok": {
            "running": state.running,
            "starts": state.starts,
            "last_exit": state.last_exit,
            "place": state.place,
        } })
    }

    /// The answer to a vector of `case`, as a vector holds it; one of no
    /// kind this runner knows is refused.
    fn answer(case: &str, input: &Input) -> Json {
        let kind = case.split('/').next().unwrap_or_default();
        match (kind, input) {
            ("systemd" | "launchd" | "task", Input::Definition(definition)) => {
                match definition.written(kind) {
                    Ok(text) => json!({ "ok": text }),
                    Err(error) => refusal(error),
                }
            }
            ("shown", Input::Said(said)) => {
                state(&systemd::shown(&String::from_utf8(said.bytes()).unwrap()))
            }
            ("printed", Input::Said(said)) => {
                state(&launchd::printed(&String::from_utf8(said.bytes()).unwrap()))
            }
            ("queried", Input::Said(said)) => state(&task::queried(&said.bytes())),
            ("owned", Input::Said(said)) => {
                let owner = Name::new(said.owner.as_deref().unwrap()).unwrap();
                json!({ "ok": task::owned(&said.bytes(), &owner) })
            }
            _ => panic!("{case} is no kind of case this runner knows"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/daemon"),
            "daemon",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
