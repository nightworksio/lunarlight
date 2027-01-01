//! The shared vectors of `vectors/secret/` that ask the rules of this crate,
//! run through it alone.
//!
//! `lunarlight-secret`, which hands the rules on, answers every vector of the
//! directory, and the head of its `tests/vectors.rs` says what each kind of
//! case holds. Those of its own types are left to it. A URL made of plain
//! text, which `drawn/` and `repeated/` show, is shown by
//! `Withholder::url_without_credentials`, as its `SecretText` shows one.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::{Vector, answer_vectors_with};
    use lunarlight_withheld::{
        Quoted, Withholder, is_secret, login, path_without_credentials, withheld, withheld_by,
        withheld_text, without_credentials, without_query,
    };
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// The kinds of case that ask nothing of a secret's own types.
    const KINDS: [&str; 7] = [
        "drawn", "excerpt", "path", "repeated", "setting", "strict", "withheld",
    ];

    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Input {
        Drawn {
            texts: Vec<String>,
        },
        Excerpt {
            said: String,
            most: usize,
        },
        Path {
            path: String,
        },
        Repeated {
            repeated: Vec<String>,
            front: String,
            bytes: usize,
        },
        Setting {
            name: String,
        },
        Strict {
            strict: Vec<String>,
        },
        Withheld {
            lines: Vec<String>,
        },
    }

    fn address(url: &str) -> String {
        Withholder::default().url_without_credentials(url)
    }

    fn shown(line: &str) -> Json {
        let worded = Withholder::new("(set, not shown)").unwrap();
        json!({
            "withheld": withheld(line),
            "text": withheld_text(line),
            "query": without_query(line),
            "credentials": without_credentials(line),
            "none": withheld_by(line, &|_| false),
            "all": withheld_by(line, &|_| true),
            "secret": is_secret(line),
            "login": login(line),
            "worded": worded.withheld_text(line),
            "marker": Withholder::new(line).is_some(),
        })
    }

    fn strictly(line: &str) -> Json {
        let strict = Withholder::default().strict();
        let worded = Withholder::new("(set, not shown)").unwrap().strict();
        json!({
            "withheld": strict.withheld(line),
            "all": strict.withheld_by(line, &|_| true),
            "credentials": strict.without_credentials(line),
            "path": strict.path_without_credentials(line),
            "worded": worded.withheld_text(line),
        })
    }

    fn lengths(text: &str) -> Json {
        json!({
            "address": address(&format!("https://a/{text}")).len(),
            "path": path_without_credentials(text).len(),
            "withheld": withheld_text(text).len(),
        })
    }

    fn answer(input: Input) -> Json {
        match input {
            Input::Drawn { texts } => {
                let shown = |text: &String| json!({ "address": address(text), "path": path_without_credentials(text) });
                texts.iter().map(shown).collect()
            }
            Input::Excerpt { said, most } => json!(Quoted::excerpt(&said, most).as_str()),
            Input::Path { path } => json!(path_without_credentials(&path)),
            Input::Repeated {
                repeated,
                front,
                bytes,
            } => {
                let both = |piece: &String| {
                    let alone = piece.repeat(bytes / piece.len());
                    let behind = format!("{}{alone}", front.repeat(bytes));
                    json!({ "alone": lengths(&alone), "behind": lengths(&behind) })
                };
                repeated.iter().map(both).collect()
            }
            Input::Setting { name } => json!({ "secret": is_secret(&name) }),
            Input::Strict { strict } => strict.iter().map(|line| strictly(line)).collect(),
            Input::Withheld { lines } => lines.iter().map(|line| shown(line)).collect(),
        }
    }

    #[test]
    fn every_vector_of_the_rules_is_answered_as_it_expects() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/secret");
        for kind in KINDS {
            answer_vectors_with(
                directory,
                "secret",
                |case, text| (case.split('/').next() == Some(kind)).then_some(text),
                |vector: Vector<Input>| (vector.expect, json!({ "ok": answer(vector.input) })),
            )
            .unwrap();
        }
    }
}
