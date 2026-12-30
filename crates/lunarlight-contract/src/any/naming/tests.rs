use super::*;

#[test]
fn a_name_is_made_of_the_method_and_the_words_of_the_path() {
    assert_eq!(made(Method::Get, "/notes/{id}"), "get notes by id");
    assert_eq!(
        made(Method::Post, "/user-profiles/{userId}/avatar.png"),
        "post user profiles by user id avatar png"
    );
    assert_eq!(made(Method::Delete, "/Notes"), "delete notes");
}

#[test]
fn a_path_of_no_word_is_the_root() {
    assert_eq!(made(Method::Get, "/"), "get root");
    assert_eq!(made(Method::Put, "/~/"), "put root");
}

#[test]
fn an_operation_keeps_an_id_no_other_has() {
    let names = names(&[
        (Some("listNotes"), Method::Get, "/notes"),
        (Some("create_note"), Method::Post, "/notes"),
    ]);
    assert_eq!(names, ["listNotes", "create_note"]);
}

#[test]
fn an_operation_of_no_id_is_named_from_its_method_and_path() {
    let names = names(&[
        (None, Method::Get, "/notes/{id}"),
        (None, Method::Delete, "/notes/{id}"),
    ]);
    assert_eq!(names, ["get notes by id", "delete notes by id"]);
}

#[test]
fn operations_that_share_an_id_are_each_named_from_method_and_path() {
    let names = names(&[
        (Some("notes"), Method::Get, "/notes"),
        (Some("showNote"), Method::Get, "/notes/{id}"),
        (Some("notes"), Method::Post, "/notes"),
    ]);
    assert_eq!(names, ["get notes", "showNote", "post notes"]);
}

#[test]
fn an_id_shared_takes_no_name_from_the_names_made() {
    let names = names(&[
        (Some("getNotes"), Method::Get, "/notes"),
        (Some("getNotes"), Method::Get, "/other"),
    ]);
    assert_eq!(names, ["get notes", "get other"]);
}

#[test]
fn ids_that_read_alike_are_one_id() {
    let names = names(&[
        (Some("list_notes"), Method::Get, "/notes"),
        (Some("listNotes"), Method::Get, "/all"),
    ]);
    assert_eq!(names, ["get notes", "get all"]);
}

#[test]
fn an_id_no_client_can_write_is_passed_over() {
    let names = names(&[
        (Some("constructor"), Method::Get, "/made"),
        (Some("--"), Method::Get, "/dashes"),
        (Some(""), Method::Get, "/empty"),
    ]);
    assert_eq!(names, ["get made", "get dashes", "get empty"]);
}

#[test]
fn names_made_alike_are_numbered_in_the_order_of_the_document() {
    let names = names(&[
        (None, Method::Get, "/a-b"),
        (None, Method::Get, "/a/b"),
        (None, Method::Post, "/a/b"),
        (None, Method::Get, "/a_b"),
    ]);
    assert_eq!(names, ["get a b", "get a b 2", "post a b", "get a b 3"]);
}

#[test]
fn a_name_made_gives_way_to_an_id_kept_wherever_it_is_written() {
    let names = names(&[
        (None, Method::Get, "/notes"),
        (Some("getNotes"), Method::Get, "/other"),
    ]);
    assert_eq!(names, ["get notes 2", "getNotes"]);
}

#[test]
fn a_number_is_passed_over_where_a_path_made_its_name_already() {
    let names = names(&[
        (None, Method::Get, "/a/2"),
        (None, Method::Get, "/a"),
        (None, Method::Get, "/a."),
        (None, Method::Get, "/a-"),
    ]);
    assert_eq!(names, ["get a 2", "get a", "get a 3", "get a 4"]);
}

#[test]
fn one_document_is_always_named_alike() {
    let operations = [
        (Some("x"), Method::Get, "/x"),
        (Some("X"), Method::Get, "/y"),
        (None, Method::Get, "/get-x"),
        (None, Method::Get, "/x"),
    ];
    assert_eq!(names(&operations), names(&operations));
    assert_eq!(
        names(&operations),
        ["get x", "get y", "get get x", "get x 2"]
    );
}
