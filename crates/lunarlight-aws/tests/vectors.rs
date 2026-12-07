//! The shared vectors of `vectors/aws/`, run through this crate.
//!
//! `vectors/aws/README.md` says what each kind of case holds.

#[cfg(test)]
mod directory {
    //! `vectors/aws/`, read when the test runs.

    /// Every vector of `vectors/aws/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/aws");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_aws::{
        Credentials, Endpoint, Error, Escaping, PathForm, Payload, Presign, Rules, Signer,
        TokenPlace, configured,
    };
    use lunarlight_http::{Method, Request};
    use lunarlight_secret::{Secret, SecretText};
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

    /// What a vector asks: one of four things.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "snake_case")]
    enum Input {
        Sign(Box<Signing>),
        Presign(Box<Presigning>),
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
    struct Presigning {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: String,
        credentials: Keys,
        region: String,
        service: String,
        now: String,
        rules: Ruled,
        expires: u32,
        hash: String,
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

    fn signer(keys: &Keys, region: &str, service: &str, rules: &Ruled) -> Result<Signer, Error> {
        let mut credentials = Credentials::new(
            Secret::new(keys.access_key_id.as_str()),
            Secret::new(keys.secret_access_key.as_str()),
        );
        if let Some(token) = &keys.session_token {
            credentials = credentials.with_session_token(Secret::new(token.as_str()));
        }
        Ok(Signer::new(credentials, region, service)?.with_rules(rules.rules()))
    }

    fn request(method_name: &str, url: &str, headers: &[(String, String)], body: &str) -> Request {
        let url = SecretText::plain(url);
        let mut request = Request::new(method(method_name), url).body(body);
        for (name, value) in headers {
            request = request.header(name, SecretText::plain(value.as_str()));
        }
        request
    }

    fn presigned(asked: &Presigning) -> Result<Json, Error> {
        let signer = signer(
            &asked.credentials,
            &asked.region,
            &asked.service,
            &asked.rules,
        )?;
        let request = request(&asked.method, &asked.url, &asked.headers, &asked.body);
        let mut presign = Presign::new(asked.expires)?;
        match asked.hash.as_str() {
            "hashed" => {}
            "unsigned" => presign = presign.unsigned_payload(),
            other => panic!("no hash of a body is {other}"),
        }
        let now = asked.now.parse().unwrap();
        let signature = signer.presigned_signature(&request, now, presign)?;
        let presigned = signer.presign(request.clone(), now, presign)?;
        // The URL is all that changes, and it shows none of its secrets.
        assert_eq!(presigned.headers, request.headers);
        assert_eq!(presigned.body, request.body);
        let shown = presigned.url.to_string();
        assert!(
            !shown.contains(signature.value().expose().as_str()),
            "{shown}"
        );
        Ok(json!({
            "canonical_request": signature.canonical_request().expose(),
            "string_to_sign": signature.string_to_sign(),
            "url": presigned.url.expose().as_str(),
        }))
    }

    fn signed(signing: &Signing) -> Result<Json, Error> {
        let signer = signer(
            &signing.credentials,
            &signing.region,
            &signing.service,
            &signing.rules,
        )?;
        let request = request(
            &signing.method,
            &signing.url,
            &signing.headers,
            &signing.body,
        );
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
            Input::Presign(asked) => presigned(asked),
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
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        let answered = answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "aws");
            assert_eq!(vector.case, path);
            (vector.expect, answer(&vector.input))
        })
        .unwrap();
        assert!(
            answered >= 72,
            "AWS's own suite has 36 cases here, each signed twice"
        );
    }
}
