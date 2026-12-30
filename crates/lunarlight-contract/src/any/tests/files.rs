use super::*;

/// The one success of `GET /notes` that answers `content` on `200`, where
/// its operation is kept, and what is skipped.
fn answering(content: &str) -> (Contract, Vec<Skipped>) {
    read(
        "get",
        &format!(r#""responses": {{"200": {{"description": "It.", "content": {content}}}}}"#),
        "{}",
    )
}

/// How the one operation of `contract` answers: in which form, and with
/// a file of which content type.
fn filed(contract: &Contract) -> (Form, Option<&str>) {
    let success = &contract.operations()[0].successes()[0];
    assert_eq!(success.answer(), None);
    (success.form(), success.content_type())
}

#[test]
fn an_answer_of_another_media_type_alone_is_a_file_of_that_content_type() {
    for (written, media) in [
        ("image/png", Some("image/png")),
        ("text/plain", Some("text/plain")),
        ("application/pdf", Some("application/pdf")),
        ("Text/Plain; charset=utf-8", Some("text/plain")),
        ("image/*", Some("image/*")),
        ("application/octet-stream", None),
        ("*/*", None),
    ] {
        let (contract, skipped) = answering(&format!(r#"{{"{written}": {{}}}}"#));
        assert_eq!(
            filed(&contract),
            (Form::File(Held::Memory), media),
            "{written}"
        );
        assert!(skipped.is_empty(), "{written}: {:?}", places(&skipped));
    }
}

#[test]
fn a_file_of_a_content_type_is_streamed_where_the_document_says_so() {
    let (contract, skipped) = answering(r#"{"application/pdf": {"x-streamed": true}}"#);
    assert_eq!(
        filed(&contract),
        (Form::File(Held::Stream), Some("application/pdf"))
    );
    assert!(skipped.is_empty(), "{:?}", places(&skipped));

    // What it says beside is listed, as of the bytes of anything.
    let (contract, skipped) =
        answering(r#"{"text/plain": {"schema": {"type": "string"}, "example": "a note"}}"#);
    assert_eq!(
        filed(&contract),
        (Form::File(Held::Memory), Some("text/plain"))
    );
    assert_eq!(
        places(&skipped),
        [(
            "/paths/~1notes/get/responses/200/content/text~1plain/example",
            "unheld"
        )]
    );
}

#[test]
fn a_file_is_of_the_first_content_type_where_none_is_the_bytes_of_anything() {
    let at = "/paths/~1notes/get/responses/200/content";
    let (contract, skipped) = answering(r#"{"image/png": {}, "image/jpeg": {}}"#);
    assert_eq!(
        filed(&contract),
        (Form::File(Held::Memory), Some("image/png"))
    );
    assert_eq!(
        places(&skipped),
        [(format!("{at}/image~1jpeg").as_str(), "media_type")]
    );

    let (contract, skipped) = answering(r#"{"image/png": {}, "application/octet-stream": {}}"#);
    assert_eq!(filed(&contract), (Form::File(Held::Memory), None));
    assert_eq!(
        places(&skipped),
        [(format!("{at}/image~1png").as_str(), "media_type")]
    );
}

#[test]
fn json_beside_another_media_type_is_read_as_json() {
    let (contract, skipped) = answering(
        r#"{"image/png": {}, "application/json": {"schema": {"type": "object", "properties": {"text": {"type": "string"}}}}}"#,
    );
    let success = &contract.operations()[0].successes()[0];
    assert_eq!(
        (success.form(), success.answer(), success.content_type()),
        (Form::Json, Some("GetNotesAnswer"), None)
    );
    assert_eq!(
        places(&skipped),
        [(
            "/paths/~1notes/get/responses/200/content/image~1png",
            "media_type"
        )]
    );
}

#[test]
fn a_media_type_that_is_no_type_and_subtype_leaves_its_operation_out() {
    for written in ["picture", "image/", "/png", "image/p ng", "a/b/c"] {
        let (contract, skipped) = answering(&format!(r#"{{"{written}": {{}}}}"#));
        assert_eq!(contract, Contract::new(), "{written}");
        assert_eq!(refused(&skipped), (Kind::Media, written), "{written}");
        assert_eq!(
            places(&skipped),
            [("/paths/~1notes/get", "operation")],
            "{written}"
        );
    }
}

#[test]
fn a_body_of_another_media_type_alone_leaves_its_operation_out() {
    let (contract, skipped) = read(
        "post",
        &format!(
            r#""requestBody": {{"required": true, "content": {{"image/png": {{}}}}}}, {GONE}"#
        ),
        "{}",
    );
    assert_eq!(contract, Contract::new());
    assert_eq!(
        refused(&skipped),
        (Kind::Unread, "/paths/~1notes/post/requestBody/content")
    );
}

#[test]
fn content_of_no_media_type_is_no_answer() {
    let (contract, skipped) = answering("{}");
    let success = &contract.operations()[0].successes()[0];
    assert_eq!(
        (success.form(), success.answer(), success.content_type()),
        (Form::Json, None, None)
    );
    assert!(skipped.is_empty(), "{:?}", places(&skipped));
}

/// The contract of `POST /notes` that reads a body of `content`, and what
/// is skipped.
fn sending(content: &str) -> (Contract, Vec<Skipped>) {
    read(
        "post",
        &format!(r#""requestBody": {{"required": true, "content": {content}}}, {GONE}"#),
        "{}",
    )
}

#[test]
fn an_answer_of_a_media_type_of_the_suffix_json_is_json_and_no_file() {
    let at = "/paths/~1notes/get/responses/200/content";
    for (written, pointer) in [
        ("application/vnd.api+json", "application~1vnd.api+json"),
        ("application/hal+json", "application~1hal+json"),
        ("application/problem+json", "application~1problem+json"),
        (
            "Application/Vnd.Api+JSON; charset=utf-8",
            "Application~1Vnd.Api+JSON; charset=utf-8",
        ),
    ] {
        let (contract, skipped) = answering(&format!(
            r#"{{"{written}": {{"schema": {{"type": "object", "properties": {{"text": {{"type": "string"}}}}}}}}}}"#
        ));
        let success = &contract.operations()[0].successes()[0];
        assert_eq!(
            (success.form(), success.answer(), success.content_type()),
            (Form::Json, Some("GetNotesAnswer"), None),
            "{written}"
        );
        // It is kept, and said to be sent as `application/json`.
        assert_eq!(
            places(&skipped),
            [(format!("{at}/{pointer}").as_str(), "sent_as_json")],
            "{written}"
        );
        assert!(skipped[0].reason().narrows(), "{written}");
    }
    // One that only ends alike is a file.
    let (contract, skipped) = answering(r#"{"application/json-seq": {}, "text/xjson": {}}"#);
    assert_eq!(
        filed(&contract),
        (Form::File(Held::Memory), Some("application/json-seq"))
    );
    assert_eq!(
        places(&skipped),
        [(format!("{at}/text~1xjson").as_str(), "media_type")]
    );
}

#[test]
fn json_is_read_before_a_media_type_of_the_suffix_and_the_first_of_the_suffix_before_a_file() {
    let at = "/paths/~1notes/get/responses/200/content";
    let schema = r#"{"schema": {"type": "object", "properties": {"text": {"type": "string"}}}}"#;
    let (contract, skipped) = answering(&format!(
        r#"{{"application/vnd.api+json": {{}}, "application/json": {schema}}}"#
    ));
    assert_eq!(contract.operations()[0].successes()[0].form(), Form::Json);
    assert_eq!(
        places(&skipped),
        [(
            format!("{at}/application~1vnd.api+json").as_str(),
            "media_type"
        )]
    );

    let (contract, skipped) = answering(&format!(
        r#"{{"image/png": {{}}, "application/hal+json": {schema}, "application/vnd.api+json": {{}}}}"#
    ));
    let success = &contract.operations()[0].successes()[0];
    assert_eq!(
        (success.form(), success.answer()),
        (Form::Json, Some("GetNotesAnswer"))
    );
    assert_eq!(
        places(&skipped),
        [
            (format!("{at}/image~1png").as_str(), "media_type"),
            (
                format!("{at}/application~1hal+json").as_str(),
                "sent_as_json"
            ),
            (
                format!("{at}/application~1vnd.api+json").as_str(),
                "media_type"
            ),
        ]
    );

    // JSON of no schema leaves its operation out, as `application/json` does.
    let (contract, skipped) = answering(r#"{"application/vnd.api+json": {}}"#);
    assert_eq!(contract, Contract::new());
    assert_eq!(
        refused(&skipped),
        (
            Kind::Unread,
            format!("{at}/application~1vnd.api+json").as_str()
        )
    );
}

#[test]
fn a_body_of_a_media_type_of_the_suffix_json_is_read_as_json() {
    let at = "/paths/~1notes/post/requestBody/content";
    let (contract, skipped) = sending(
        r#"{"application/vnd.api+json": {"schema": {"type": "object", "properties": {"text": {"type": "string"}}}}}"#,
    );
    let operation = &contract.operations()[0];
    assert_eq!(
        (operation.body_type(), operation.body_is_list()),
        (Some("PostNotesBody"), false)
    );
    assert_eq!(
        places(&skipped),
        [(
            format!("{at}/application~1vnd.api+json").as_str(),
            "sent_as_json"
        )]
    );

    // `application/json` is the one read where the body has it.
    let (contract, skipped) = sending(
        r#"{"application/vnd.api+json": {}, "application/json": {"schema": {"type": "object", "properties": {"text": {"type": "string"}}}}}"#,
    );
    assert_eq!(contract.operations()[0].body_type(), Some("PostNotesBody"));
    assert_eq!(
        places(&skipped),
        [(
            format!("{at}/application~1vnd.api+json").as_str(),
            "media_type"
        )]
    );
}
