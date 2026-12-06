//! The shared vectors of `vectors/aws/`, run through this crate.
//!
//! `vectors/aws/README.md` says what each kind of case holds.

#[cfg(test)]
mod embedded {
    //! `vectors/aws/`, as it was when the test was built.

    use include_dir::{Dir, DirEntry, include_dir};

    static DIRECTORY: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/aws");

    /// Every `.json` file under `directory`, as its case and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) if file.path().extension().is_some_and(|it| it == "json") => {
                    vec![(
                        file.path().with_extension("").display().to_string(),
                        file.contents_utf8().unwrap(),
                    )]
                }
                DirEntry::File(_) => vec![],
            })
            .collect()
    }

    /// Every vector of `vectors/aws/`.
    pub(crate) fn vectors() -> Vec<(String, &'static str)> {
        files(&DIRECTORY)
    }
}

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_aws::{
        Credentials, Endpoint, Error, Escaping, PathForm, Payload, Rules, Signer, TokenPlace,
        configured,
    };
    use lunarlight_http::{Method, Request};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::embedded;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Json,
    }

    /// What a vector asks: one of three things.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "snake_case")]
    enum Input {
        Sign(Box<Signing>),
        Endpoint(Reached),
        Configured(Named),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Signing {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: String,
        credentials: Keys,
        region: String,
        service: String,
        now: String,
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keys {
        access_key_id: String,
        secret_access_key: String,
        session_token: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ruled {
        path: String,
        escaping: String,
        payload: String,
        session: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reached {
        prefix: String,
        region: String,
        given: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        service_id: String,
        variables: BTreeMap<String, String>,
    }

    impl Ruled {
        fn rules(&self) -> Rules {
            let path = match self.path.as_str() {
                "normalized" => PathForm::Normalized,
                "as_written" => PathForm::AsWritten,
                other => panic!("no path form is {other}"),
            };
            let escaping = match self.escaping.as_str() {
                "once" => Escaping::Once,
                "twice" => Escaping::Twice,
                other => panic!("no escaping is {other}"),
            };
            let payload = match self.payload.as_str() {
                "signed" => Payload::Signed,
                "sent" => Payload::Sent,
                other => panic!("no payload is {other}"),
            };
            let session = match self.session.as_str() {
                "signed" => TokenPlace::Signed,
                "added" => TokenPlace::Added,
                other => panic!("no place of a token is {other}"),
            };
            Rules {
                path,
                escaping,
                payload,
                session,
            }
        }
    }

    fn method(name: &str) -> Method {
        [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ]
        .into_iter()
        .find(|method| method.as_str() == name)
        .unwrap_or_else(|| panic!("no method is {name}"))
    }

    fn signed(signing: &Signing) -> Result<Json, Error> {
        let keys = &signing.credentials;
        let mut credentials = Credentials::new(
            Secret::new(keys.access_key_id.as_str()),
            Secret::new(keys.secret_access_key.as_str()),
        );
        if let Some(token) = &keys.session_token {
            credentials = credentials.with_session_token(Secret::new(token.as_str()));
        }
        let signer = Signer::new(credentials, &signing.region, &signing.service)?
            .with_rules(signing.rules.rules());
        let url = SecretText::plain(signing.url.as_str());
        let mut request = Request::new(method(&signing.method), url).body(signing.body.as_str());
        for (name, value) in &signing.headers {
            request = request.header(name, SecretText::plain(value.as_str()));
        }
        let now = signing.now.parse().unwrap();
        let signature = signer.signature(&request, now)?;
        let request = signer.sign(request, now)?;
        let headers: Vec<(String, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect();
        Ok(json!({
            "canonical_request": signature.canonical_request().expose(),
            "string_to_sign": signature.string_to_sign(),
            "headers": headers,
        }))
    }

    fn answer(input: &Input) -> Json {
        let answered = match input {
            Input::Sign(signing) => signed(signing),
            Input::Endpoint(reached) => {
                let given = reached.given.as_deref();
                Endpoint::resolved(&reached.prefix, &reached.region, given)
                    .map(|endpoint| json!(endpoint.url()))
            }
            Input::Configured(named) => {
                let var = |name: &str| named.variables.get(name).cloned();
                Ok(json!(configured(&named.service_id, var)))
            }
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = embedded::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        let answered = answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(text).unwrap();
            assert_eq!(vector.component, "aws");
            assert_eq!(vector.case, path);
            (vector.expect, answer(&vector.input))
        })
        .unwrap();
        assert!(answered >= 36, "AWS's own suite has 36 cases here");
    }
}
