use super::*;

/// An answer of an object written in place.
const NOTE: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#;

/// A response of a note, as JSON.
fn note() -> String {
    format!(
        r#"{{"description": "A note.", "content": {{"application/json": {{"schema": {NOTE}}}}}}}"#
    )
}

/// The contract of `GET /notes` of the members `members`, which answers
/// nothing, and what it skips.
fn gone(members: &str) -> (Contract, Vec<Skipped>) {
    read("get", &format!("{members}, {GONE}"), "{}")
}

/// The contract of `GET /notes` that answers as `responses` say, and what
/// it skips.
fn answering(responses: &str) -> (Contract, Vec<Skipped>) {
    read("get", &format!(r#""responses": {{{responses}}}"#), "{}")
}

/// The contract of `POST /notes` that reads the body `body`, and what it
/// skips.
fn posting(body: &str) -> (Contract, Vec<Skipped>) {
    read("post", &format!(r#""requestBody": {body}, {GONE}"#), "{}")
}

/// Each parameter of the query of the first operation of `contract`: its
/// name, whether it is required, and whether it is repeated.
fn queries(contract: &Contract) -> Vec<(&str, bool, bool)> {
    contract.operations()[0]
        .queries()
        .iter()
        .map(|query| (query.name(), query.required(), query.repeated()))
        .collect()
}

#[test]
fn an_operation_keeps_its_description_and_lists_what_else_it_says() {
    let (contract, skipped) = gone(
        r#""description": "Every note.", "summary": "Notes.", "tags": ["notes"], "deprecated": true,
        "externalDocs": {}, "callbacks": {}, "servers": [], "x-internal": true"#,
    );
    assert_eq!(contract.operations()[0].what(), Some("Every note."));
    assert_eq!(named(&contract), ["get notes"]);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/summary", "unheld"),
            ("/paths/~1notes/get/tags", "unheld"),
            ("/paths/~1notes/get/deprecated", "unheld"),
            ("/paths/~1notes/get/externalDocs", "unheld"),
            ("/paths/~1notes/get/callbacks", "unheld"),
            ("/paths/~1notes/get/servers", "unheld"),
            ("/paths/~1notes/get/x-internal", "unheld"),
        ]
    );
}

#[test]
fn an_operation_of_no_description_has_none() {
    let (contract, skipped) = gone(r#""operationId": "listNotes""#);
    assert_eq!(contract.operations()[0].what(), None);
    assert_eq!(named(&contract), ["listNotes"]);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_parameter_of_no_path_and_no_query_is_listed() {
    let (contract, skipped) = gone(
        r#""parameters": [
            {"name": "X-Trace", "in": "header", "schema": {"type": "string"}},
            {"name": "sid", "in": "cookie"},
            {"in": "query"},
            {"name": "limit"},
            "limit"
        ]"#,
    );
    assert_eq!(queries(&contract), Vec::<(&str, bool, bool)>::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/parameters/0", "parameter"),
            ("/paths/~1notes/get/parameters/1", "parameter"),
            ("/paths/~1notes/get/parameters/2", "parameter"),
            ("/paths/~1notes/get/parameters/3", "parameter"),
            ("/paths/~1notes/get/parameters/4", "parameter"),
        ]
    );
}

#[test]
fn a_parameter_of_the_query_is_a_text_or_texts_repeated() {
    let texts = r#"{"type": "array", "items": {"type": "string"}}"#;
    let (contract, skipped) = gone(&format!(
        r#""parameters": [
            {{"name": "a", "in": "query", "required": true, "schema": {{"type": "string"}}}},
            {{"name": "b", "in": "query", "required": false, "schema": {texts}}},
            {{"name": "c", "in": "query", "style": "form", "explode": true, "schema": {texts}}}
        ]"#
    ));
    assert_eq!(
        queries(&contract),
        [("a", true, false), ("b", false, true), ("c", false, true)]
    );
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_parameter_whose_schema_says_more_than_text_is_kept_and_listed() {
    let texts = r#""type": "array", "items": {"type": "string"}"#;
    let (contract, skipped) = gone(&format!(
        r#""parameters": [
            {{"name": "d", "in": "query", "schema": {{"type": "integer"}}}},
            {{"name": "e", "in": "query", "schema": {{"type": "array", "items": {{"type": "integer"}}}}}},
            {{"name": "f", "in": "query", "explode": false, "schema": {{{texts}}}}},
            {{"name": "g", "in": "query", "style": "pipeDelimited", "schema": {{{texts}}}}},
            {{"name": "h", "in": "query", "content": {{"application/json": {{}}}}}},
            {{"name": "i", "in": "query", "schema": {{"type": "string", "enum": ["x"]}}}},
            {{"name": "j", "in": "query", "schema": {{{texts}, "minItems": 1}}}},
            {{"name": "k", "in": "query", "schema": {{"type": "array"}}}},
            {{"name": "l", "in": "query", "schema": {{"format": "date"}}}},
            {{"name": "m", "in": "query", "schema": {{"type": "array", "minItems": 1}}}}
        ]"#
    ));
    assert_eq!(
        queries(&contract),
        [
            ("d", false, false),
            ("e", false, true),
            ("f", false, false),
            ("g", false, false),
            ("h", false, false),
            ("i", false, false),
            ("j", false, true),
            ("k", false, true),
            ("l", false, false),
            ("m", false, true),
        ]
    );
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/parameters/0/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/1/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/2/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/3/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/4", "parameter_schema"),
            ("/paths/~1notes/get/parameters/5/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/6/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/7/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/8/schema", "parameter_schema"),
            ("/paths/~1notes/get/parameters/9/schema", "parameter_schema"),
        ]
    );
}

