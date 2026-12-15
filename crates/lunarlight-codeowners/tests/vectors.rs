//! The shared vectors of `vectors/codeowners/`, run through this crate.
//!
//! `vectors/codeowners/README.md` says what each case's `input` and
//! `expect` hold. Every case's file is also written again and read back,
//! which gives the same rules, sections and owners of each path.

#[cfg(test)]
mod runner {
    use lunarlight_codeowners::{Codeowners, Forge, Limits, Owner, Rule, Section};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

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
        pattern_bytes: Option<usize>,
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
                .pattern_bytes(self.pattern_bytes.unwrap_or(default.most_pattern_bytes()))
                .owners(self.owners.unwrap_or(default.most_owners()))
                .path_bytes(self.path_bytes.unwrap_or(default.most_path_bytes()))
                .compiled_line(self.compiled_line.unwrap_or(default.most_compiled_line()))
                .compiled(self.compiled.unwrap_or(default.most_compiled()))
        }
    }

    fn owner(owner: &Owner) -> Json {
        json!({ "kind": owner.kind(), "owner": owner.as_str() })
    }

    /// The rules and sections of `read`, without the lines the rules are
    /// on, and the owners it gives each of `paths`: what a file written
    /// again keeps.
    fn kept(read: &Codeowners, paths: &[String]) -> Json {
        let section =
            |at: Option<usize>| at.and_then(|at| read.sections().get(at)).map(Section::name);
        let rules: Vec<Json> = read
            .rules()
            .iter()
            .map(|rule| {
                json!({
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
        let paths: Vec<Json> = paths
            .iter()
            .map(|path| match read.owners(path) {
                Ok(ownership) => json!({
                    "patterns": ownership.rules().iter().map(|rule| rule.pattern()).collect::<Vec<_>>(),
                    "owners": ownership.owners().iter().map(|owner| owner.as_str()).collect::<Vec<_>>(),
                }),
                Err(error) => json!({ "error": error.kind() }),
            })
            .collect();
        json!({ "rules": rules, "sections": sections, "paths": paths })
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
        } else if case.starts_with("write/") {
            json!({ "written": read.write() })
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        json!({ "ok": answer })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/codeowners"),
            "codeowners",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    #[test]
    fn every_file_written_again_reads_back_as_it_was_read() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/codeowners"),
            "codeowners",
            |vector: Vector<Input>| {
                let input = &vector.input;
                let forge = Forge::named(&input.forge).expect("the vector names a forge");
                let limits = input.limits.limits();
                let Ok(read) = Codeowners::with(forge, &input.file, limits) else {
                    return (Json::Null, Json::Null);
                };
                let written = read.write();
                // What is written may be a line or a few bytes longer than
                // the file was, as its last line gains its line end.
                let default = Limits::new();
                let roomy = limits
                    .bytes(limits.most_bytes().max(default.most_bytes()))
                    .lines(limits.most_lines().max(default.most_lines()))
                    .line_bytes(limits.most_line_bytes().max(default.most_line_bytes()));
                let again = Codeowners::with(forge, &written, roomy).expect("it reads back");
                let lines: Vec<usize> = again.rules().iter().map(Rule::line).collect();
                let skipped = again.skipped().len();
                let heading = |text: &str| {
                    forge == Forge::GitLab && (text.starts_with('[') || text.starts_with("^["))
                };
                let on_their_lines = lines.windows(2).all(|pair| pair[0] < pair[1])
                    && lines.iter().all(|&line| {
                        written
                            .lines()
                            .nth(line.saturating_sub(1))
                            .is_some_and(|text| !heading(text))
                    });
                (
                    json!({ "kept": kept(&read, &input.paths), "skipped": 0, "lined": true }),
                    json!({ "kept": kept(&again, &input.paths), "skipped": skipped, "lined": on_their_lines }),
                )
            },
        )
        .unwrap();
    }
}
