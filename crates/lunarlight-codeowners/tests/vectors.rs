//! The shared vectors of `vectors/codeowners/`, run through this crate.
//!
//! `vectors/codeowners/README.md` says what each case's `input` and
//! `expect` hold.

#[cfg(test)]
mod directory {
    //! `vectors/codeowners/`, read when the test runs.

    /// Every vector of `vectors/codeowners/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/codeowners");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_codeowners::{Codeowners, Forge, Limits, Owner, Section};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Json,
    }

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        forge: String,
        file: String,
        #[serde(default)]
        limits: Bounds,
        #[serde(default)]
        paths: Vec<String>,
    }

    /// The limits a vector sets, each the default where it is left out.
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        lines: Option<usize>,
        line_bytes: Option<usize>,
        owners: Option<usize>,
        path_bytes: Option<usize>,
        compiled_line: Option<usize>,
        compiled: Option<usize>,
    }

    impl Bounds {
        fn limits(&self) -> Limits {
            let default = Limits::new();
            default
                .bytes(self.bytes.unwrap_or(default.most_bytes()))
                .lines(self.lines.unwrap_or(default.most_lines()))
                .line_bytes(self.line_bytes.unwrap_or(default.most_line_bytes()))
                .owners(self.owners.unwrap_or(default.most_owners()))
                .path_bytes(self.path_bytes.unwrap_or(default.most_path_bytes()))
                .compiled_line(self.compiled_line.unwrap_or(default.most_compiled_line()))
                .compiled(self.compiled.unwrap_or(default.most_compiled()))
        }
    }

    fn owner(owner: &Owner) -> Json {
        json!({ "kind": owner.kind(), "owner": owner.as_str() })
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let forge = Forge::named(&input.forge).expect("the vector names a forge");
        let read = match Codeowners::with(forge, &input.file, input.limits.limits()) {
            Ok(read) => read,
            Err(error) => return json!({ "error": error.kind() }),
        };
        let skipped: Vec<Json> = read
            .skipped()
            .iter()
            .map(|skipped| json!({ "line": skipped.line(), "reason": skipped.reason().kind() }))
            .collect();
        let section =
            |at: Option<usize>| at.and_then(|at| read.sections().get(at)).map(Section::name);
        let answer = if case.starts_with("read/") || case.starts_with("compiled/") {
            let rules: Vec<Json> = read
                .rules()
                .iter()
                .map(|rule| {
                    json!({
                        "line": rule.line(),
                        "pattern": rule.pattern(),
                        "negated": rule.negated(),
                        "owners": rule.owners().iter().map(owner).collect::<Vec<_>>(),
                        "section": section(rule.section()),
                        "optional": rule.optional(),
                        "approvals": rule.approvals(),
                    })
                })
                .collect();
            let sections: Vec<Json> = read
                .sections()
                .iter()
                .map(|section| json!({ "name": section.name(), "optional": section.optional() }))
                .collect();
            json!({ "rules": rules, "sections": sections, "skipped": skipped })
        } else if case.starts_with("owners/") {
            let paths: Vec<Json> = input
                .paths
                .iter()
                .map(|path| match read.owners(path) {
                    Ok(ownership) => json!({
                        "path": path,
                        "lines": ownership.rules().iter().map(|rule| rule.line()).collect::<Vec<_>>(),
                        "owners": ownership.owners().iter().map(|owner| owner.as_str()).collect::<Vec<_>>(),
                    }),
                    Err(error) => json!({ "path": path, "error": error.kind() }),
                })
                .collect();
            json!({ "skipped": skipped, "paths": paths })
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        json!({ "ok": answer })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "codeowners");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, &vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