#[test]
fn what_else_a_parameter_says_is_listed() {
    let (contract, skipped) = gone(
        r#""parameters": [{"name": "a", "in": "query", "description": "Which.", "example": "x",
            "deprecated": false, "allowEmptyValue": true, "schema": {"type": "string"}}]"#,
    );
    assert_eq!(queries(&contract), [("a", false, false)]);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/parameters/0/description", "unheld"),
            ("/paths/~1notes/get/parameters/0/example", "unheld"),
            ("/paths/~1notes/get/parameters/0/deprecated", "unheld"),
            ("/paths/~1notes/get/parameters/0/allowEmptyValue", "unheld"),
        ]
    );
}

#[test]
fn a_parameter_of_the_path_is_its_template_s() {
    let paths = format!(
        r#"{{"/notes/{{id}}/{{at}}": {{"get": {{"parameters": [
            {{"name": "id", "in": "path", "required": true, "schema": {{"type": "string"}}}},
            {{"name": "at", "in": "path", "required": true, "summary": "When.", "schema": {{"type": "integer"}}}},
            {{"name": "other", "in": "path", "required": true, "schema": {{"type": "string"}}}}
        ], {GONE}}}}}}}"#
    );
    let (contract, skipped) = Contract::read_any(&document("3.1.0", &paths, "{}")).unwrap();
    assert_eq!(named(&contract), ["get notes by id by at"]);
    assert_eq!(queries(&contract), Vec::<(&str, bool, bool)>::new());
    assert_eq!(
        places(&skipped),
        [
            (
                "/paths/~1notes~1{id}~1{at}/get/parameters/1/summary",
                "unheld"
            ),
            (
                "/paths/~1notes~1{id}~1{at}/get/parameters/1/schema",
                "parameter_schema"
            ),
            ("/paths/~1notes~1{id}~1{at}/get/parameters/2", "parameter"),
        ]
    );
}

