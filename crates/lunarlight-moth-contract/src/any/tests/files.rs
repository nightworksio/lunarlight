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