#[test]
fn the_parameters_of_a_path_item_come_before_an_operation_s_own_which_take_their_place() {
    let text = r#""schema": {"type": "string"}"#;
    let paths = format!(
        r#"{{"/notes": {{
            "parameters": [
                {{"name": "page", "in": "query", "required": true, {text}}},
                {{"name": "sort", "in": "query", {text}}},
                {{"name": "page", "in": "header", {text}}}
            ],
            "get": {{"parameters": [{{"name": "page", "in": "query", {text}}}, {{"name": "sort", "in": "cookie"}}], {GONE}}},
            "delete": {{{GONE}}}
        }}}}"#
    );
    let (contract, skipped) = Contract::read_any(&document("3.1.0", &paths, "{}")).unwrap();
    assert_eq!(
        queries(&contract),
        [("sort", false, false), ("page", false, false)]
    );
    let shared: Vec<(&str, bool)> = contract.operations()[1]
        .queries()
        .iter()
        .map(|query| (query.name(), query.required()))
        .collect();
    assert_eq!(shared, [("page", true), ("sort", false)]);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/parameters/2", "parameter"),
            ("/paths/~1notes/get/parameters/1", "parameter"),
        ]
    );
}

#[test]
fn a_parameter_is_the_component_its_reference_names() {
    let components = r##"{"parameters": {
        "A": {"$ref": "#/components/parameters/B~1C"},
        "B/C": {"name": "b", "in": "query", "schema": {"type": "string"}},
        "Loop": {"$ref": "#/components/parameters/Loop"}
    }}"##;
    let (contract, skipped) = read(
        "get",
        &format!(
            r##""parameters": [
                {{"$ref": "#/components/parameters/A"}},
                {{"$ref": "#/components/parameters/Loop"}},
                {{"$ref": "#/components/parameters/Missing"}},
                {{"$ref": "other.json#/components/parameters/A"}},
                {{"$ref": "#/components/schemas/A"}},
                {{"$ref": "#/components/parametersX/A"}},
                {{"$ref": "#/components/parameters/A/name"}},
                {{"$ref": 3, "name": "kept", "in": "query", "schema": {{"type": "string"}}}}
            ], {GONE}"##
        ),
        components,
    );
    assert_eq!(
        queries(&contract),
        [("b", false, false), ("kept", false, false)]
    );
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/parameters/1", "reference"),
            ("/paths/~1notes/get/parameters/2", "reference"),
            ("/paths/~1notes/get/parameters/3", "reference"),
            ("/paths/~1notes/get/parameters/4", "reference"),
            ("/paths/~1notes/get/parameters/5", "reference"),
            ("/paths/~1notes/get/parameters/6", "reference"),
            ("/paths/~1notes/get/parameters/7/$ref", "unheld"),
        ]
    );
}

#[test]
fn sixteen_references_are_followed_and_no_more() {
    let chained = |links: usize| {
        let mut each: Vec<String> = (0..links)
            .map(|at| {
                let next = at.saturating_add(1);
                format!(r##""C{at}": {{"$ref": "#/components/parameters/C{next}"}}"##)
            })
            .collect();
        each.push(format!(
            r#""C{links}": {{"name": "last", "in": "query", "schema": {{"type": "string"}}}}"#
        ));
        let components = format!(r#"{{"parameters": {{{}}}}}"#, each.join(","));
        let first = r##""parameters": [{"$ref": "#/components/parameters/C0"}]"##;
        read("get", &format!("{first}, {GONE}"), &components)
    };
    // The operation's own reference is the first of the sixteen.
    let (contract, skipped) = chained(MOST_FOLLOWED.saturating_sub(1));
    assert_eq!(queries(&contract), [("last", false, false)]);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
    let (contract, skipped) = chained(MOST_FOLLOWED);
    assert_eq!(queries(&contract), Vec::<(&str, bool, bool)>::new());
    assert_eq!(
        places(&skipped),
        [("/paths/~1notes/get/parameters/0", "reference")]
    );
}

#[test]
fn a_body_of_json_is_read_and_what_stands_beside_it_listed() {
    let (contract, skipped) = posting(&format!(
        r#"{{"description": "A note.", "content": {{
            "application/xml": {{}},
            "Application/JSON; charset=utf-8": {{"schema": {NOTE}, "example": {{}}, "encoding": {{}}}},
            "text/plain": {{}}
        }}}}"#
    ));
    assert_eq!(named(&contract), ["post notes"]);
    assert_eq!(contract.operations()[0].body_type(), Some("PostNotesBody"));
    let types: Vec<(&str, &str)> = contract.types().collect();
    assert_eq!(
        types,
        [(
            "PostNotesBody",
            r#"{"type":"object","properties":{"text":{"type":"string"}}}"#
        )]
    );
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/post/requestBody", "optional_body"),
            ("/paths/~1notes/post/requestBody/description", "unheld"),
            (
                "/paths/~1notes/post/requestBody/content/application~1xml",
                "media_type"
            ),
            (
                "/paths/~1notes/post/requestBody/content/Application~1JSON; charset=utf-8/example",
                "unheld"
            ),
            (
                "/paths/~1notes/post/requestBody/content/Application~1JSON; charset=utf-8/encoding",
                "unheld"
            ),
            (
                "/paths/~1notes/post/requestBody/content/text~1plain",
                "media_type"
            ),
        ]
    );
}

#[test]
fn a_body_every_request_sends_is_not_listed() {
    let (_, skipped) = posting(&format!(
        r#"{{"required": true, "content": {{"application/json": {{"schema": {NOTE}}}}}}}"#
    ));
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
    for optional in ["false", "1", r#""true""#] {
        let (contract, skipped) = posting(&format!(
            r#"{{"required": {optional}, "content": {{"application/json": {{"schema": {NOTE}}}}}}}"#
        ));
        assert_eq!(contract.operations().len(), 1);
        assert_eq!(
            places(&skipped),
            [("/paths/~1notes/post/requestBody", "optional_body")]
        );
    }
}

#[test]
fn a_body_that_is_not_json_of_a_schema_leaves_its_operation_out() {
    let body = "/paths/~1notes/post/requestBody";
    for (written, at) in [
        (
            r#"{"required": true, "content": {"multipart/form-data": {"schema": {}}}}"#,
            format!("{body}/content"),
        ),
        (
            r#"{"required": true, "content": {}}"#,
            format!("{body}/content"),
        ),
        (r#"{"required": true}"#, body.to_owned()),
        (
            r#"{"required": true, "content": {"application/json": {}}}"#,
            format!("{body}/content/application~1json"),
        ),
    ] {
        let (contract, skipped) = posting(written);
        assert_eq!(contract, Contract::new(), "{written}");
        assert_eq!(skipped[0].at(), "/paths/~1notes/post", "{written}");
        assert_eq!(skipped[0].reason(), Reason::Operation, "{written}");
        assert_eq!(refused(&skipped), (Kind::Unread, at.as_str()), "{written}");
    }
}

#[test]
fn a_body_is_the_component_its_reference_names() {
    let components = format!(
        r#"{{"requestBodies": {{"Note": {{"required": true, "content": {{"application/json": {{"schema": {NOTE}}}}}}}}}}}"#
    );
    let (contract, skipped) = read(
        "post",
        &format!(r##""requestBody": {{"$ref": "#/components/requestBodies/Note"}}, {GONE}"##),
        &components,
    );
    assert_eq!(contract.operations()[0].body_type(), Some("PostNotesBody"));
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
    let (contract, skipped) = read(
        "post",
        &format!(r##""requestBody": {{"$ref": "#/components/requestBodies/Other"}}, {GONE}"##),
        &components,
    );
    assert_eq!(contract, Contract::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/post", "operation"),
            ("/paths/~1notes/post/requestBody", "reference"),
        ]
    );
    assert_eq!(
        refused(&skipped),
        (Kind::Unread, "/paths/~1notes/post/requestBody")
    );
}

#[test]
fn an_operation_the_contract_refuses_is_left_out_with_what_it_said() {
    let body = format!(
        r#""requestBody": {{"required": true, "content": {{"application/json": {{"schema": {NOTE}}}}}}}, {GONE}"#
    );
    let (contract, skipped) = read("get", &body, "{}");
    assert_eq!(named(&contract), Vec::<&str>::new());
    assert_eq!(places(&skipped), [("/paths/~1notes/get", "operation")]);
    assert_eq!(refused(&skipped), (Kind::Body, "get notes"));

    let (contract, skipped) = posting(
        r#"{"required": true, "content": {"application/json": {"schema": {"type": "array", "items": {"type": "string"}}}}}"#,
    );
    assert_eq!(named(&contract), Vec::<&str>::new());
    assert_eq!(places(&skipped), [("/paths/~1notes/post", "operation")]);
    assert_eq!(refused(&skipped), (Kind::Shape, "PostNotesBody"));
}

#[test]
fn a_path_that_is_no_template_leaves_its_operations_out() {
    let paths = format!(r#"{{"/notes/{{": {{"get": {{{GONE}}}, "x-of": 1}}}}"#);
    let (contract, skipped) = Contract::read_any(&document("3.1.0", &paths, "{}")).unwrap();
    assert_eq!(contract, Contract::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes~1{/get", "operation"),
            ("/paths/~1notes~1{/x-of", "unheld"),
        ]
    );
    assert_eq!(refused(&skipped), (Kind::Template, "/notes/{"));
    // The rest of a path is this workspace's, and no parameter of `OpenAPI`'s.
    let paths = format!(r#"{{"/files/{{+path}}": {{"get": {{{GONE}}}}}}}"#);
    let (contract, skipped) = Contract::read_any(&document("3.1.0", &paths, "{}")).unwrap();
    assert_eq!(contract, Contract::new());
    assert_eq!(refused(&skipped), (Kind::Template, "/files/{+path}"));
}

#[test]
fn an_operation_answers_on_each_status_of_success() {
    let (contract, skipped) = answering(&format!(
        r#""200": {}, "202": {{"description": "Taken."}}, "204": {{"description": "Gone.", "content": {{}}}}"#,
        note()
    ));
    let successes: Vec<(u16, Option<&str>, Form)> = contract.operations()[0]
        .successes()
        .iter()
        .map(|success| (success.status(), success.answer(), success.form()))
        .collect();
    assert_eq!(
        successes,
        [
            (200, Some("GetNotesAnswer200"), Form::Json),
            (202, None, Form::Json),
            (204, None, Form::Json),
        ]
    );
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn an_answer_alone_is_named_after_its_operation_alone() {
    let (contract, skipped) = answering(&format!(r#""299": {}"#, note()));
    let success = &contract.operations()[0].successes()[0];
    assert_eq!(
        (success.status(), success.answer()),
        (299, Some("GetNotesAnswer"))
    );
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_response_on_a_status_of_no_success_is_listed() {
    let (contract, skipped) = answering(&format!(
        r#""200": {}, "199": {{}}, "300": {{}}, "2XX": {{}}, "399": {{}}, "404": {{"description": "None."}},
        "600": {{}}, "default": {{"description": "Else."}}, "x-kind": 1"#,
        note()
    ));
    assert_eq!(contract.operations()[0].successes().len(), 1);
    assert_eq!(
        contract.operations()[0].refusals(),
        Vec::<crate::operation::Refusal>::new()
    );
    let responses = "/paths/~1notes/get/responses";
    let listed: Vec<String> = [
        "199", "300", "2XX", "399", "404", "600", "default", "x-kind",
    ]
    .iter()
    .map(|status| format!("{responses}/{status}"))
    .collect();
    let expected: Vec<(&str, &str)> = listed.iter().map(|at| (at.as_str(), "response")).collect();
    assert_eq!(places(&skipped), expected);
}

#[test]
fn a_response_of_a_problem_alone_names_its_codes_or_is_every_error_s() {
    let problem = |codes: &str| {
        format!(
            r#"{{"description": "A problem.", "content": {{"Application/Problem+JSON": {{"schema": {{"properties": {{"code": {{"enum": {codes}}}}}}}}}}}}}"#
        )
    };
    let (contract, skipped) = answering(&format!(
        r#""204": {{"description": "Gone."}}, "400": {}, "599": {}, "409": {}, "410": {}, "411": {},
        "default": {{"description": "A problem.", "content": {{"application/problem+json": {{}}}}}}"#,
        problem(r#"["BAD"]"#),
        problem(r#"["DOWN"]"#),
        problem(r#"["SHIPPED", "LOCKED"]"#),
        problem("[]"),
        problem(r#"["GONE", 3]"#),
    ));
    let refusals: Vec<(&str, u16)> = contract.operations()[0]
        .refusals()
        .iter()
        .map(|refusal| (refusal.code(), refusal.status()))
        .collect();
    assert_eq!(
        refusals,
        [
            ("BAD", 400),
            ("SHIPPED", 409),
            ("LOCKED", 409),
            ("DOWN", 599)
        ]
    );
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/responses/410", "response"),
            ("/paths/~1notes/get/responses/411", "response"),
        ]
    );
}

#[test]
fn a_problem_of_codes_on_a_status_of_no_error_is_listed_and_refuses_nothing() {
    let problem = r#"{"description": "A problem.", "content": {"application/problem+json": {"schema": {"properties": {"code": {"enum": ["MOVED"]}}}}}}"#;
    let (contract, skipped) = answering(&format!(
        r#""204": {{"description": "Gone."}}, "399": {problem}, "600": {problem}"#
    ));
    assert_eq!(
        contract.operations()[0].refusals(),
        Vec::<crate::operation::Refusal>::new()
    );
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/responses/399", "response"),
            ("/paths/~1notes/get/responses/600", "response"),
        ]
    );
}

#[test]
fn a_default_response_that_is_more_than_a_problem_is_listed() {
    let (_, skipped) = answering(
        r#""204": {"description": "Gone."},
        "default": {"description": "Else.", "content": {"application/problem+json": {}, "application/json": {}}}"#,
    );
    assert_eq!(
        places(&skipped),
        [("/paths/~1notes/get/responses/default", "response")]
    );
}

#[test]
fn an_operation_of_no_success_is_left_out() {
    let (contract, skipped) = answering(r#""404": {"description": "None."}"#);
    assert_eq!(contract, Contract::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get", "operation"),
            ("/paths/~1notes/get/responses/404", "response"),
        ]
    );
    assert_eq!(
        refused(&skipped),
        (Kind::Unread, "/paths/~1notes/get/responses")
    );

    let (contract, skipped) = read("get", r#""operationId": "listNotes""#, "{}");
    assert_eq!(contract, Contract::new());
    assert_eq!(refused(&skipped), (Kind::Unread, "/paths/~1notes/get"));
}

#[test]
fn a_response_is_the_component_its_reference_names() {
    let components = format!(r#"{{"responses": {{"Note": {}}}}}"#, note());
    let (contract, skipped) = read(
        "get",
        r##""responses": {"200": {"$ref": "#/components/responses/Note"}, "201": {"$ref": "#/components/responses/Other"}}"##,
        &components,
    );
    let success = &contract.operations()[0].successes()[0];
    assert_eq!(
        (success.status(), success.answer()),
        (200, Some("GetNotesAnswer"))
    );
    assert_eq!(contract.operations()[0].successes().len(), 1);
    assert_eq!(
        places(&skipped),
        [("/paths/~1notes/get/responses/201", "reference")]
    );
}

#[test]
fn what_else_a_response_says_is_listed() {
    let (_, skipped) =
        answering(r#""200": {"description": "Done.", "headers": {}, "links": {}, "x-of": 1}"#);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get/responses/200/headers", "unheld"),
            ("/paths/~1notes/get/responses/200/links", "unheld"),
            ("/paths/~1notes/get/responses/200/x-of", "unheld"),
        ]
    );
}

#[test]
fn an_answer_is_json_before_a_stream_and_a_stream_before_a_file() {
    let content = |media: &[&str]| {
        let each: Vec<String> = media
            .iter()
            .map(|media| format!(r#""{media}": {{"schema": {NOTE}}}"#))
            .collect();
        format!(
            r#""200": {{"description": "It.", "content": {{{}}}}}"#,
            each.join(",")
        )
    };
    let form = |media: &[&str]| {
        let (contract, skipped) = answering(&content(media));
        let success = contract.operations()[0].successes()[0].clone();
        let listed: Vec<String> = skipped
            .iter()
            .map(|part| format!("{} {}", part.kind(), part.at()))
            .collect();
        (success.form(), success.answer().is_some(), listed)
    };
    let at = "/paths/~1notes/get/responses/200/content";
    let (events, file, text) = (
        "text/event-stream",
        "application/octet-stream",
        "text/plain",
    );
    assert_eq!(
        form(&[file, events, "application/json", text]),
        (
            Form::Json,
            true,
            vec![
                format!("media_type {at}/application~1octet-stream"),
                format!("media_type {at}/text~1event-stream"),
                format!("media_type {at}/text~1plain"),
            ]
        )
    );
    assert_eq!(
        form(&[file, "Text/Event-Stream", text]),
        (
            Form::Events,
            true,
            vec![
                format!("media_type {at}/application~1octet-stream"),
                format!("media_type {at}/text~1plain"),
            ]
        )
    );
    assert_eq!(
        form(&[text, "application/octet-stream; q=1"]),
        (
            Form::File(Held::Memory),
            false,
            vec![
                format!("media_type {at}/text~1plain"),
                format!("unheld {at}/application~1octet-stream; q=1/schema"),
            ]
        )
    );
}

#[test]
fn a_file_is_held_in_memory_or_streamed_and_says_no_more_than_bytes() {
    let file = |media: &str| {
        let (contract, skipped) = answering(&format!(
            r#""200": {{"description": "It.", "content": {{"application/octet-stream": {media}}}}}"#
        ));
        let form = contract.operations()[0].successes()[0].form();
        (form, places(&skipped).len())
    };
    assert_eq!(file("{}"), (Form::File(Held::Memory), 0));
    assert_eq!(
        file(r#"{"x-streamed": true}"#),
        (Form::File(Held::Stream), 0)
    );
    assert_eq!(
        file(r#"{"x-streamed": false}"#),
        (Form::File(Held::Memory), 0)
    );
    assert_eq!(
        file(r#"{"x-streamed": "true"}"#),
        (Form::File(Held::Memory), 0)
    );
    assert_eq!(file(r#"{"schema": {}}"#), (Form::File(Held::Memory), 0));
    assert_eq!(
        file(r#"{"schema": {"type": "string", "format": "binary"}}"#),
        (Form::File(Held::Memory), 0)
    );
    assert_eq!(
        file(
            r#"{"schema": {"type": "string", "contentMediaType": "image/png", "contentEncoding": "binary"}}"#
        ),
        (Form::File(Held::Memory), 0)
    );

    let (_, skipped) = answering(
        r#""200": {"description": "It.", "content": {"application/octet-stream": {"schema": {"type": "object"}, "example": 1}}}"#,
    );
    let media = "/paths/~1notes/get/responses/200/content/application~1octet-stream";
    assert_eq!(
        places(&skipped),
        [
            (format!("{media}/schema").as_str(), "unheld"),
            (format!("{media}/example").as_str(), "unheld"),
        ]
    );
    let (_, skipped) = answering(
        r#""200": {"description": "It.", "content": {"application/octet-stream": {"schema": {"type": "string", "maxLength": 5}}}}"#,
    );
    assert_eq!(
        places(&skipped),
        [(format!("{media}/schema").as_str(), "unheld")]
    );
}

#[test]
fn a_stream_or_a_file_beside_another_success_leaves_its_operation_out() {
    for media in ["text/event-stream", "application/octet-stream"] {
        let (contract, skipped) = answering(&format!(
            r#""200": {{"description": "It.", "content": {{"{media}": {{"schema": {NOTE}}}}}}}, "202": {{"description": "Taken."}}"#
        ));
        assert_eq!(contract, Contract::new(), "{media}");
        assert_eq!(
            refused(&skipped),
            (Kind::Unread, "/paths/~1notes/get/responses/200"),
            "{media}"
        );
    }
}

#[test]
fn an_answer_of_json_or_of_events_that_has_no_schema_leaves_its_operation_out() {
    let content = "/paths/~1notes/get/responses/200/content";
    for (written, at) in [
        (
            r#"{"application/json": {}}"#,
            format!("{content}/application~1json"),
        ),
        (
            r#"{"text/event-stream": {}}"#,
            format!("{content}/text~1event-stream"),
        ),
    ] {
        let (contract, skipped) = answering(&format!(
            r#""200": {{"description": "It.", "content": {written}}}"#
        ));
        assert_eq!(contract, Contract::new(), "{written}");
        assert_eq!(refused(&skipped), (Kind::Unread, at.as_str()), "{written}");
    }
}

#[test]
fn a_type_written_in_place_of_an_operation_left_out_is_no_type_of_the_contract() {
    let (contract, skipped) = read(
        "post",
        &format!(
            r#""requestBody": {{"required": true, "content": {{"application/json": {{"schema": {NOTE}}}}}}},
            "responses": {{"404": {{}}}}"#
        ),
        "{}",
    );
    assert_eq!(contract, Contract::new());
    assert_eq!(contract.types().count(), 0);
    assert_eq!(skipped.len(), 2);
}

#[test]
fn a_type_written_in_place_is_the_component_of_its_name_where_they_are_one_schema() {
    let components = r#"{"schemas": {"GetNotesAnswer": {"type": "object", "properties": {"text": {"type": "string"}}}}}"#;
    let (contract, skipped) = read(
        "get",
        &format!(r#""responses": {{"200": {}}}"#, note()),
        components,
    );
    assert_eq!(
        contract.operations()[0].successes()[0].answer(),
        Some("GetNotesAnswer")
    );
    assert_eq!(contract.types().count(), 1);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());

    let other = r#"{"schemas": {"GetNotesAnswer": {"type": "object"}}}"#;
    let (contract, skipped) = read(
        "get",
        &format!(r#""responses": {{"200": {}}}"#, note()),
        other,
    );
    assert_eq!(named(&contract), Vec::<&str>::new());
    assert_eq!(contract.types().count(), 1);
    assert_eq!(refused(&skipped), (Kind::Conflict, "GetNotesAnswer"));
}

#[test]
fn a_reference_that_names_no_component_is_a_schema_written_in_place() {
    let (contract, skipped) = answering(
        r##""200": {"description": "It.", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/"}}}}"##,
    );
    assert_eq!(contract, Contract::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get", "operation"),
            (
                "/paths/~1notes/get/responses/200/content/application~1json/schema/$ref",
                "reference"
            ),
        ]
    );
    assert_eq!(refused(&skipped), (Kind::Reference, "GetNotesAnswer"));
}

#[test]
fn what_stands_beside_a_reference_to_a_type_is_listed_in_3_0() {
    let schema = r##"{"$ref": "#/components/schemas/Note", "description": "A note."}"##;
    let paths = format!(
        r#"{{"/notes": {{"get": {{"responses": {{"200": {{"description": "It.", "content": {{"application/json": {{"schema": {schema}}}}}}}}}}}}}}}"#
    );
    let components = format!(r#"{{"schemas": {{"Note": {NOTE}}}}}"#);
    let (contract, skipped) = Contract::read_any(&document("3.0.3", &paths, &components)).unwrap();
    assert_eq!(
        contract.operations()[0].successes()[0].answer(),
        Some("Note")
    );
    assert_eq!(
        places(&skipped),
        [(
            "/paths/~1notes/get/responses/200/content/application~1json/schema/description",
            "keyword"
        )]
    );
}

#[test]
fn an_answer_beside_a_problem_that_names_its_codes_is_listed() {
    let problem =
        r#""application/problem+json": {"schema": {"properties": {"code": {"enum": ["TAKEN"]}}}}"#;
    let (contract, skipped) = answering(&format!(
        r#""200": {}, "409": {{"description": "Taken.", "content": {{"application/json": {{}}, {problem}}}}}"#,
        note()
    ));
    let operation = &contract.operations()[0];
    assert_eq!(operation.refusals()[0].code(), "TAKEN");
    assert_eq!(operation.declined(), []);
    assert_eq!(
        places(&skipped),
        [(
            "/paths/~1notes/get/responses/409/content/application~1json",
            "media_type"
        )]
    );
}
