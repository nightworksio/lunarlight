use lunarlight_typed::Typed;

use super::*;
use crate::carrier::Carrier;
use crate::delivery::Delivery;
use crate::format::Formats;
use crate::operation::Held;
use crate::testing::{Kinds, NewNote, Note, Shape, notes};

/// A type of the name and the schema it is given.
macro_rules! typed {
    ($ty:ident, $name:literal, $schema:literal) => {
        struct $ty;

        impl Typed for $ty {
            const NAME: &str = $name;
            const SCHEMA: &str = $schema;
        }
    };
}

typed!(
    Page,
    "Page",
    r#"{"type": "object", "properties": {"size": {"type": "integer"}}, "required": ["size"]}"#
);
typed!(
    PageLess,
    "Page",
    r#"{"type": "object", "properties": {"size": {"type": "integer"}}}"#
);
typed!(
    PageMore,
    "Page",
    r#"{"type": "object", "properties": {"size": {"type": "integer"}, "at": {"type": "integer"}}, "required": ["size", "at"]}"#
);
typed!(
    Other,
    "Other",
    r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#
);

/// The contract of `operations`.
fn contract(operations: impl IntoIterator<Item = Operation>) -> Contract {
    operations
        .into_iter()
        .try_fold(Contract::new(), Contract::with)
        .unwrap()
}

/// Each change from `before` to `after`, as its place, its name and
/// whether it breaks.
fn changes(before: &Contract, after: &Contract) -> Vec<(String, &'static str, bool)> {
    diff(before, after)
        .differences()
        .iter()
        .map(|difference| {
            (
                difference.at.clone(),
                difference.change.name(),
                difference.breaks,
            )
        })
        .collect()
}

/// A change, as [`changes`] writes it.
fn change(at: &str, name: &'static str, breaks: bool) -> (String, &'static str, bool) {
    (at.to_owned(), name, breaks)
}

#[test]
fn a_contract_compared_with_itself_holds_and_changes_nothing() {
    let diff = diff(&notes(), &notes());
    assert_eq!(diff.differences().len(), 0);
    assert_eq!(diff.breaking().count(), 0);
    assert_eq!(diff.holds(), Ok(()));
    assert_eq!(
        super::diff(&Contract::new(), &Contract::new()),
        Diff::default()
    );
}

#[test]
fn an_operation_taken_out_breaks_and_one_added_does_not() {
    let before = contract([Operation::delete("forget", "/notes/{id}")]);
    let after = contract([Operation::delete("forget", "/pages/{id}")]);
    assert_eq!(
        changes(&before, &after),
        [
            change("DELETE /notes/{id}", "removed", true),
            change("DELETE /pages/{id}", "added", false),
        ]
    );
}

#[test]
fn a_name_a_parameter_s_name_and_a_status_change_breaks_none() {
    let before = contract([Operation::get("show", "/notes/{id}").answers::<Note>(200)]);
    let after = contract([Operation::get("read", "/notes/{note}").answers::<Note>(203)]);
    assert_eq!(
        changes(&before, &after),
        [
            change("GET /notes/{id}", "renamed", false),
            change("GET /notes/{id} answer", "status_changed", false),
        ]
    );
    let cased = contract([Operation::get("Show", "/notes/{id}").answers::<Note>(200)]);
    assert_eq!(changes(&before, &cased), Vec::<(String, &str, bool)>::new());
    // `list v 2` read back from its operationId, `listV2`, is one name.
    let spaced = contract([Operation::get("list v 2", "/v2")]);
    let read = contract([Operation::get("listV2", "/v2")]);
    assert_eq!(changes(&spaced, &read), Vec::<(String, &str, bool)>::new());
}

#[test]
fn a_body_breaks_where_it_comes_to_be_read_or_changes_its_type() {
    let none = contract([Operation::post("write", "/notes")]);
    let new = contract([Operation::post("write", "/notes").body::<NewNote>()]);
    let other = contract([Operation::post("write", "/notes").body::<Other>()]);
    assert_eq!(
        changes(&none, &new)[0],
        change("POST /notes body", "body_added", true)
    );
    assert_eq!(
        changes(&new, &none)[0],
        change("POST /notes body", "body_removed", false)
    );
    assert_eq!(
        changes(&new, &other)[0],
        change("POST /notes body", "body_retyped", true)
    );
}

#[test]
fn an_answer_breaks_where_it_comes_to_be_nothing_or_changes_its_type() {
    let nothing = contract([Operation::get("show", "/notes/{id}").answers_nothing(200)]);
    let note = contract([Operation::get("show", "/notes/{id}").answers::<Note>(200)]);
    let other = contract([Operation::get("show", "/notes/{id}").answers::<Other>(200)]);
    let at = "GET /notes/{id} answer";
    assert_eq!(
        changes(&nothing, &note)[0],
        change(at, "answer_added", false)
    );
    assert_eq!(
        changes(&note, &nothing)[0],
        change(at, "answer_removed", true)
    );
    assert_eq!(
        changes(&note, &other)[0],
        change(at, "answer_retyped", true)
    );
}

#[test]
fn a_status_of_several_breaks_where_it_comes_to_be_answered_and_each_answer_is_judged_alone() {
    let show = || Operation::post("show", "/notes/{id}");
    let one = contract([show().answers::<Note>(200)]);
    let several = contract([show().answers::<Note>(200).answers::<Other>(202)]);
    let at = |status: u16| format!("POST /notes/{{id}} answer {status}");
    // What changed of the operation, and not of its types.
    let changes = |before: &Contract, after: &Contract| {
        let mut found = changes(before, after);
        found.retain(|(at, _, _)| at.starts_with("POST"));
        found
    };
    assert_eq!(
        changes(&one, &several),
        [change(&at(202), "status_added", true)]
    );
    assert_eq!(
        changes(&several, &one),
        [change(&at(202), "status_removed", false)]
    );
    let retyped = contract([show().answers::<Other>(200).answers_nothing(202)]);
    assert_eq!(
        changes(&several, &retyped),
        [
            change(&at(200), "answer_retyped", true),
            change(&at(202), "answer_removed", true),
        ]
    );
    assert_eq!(
        changes(&retyped, &several),
        [
            change(&at(200), "answer_retyped", true),
            change(&at(202), "answer_added", false),
        ]
    );
    // A status of one success, moved, is taken by any client of it, and is
    // no change of several.
    let moved = contract([show().answers::<Note>(201)]);
    assert_eq!(
        changes(&one, &moved),
        [change("POST /notes/{id} answer", "status_changed", false)]
    );
}

#[test]
fn a_type_answered_on_any_status_is_judged_as_one_a_client_reads() {
    let before = contract([Operation::post("show", "/notes/{id}")
        .answers_nothing(200)
        .answers::<Page>(202)]);
    let after = contract([Operation::post("show", "/notes/{id}")
        .answers_nothing(200)
        .answers::<PageMore>(202)]);
    assert_eq!(
        changes(&before, &after),
        [change("Page.at", "added", false)]
    );
    let less = contract([Operation::post("show", "/notes/{id}")
        .answers_nothing(200)
        .answers::<PageLess>(202)]);
    assert_eq!(
        changes(&before, &less),
        [change("Page.size", "now_optional", true)]
    );
}

#[test]
fn a_query_breaks_where_it_comes_to_be_given_once_and_not_where_it_comes_to_be_repeated() {
    let once = contract([Operation::get("find", "/notes").query("tag", false)]);
    let repeated = contract([Operation::get("find", "/notes").query_repeated("tag", false)]);
    let at = "GET /notes ?tag";
    assert_eq!(
        changes(&once, &repeated),
        [change(at, "query_repeated", false)]
    );
    assert_eq!(changes(&repeated, &once), [change(at, "query_once", true)]);
    let required = contract([Operation::get("find", "/notes").query_repeated("tag", true)]);
    assert_eq!(
        changes(&once, &required),
        [
            change(at, "query_repeated", false),
            change(at, "query_required", true)
        ]
    );
}

#[test]
fn a_query_breaks_where_it_comes_to_be_required() {
    let base = Operation::get("list", "/notes");
    let before = contract([base
        .clone()
        .query("a", false)
        .query("b", true)
        .query("c", false)
        .query("d", true)]);
    let after = contract([base
        .query("a", true)
        .query("b", false)
        .query("d", true)
        .query("e", true)
        .query("f", false)]);
    assert_eq!(
        changes(&before, &after),
        [
            change("GET /notes ?a", "query_required", true),
            change("GET /notes ?b", "query_optional", false),
            change("GET /notes ?c", "query_removed", false),
            change("GET /notes ?e", "query_added", true),
            change("GET /notes ?f", "query_added", false),
        ]
    );
}

#[test]
fn a_type_s_change_breaks_by_whether_a_client_writes_or_reads_it() {
    let written = |page: Operation| contract([page]);
    let sent = written(Operation::post("count", "/pages").body::<Page>());
    let sent_less = written(Operation::post("count", "/pages").body::<PageLess>());
    let sent_more = written(Operation::post("count", "/pages").body::<PageMore>());
    // A field that comes to be left out breaks a reader alone; one that
    // comes to be required, a writer alone.
    assert_eq!(
        changes(&sent, &sent_less),
        [change("Page.size", "now_optional", false)]
    );
    assert_eq!(
        changes(&sent, &sent_more),
        [change("Page.at", "added", true)]
    );
    let read = written(Operation::get("count", "/pages").answers::<Page>(200));
    let read_less = written(Operation::get("count", "/pages").answers::<PageLess>(200));
    let read_more = written(Operation::get("count", "/pages").answers::<PageMore>(200));
    assert_eq!(
        changes(&read, &read_less),
        [change("Page.size", "now_optional", true)]
    );
    assert_eq!(
        changes(&read, &read_more),
        [change("Page.at", "added", false)]
    );
}

#[test]
fn a_type_reached_through_another_is_judged_as_the_one_that_names_it() {
    typed!(
        OwnerLess,
        "Owner",
        r#"{"type": "object", "properties": {"id": {"type": "integer"}}, "required": ["id"]}"#
    );
    typed!(
        NoteOfOwner,
        "Note",
        r##"{"type": "object", "properties": {"owner": {"$ref": "#/$defs/Owner"}}}"##
    );
    struct NoteOfLess;
    impl Typed for NoteOfLess {
        const NAME: &str = "Note";
        const SCHEMA: &str = NoteOfOwner::SCHEMA;
        fn uses(types: &mut lunarlight_typed::Types) {
            types.add::<OwnerLess>();
        }
    }
    let before = contract([Operation::get("show", "/notes/{id}").answers::<Note>(200)]);
    let after = contract([Operation::get("show", "/notes/{id}").answers::<NoteOfLess>(200)]);
    let found = changes(&before, &after);
    assert!(
        found.contains(&change("Owner.id", "retyped", true)),
        "{found:?}"
    );
    assert!(
        found.contains(&change("Note.text", "removed", true)),
        "{found:?}"
    );
}

#[test]
fn a_type_no_operation_reaches_breaks_none() {
    let before = contract([
        Operation::get("show", "/notes/{id}").answers::<Note>(200),
        Operation::get("count", "/pages").answers::<Page>(200),
    ]);
    let after = contract([
        Operation::get("show", "/notes/{id}").answers::<Note>(200),
        Operation::get("count", "/pages").answers::<PageLess>(200),
    ]);
    assert_eq!(
        changes(&before, &after),
        [change("Page.size", "now_optional", true)]
    );
    let unused = contract([Operation::delete("forget", "/notes/{id}")])
        .taking(
            &{
                let mut types = lunarlight_typed::Types::default();
                types.add::<Page>();
                types
            },
            Formats::Known,
        )
        .unwrap();
    let unused_less = contract([Operation::delete("forget", "/notes/{id}")])
        .taking(
            &{
                let mut types = lunarlight_typed::Types::default();
                types.add::<PageLess>();
                types
            },
            Formats::Known,
        )
        .unwrap();
    assert_eq!(
        changes(&unused, &unused_less),
        [change("Page.size", "now_optional", false)]
    );
}

#[test]
fn every_type_of_a_contract_of_none_before_is_added_and_after_removed() {
    let none = contract([Operation::delete("forget", "/notes/{id}")]);
    let shaped = contract([
        Operation::delete("forget", "/notes/{id}"),
        Operation::put("draw", "/shapes").body::<Shape>(),
    ]);
    assert_eq!(
        changes(&none, &shaped),
        [
            change("PUT /shapes", "added", false),
            change("Shape", "added", false)
        ]
    );
    assert_eq!(
        changes(&shaped, &none),
        [
            change("PUT /shapes", "removed", true),
            change("Shape", "removed", true)
        ]
    );
}

#[test]
fn a_diff_that_breaks_fails_with_each_change_that_does() {
    let before = notes();
    let after = contract([Operation::get("show note", "/notes/{id}").answers::<Note>(200)]);
    let diff = diff(&before, &after);
    let breaking = diff.holds().unwrap_err();
    assert_eq!(breaking.kind(), "breaking");
    let at: Vec<&str> = breaking
        .differences()
        .iter()
        .map(|difference| difference.at.as_str())
        .collect();
    assert_eq!(
        at,
        [
            "POST /notes",
            "DELETE /notes/{id}",
            "PUT /shapes/{name}:draw",
            "NewNote",
            "Shape"
        ]
    );
    assert_eq!(diff.breaking().count(), 5);
    assert_eq!(diff.differences().len(), 6);
    assert_eq!(
        breaking.to_string(),
        "the contract breaks a client in 5 places, the first at POST /notes (removed)"
    );
    assert_eq!(
        lunarlight_said::Says::said(&breaking).json(),
        concat!(
            r#"{"id":"contract.breaking.first","arguments":{"what":"#,
            r#"{"id":"contract.breaking.places","arguments":{"places":5}},"#,
            r#""where":null,"change":"removed"}}"#
        )
    );
    let differences = Vec::new();
    assert_eq!(
        Breaking { differences }.to_string(),
        "the contract breaks a client in 0 places"
    );
}

#[test]
fn each_change_is_named() {
    let named = [
        (Change::Added, "added"),
        (Change::Removed, "removed"),
        (Change::Renamed, "renamed"),
        (Change::BodyAdded, "body_added"),
        (Change::BodyRemoved, "body_removed"),
        (Change::BodyRetyped, "body_retyped"),
        (Change::AnswerAdded, "answer_added"),
        (Change::AnswerRemoved, "answer_removed"),
        (Change::AnswerRetyped, "answer_retyped"),
        (Change::BodyListChanged, "body_list_changed"),
        (Change::AnswerListChanged, "answer_list_changed"),
        (Change::StatusChanged, "status_changed"),
        (Change::StatusAdded, "status_added"),
        (Change::StatusRemoved, "status_removed"),
        (Change::QueryAdded, "query_added"),
        (Change::QueryRemoved, "query_removed"),
        (Change::QueryRequired, "query_required"),
        (Change::QueryOptional, "query_optional"),
        (Change::QueryRepeated, "query_repeated"),
        (Change::QueryOnce, "query_once"),
        (Change::RefusalAdded, "refusal_added"),
        (Change::RefusalRemoved, "refusal_removed"),
        (Change::RefusalStatus, "refusal_status"),
        (Change::FormChanged, "form_changed"),
        (Change::ContentTypeChanged, "content_type_changed"),
        (Change::CredentialAdded, "credential_added"),
        (Change::CredentialRemoved, "credential_removed"),
        (Change::CredentialChanged, "credential_changed"),
        (Change::Guarded, "guarded"),
        (Change::Public, "public"),
        (Change::Checked, "checked"),
        (Change::Unchecked, "unchecked"),
        (Change::RuleAdded, "rule_added"),
        (Change::RuleRemoved, "rule_removed"),
        (Change::Type(What::NowNullable), "now_nullable"),
    ];
    for (change, name) in named {
        assert_eq!(change.name(), name);
    }
}

#[test]
fn a_shape_names_each_type_within_it() {
    let model = notes().model().cloned().unwrap();
    let mut owner = names(&model.definition("Note").unwrap().shape);
    owner.sort_unstable();
    assert_eq!(owner, ["Owner"]);
    assert_eq!(
        names(&model.definition("Shape").unwrap().shape),
        Vec::<&str>::new()
    );
}

#[test]
fn a_type_names_those_of_its_tuples_unions_aliases_inline_objects_and_other_members() {
    let model = crate::testing::everything().model().cloned().unwrap();
    let named = |name: &str| {
        let mut found = names(&model.definition(name).unwrap().shape);
        found.sort_unstable();
        found
    };
    assert_eq!(named("Everything"), ["Either", "Leaf", "Names"]);
    assert_eq!(named("Either"), ["Leaf"]);
    assert_eq!(named("Names"), Vec::<&str>::new());
}

typed!(
    Setting,
    "Setting",
    r#"{"oneOf": [
        {"type": "object", "properties": {"size": {"type": "integer"}}, "required": ["size"]},
        {"type": "object", "properties": {"font-family": {"type": "string"}}, "required": ["font-family"]}
    ]}"#
);
typed!(
    SettingRetyped,
    "Setting",
    r#"{"oneOf": [
        {"type": "object", "properties": {"size": {"type": "string"}}, "required": ["size"]},
        {"type": "object", "properties": {"font-family": {"type": "string"}}, "required": ["font-family"]}
    ]}"#
);

#[test]
fn a_change_within_an_object_of_one_member_written_in_place_is_seen() {
    let before = contract([Operation::put("set", "/setting").body::<Setting>()]);
    let after = contract([Operation::put("set", "/setting").body::<SettingRetyped>()]);
    let found = changes(&before, &after);
    assert_eq!(found, [("Setting|size.size".to_owned(), "retyped", true)]);
}

typed!(
    Kebab,
    "body-setup",
    r#"{"type": "object", "properties": {"house": {"type": "string"}}, "required": ["house"]}"#
);
typed!(
    KebabRetyped,
    "body-setup",
    r#"{"type": "object", "properties": {"house": {"type": "integer"}}, "required": ["house"]}"#
);

#[test]
fn a_type_is_compared_by_the_name_it_was_given() {
    let before = contract([Operation::put("set up", "/setup").body::<Kebab>()]);
    let after = contract([Operation::put("set up", "/setup").body::<KebabRetyped>()]);
    let found = changes(&before, &after);
    assert_eq!(found, [change("body-setup.house", "retyped", true)]);
}

#[test]
fn a_credential_breaks_a_client_where_it_comes_to_be_required_or_sent_otherwise() {
    let open = contract([Operation::delete("forget note", "/notes/{id}")]);
    let header = open.clone().guarded_by(Carrier::header("x-token")).unwrap();
    let other = open.clone().guarded_by(Carrier::header("x-key")).unwrap();
    let bearer = open.clone().guarded_by(Carrier::bearer()).unwrap();
    let credential = |change, breaks| vec![("credential".to_owned(), change, breaks)];
    assert_eq!(
        changes(&open, &header),
        credential("credential_added", true)
    );
    assert_eq!(
        changes(&header, &open),
        credential("credential_removed", false)
    );
    assert_eq!(
        changes(&header, &other),
        credential("credential_changed", true)
    );
    assert_eq!(
        changes(&header, &bearer),
        credential("credential_changed", true)
    );
    assert_eq!(changes(&header, &header.clone()), []);
}

#[test]
fn an_operation_breaks_a_client_where_it_comes_to_be_sent_with_the_credential() {
    let forget = || Operation::delete("forget note", "/notes/{id}");
    let guarded = |contract: Contract| contract.guarded_by(Carrier::bearer()).unwrap();
    let sent = guarded(contract([forget()]));
    let public = guarded(contract([forget().public()]));
    let at = "DELETE /notes/{id}".to_owned();
    assert_eq!(changes(&sent, &public), [(at.clone(), "public", false)]);
    assert_eq!(changes(&public, &sent), [(at.clone(), "guarded", true)]);
    assert_eq!(
        changes(&contract([forget().public()]), &contract([forget()])),
        [(at, "guarded", false)]
    );
}

#[test]
fn a_body_no_longer_checked_breaks_a_client_and_one_newly_checked_does_not() {
    let plain = contract([Operation::post("write", "/notes").body::<NewNote>()]);
    let checked = contract([Operation::post("write", "/notes")
        .body::<NewNote>()
        .checked()]);
    assert_eq!(
        changes(&plain, &checked),
        [change("POST /notes body", "checked", false)]
    );
    assert_eq!(
        changes(&checked, &plain),
        [change("POST /notes body", "unchecked", true)]
    );
    assert_eq!(changes(&checked, &checked), []);
    assert!(diff(&plain, &checked).holds().is_ok());
    assert!(diff(&checked, &plain).holds().is_err());
}

#[test]
fn the_kind_of_a_rule_coming_or_going_is_a_change_and_breaks_none() {
    let ruled = |kinds: &[&'static str]| {
        let rules = Kinds::<NewNote>::of(kinds);
        contract([Operation::post("write", "/notes").ruled(&rules)])
    };
    assert_eq!(
        changes(&ruled(&["kept", "gone"]), &ruled(&["new", "kept"])),
        [
            change("POST /notes body !gone", "rule_removed", false),
            change("POST /notes body !new", "rule_added", false),
        ]
    );
    let kept = ruled(&["kept"]);
    assert_eq!(changes(&kept, &kept), []);
}

#[test]
fn a_problem_named_coming_going_or_on_another_status_breaks_no_client() {
    let forget = || Operation::delete("forget note", "/notes/{id}");
    let before = contract([forget().refuses("SHIPPED", 409).refuses("GONE", 410)]);
    let after = contract([forget().refuses("SHIPPED", 422).refuses("LOCKED", 423)]);
    let at = |code: &str| format!("DELETE /notes/{{id}} !{code}");
    assert_eq!(
        changes(&before, &after),
        [
            (at("SHIPPED"), "refusal_status", false),
            (at("GONE"), "refusal_removed", false),
            (at("LOCKED"), "refusal_added", false),
        ]
    );
    assert_eq!(changes(&before, &before.clone()), []);
}

#[test]
fn an_answer_in_another_form_breaks_a_client() {
    let show = || Operation::get("show note", "/notes/{id}");
    let json = contract([show().answers::<Note>(200)]);
    let streamed = contract([show().streams::<Note>(200)]);
    let at = "GET /notes/{id} answer".to_owned();
    assert_eq!(
        changes(&json, &streamed),
        [(at.clone(), "form_changed", true)]
    );
    let other = contract([show().streams::<NewNote>(200)]);
    let retyped = changes(&json, &other);
    assert!(
        retyped.contains(&(at.clone(), "form_changed", true)),
        "{retyped:?}"
    );
    assert!(
        retyped.contains(&(at, "answer_retyped", true)),
        "{retyped:?}"
    );
    assert_eq!(changes(&streamed, &streamed.clone()), []);
    let several = contract([show().answers::<Note>(200).answers_nothing(202)]);
    let found = changes(&several, &streamed);
    assert!(
        found.contains(&(
            "GET /notes/{id} answer 200".to_owned(),
            "form_changed",
            true
        )),
        "{found:?}"
    );
}

#[test]
fn a_file_held_otherwise_or_where_nothing_was_breaks_a_client() {
    let export = || Operation::get("export note", "/notes/{id}/export");
    let held = contract([export().answers_file(200, Held::Memory)]);
    let streamed = contract([export().answers_file(200, Held::Stream)]);
    let nothing = contract([export().answers_nothing(200)]);
    let at = "GET /notes/{id}/export answer".to_owned();
    assert_eq!(
        changes(&held, &streamed),
        [(at.clone(), "form_changed", true)]
    );
    assert_eq!(changes(&nothing, &held), [(at, "form_changed", true)]);
    assert_eq!(changes(&held, &held.clone()), []);
}

/// Whether `changes` holds a change of `name`.
fn has(changes: &[(String, &'static str, bool)], name: &str) -> bool {
    changes.iter().any(|(_, named, _)| *named == name)
}

#[test]
fn an_answer_of_one_value_coming_to_be_a_list_or_a_list_one_value_breaks_a_client() {
    let list = || Operation::get("list notes", "/notes");
    let one = contract([list().answers::<Note>(200)]);
    let many = contract([list().answers_list::<Note>(200)]);
    let at = "GET /notes answer";
    assert_eq!(
        changes(&one, &many),
        [change(at, "answer_list_changed", true)]
    );
    assert_eq!(
        changes(&many, &one),
        [change(at, "answer_list_changed", true)]
    );
    assert_eq!(changes(&many, &many.clone()), []);

    // A list of another type is of another type, and a list as it was.
    let other = contract([list().answers_list::<Other>(200)]);
    let retyped = changes(&many, &other);
    assert!(
        retyped.contains(&change(at, "answer_retyped", true)),
        "{retyped:?}"
    );
    assert!(!has(&retyped, "answer_list_changed"), "{retyped:?}");
    let both = changes(&one, &other);
    assert!(
        both.contains(&change(at, "answer_list_changed", true)),
        "{both:?}"
    );
    assert!(
        both.contains(&change(at, "answer_retyped", true)),
        "{both:?}"
    );

    // A list that comes or goes whole is an answer that does.
    let nothing = contract([list().answers_nothing(200)]);
    let added = changes(&nothing, &many);
    assert!(
        added.contains(&change(at, "answer_added", false)),
        "{added:?}"
    );
    assert!(!has(&added, "answer_list_changed"), "{added:?}");
    let removed = changes(&many, &nothing);
    assert!(
        removed.contains(&change(at, "answer_removed", true)),
        "{removed:?}"
    );
    assert!(!has(&removed, "answer_list_changed"), "{removed:?}");

    // Among several successes it is at its status.
    let several = contract([list().answers::<Note>(200).answers_nothing(202)]);
    let listing = contract([list().answers_list::<Note>(200).answers_nothing(202)]);
    assert_eq!(
        changes(&several, &listing),
        [change("GET /notes answer 200", "answer_list_changed", true)]
    );
}

#[test]
fn a_body_of_one_value_coming_to_be_a_list_or_a_list_one_value_breaks_a_client() {
    let write = || Operation::post("write notes", "/notes");
    let one = contract([write().body::<NewNote>()]);
    let many = contract([write().body_list::<NewNote>()]);
    let at = "POST /notes body";
    assert_eq!(
        changes(&one, &many),
        [change(at, "body_list_changed", true)]
    );
    assert_eq!(
        changes(&many, &one),
        [change(at, "body_list_changed", true)]
    );
    assert_eq!(changes(&many, &many.clone()), []);

    let other = contract([write().body_list::<Other>()]);
    let retyped = changes(&many, &other);
    assert!(
        retyped.contains(&change(at, "body_retyped", true)),
        "{retyped:?}"
    );
    assert!(!has(&retyped, "body_list_changed"), "{retyped:?}");
    let both = changes(&one, &other);
    assert!(
        both.contains(&change(at, "body_list_changed", true)),
        "{both:?}"
    );
    assert!(both.contains(&change(at, "body_retyped", true)), "{both:?}");

    let nothing = contract([write()]);
    let added = changes(&nothing, &many);
    assert!(added.contains(&change(at, "body_added", true)), "{added:?}");
    assert!(!has(&added, "body_list_changed"), "{added:?}");
    let removed = changes(&many, &nothing);
    assert!(
        removed.contains(&change(at, "body_removed", false)),
        "{removed:?}"
    );
    assert!(!has(&removed, "body_list_changed"), "{removed:?}");
}

#[test]
fn the_type_of_each_item_of_a_list_changes_as_the_type_of_one_value_does() {
    let sent = contract([Operation::post("count", "/pages").body_list::<Page>()]);
    let sent_less = contract([Operation::post("count", "/pages").body_list::<PageLess>()]);
    let sent_more = contract([Operation::post("count", "/pages").body_list::<PageMore>()]);
    assert_eq!(
        changes(&sent, &sent_less),
        [change("Page.size", "now_optional", false)]
    );
    assert_eq!(
        changes(&sent, &sent_more),
        [change("Page.at", "added", true)]
    );
    let read = contract([Operation::get("count", "/pages").answers_list::<Page>(200)]);
    let read_less = contract([Operation::get("count", "/pages").answers_list::<PageLess>(200)]);
    let read_more = contract([Operation::get("count", "/pages").answers_list::<PageMore>(200)]);
    assert_eq!(
        changes(&read, &read_less),
        [change("Page.size", "now_optional", true)]
    );
    assert_eq!(
        changes(&read, &read_more),
        [change("Page.at", "added", false)]
    );
}

#[test]
fn a_file_of_another_content_type_breaks_a_client_that_was_answered_one() {
    let picture = || Operation::get("show picture", "/notes/{id}/picture");
    let any = contract([picture().answers_file(200, Held::Memory)]);
    let png = contract([picture().answers_file_of(200, Held::Memory, "image/png")]);
    let jpeg = contract([picture().answers_file_of(200, Held::Memory, "image/jpeg")]);
    let at = "GET /notes/{id}/picture answer";
    let changed = |breaks| [change(at, "content_type_changed", breaks)];
    assert_eq!(changes(&png, &jpeg), changed(true));
    assert_eq!(changes(&png, &any), changed(true));
    assert_eq!(changes(&any, &png), changed(false));
    assert_eq!(changes(&png, &png.clone()), []);
    assert_eq!(changes(&any, &any.clone()), []);

    // A file held otherwise is in another form, of its content type or
    // of another.
    let streamed = contract([picture().answers_file_of(200, Held::Stream, "image/png")]);
    assert_eq!(changes(&png, &streamed), [change(at, "form_changed", true)]);
    let other = contract([picture().answers_file_of(200, Held::Stream, "image/jpeg")]);
    assert_eq!(
        changes(&png, &other),
        [
            change(at, "form_changed", true),
            change(at, "content_type_changed", true)
        ]
    );
    // What is a file on one side alone changes its form, and no content
    // type.
    let nothing = contract([picture().answers_nothing(200)]);
    assert_eq!(changes(&png, &nothing), [change(at, "form_changed", true)]);
    assert_eq!(changes(&nothing, &png), [change(at, "form_changed", true)]);
}

/// The contract read from a document of any writer whose one operation,
/// `GET /notes`, answers `content` on `200`.
fn read_answering(content: &str) -> Contract {
    let document = format!(
        r#"{{"openapi": "3.1.0", "info": {{"title": "Notes", "version": "1"}}, "paths": {{"/notes": {{"get": {{"responses": {{"200": {{"description": "It.", "content": {content}}}}}}}}}}}}}"#
    );
    Contract::read_any(&document).unwrap().0
}

#[test]
fn json_of_a_media_type_of_its_own_is_the_json_a_client_reads() {
    let schema = r#"{"schema": {"type": "object", "properties": {"text": {"type": "string"}}}}"#;
    let json = read_answering(&format!(r#"{{"application/json": {schema}}}"#));
    let suffixed = read_answering(&format!(r#"{{"application/vnd.api+json": {schema}}}"#));
    // A contract holds JSON and no media type of it, so nothing changed.
    assert_eq!(changes(&json, &suffixed), []);
    assert_eq!(changes(&suffixed, &json), []);
    // It is no file, so a file in its place is an answer in another form.
    let file = read_answering(r#"{"application/vnd.api": {}}"#);
    let at = "GET /notes answer";
    let filed = changes(&suffixed, &file);
    assert!(
        filed.contains(&change(at, "form_changed", true)),
        "{filed:?}"
    );
    assert!(
        filed.contains(&change(at, "answer_removed", true)),
        "{filed:?}"
    );
    assert!(!has(&filed, "content_type_changed"), "{filed:?}");
}

#[test]
fn a_webhook_no_longer_sent_breaks_a_subscriber_and_one_added_does_not() {
    let sending = |names: &[&str]| {
        let each = names.iter().map(|name| Delivery::of::<Other>(name));
        each.fold(Contract::new(), |contract, delivery| {
            contract.sending(delivery).unwrap()
        })
    };
    assert_eq!(
        changes(&sending(&["kept", "gone"]), &sending(&["new", "kept"])),
        [
            change("webhook gone", "removed", true),
            change("webhook new", "added", false),
        ]
    );
}

#[test]
fn a_change_of_what_a_webhook_carries_breaks_whoever_reads_it() {
    let sending = |delivery| Contract::new().sending(delivery).unwrap();
    let page = sending(Delivery::of::<Page>("page.kept"));
    // A member a reader was always given may be left out, which a writer
    // does not mind.
    assert_eq!(
        changes(&page, &sending(Delivery::of::<PageLess>("page.kept"))),
        [change("Page.size", "now_optional", true)]
    );
    let other = sending(Delivery::of::<Other>("page.kept"));
    assert_eq!(
        changes(&page, &other)[0],
        change("webhook page.kept body", "body_retyped", true)
    );
    assert_eq!(changes(&page, &page), []);
}

#[test]
fn what_a_request_is_declined_with_breaks_a_client_where_its_type_changes_alone() {
    let save = || Operation::put("save", "/notes/{id}").answers_nothing(204);
    let none = contract([save()]);
    let one = contract([save().declines::<Note>(409)]);
    let at = "PUT /notes/{id} answer 409";
    let added = changes(&none, &one);
    assert!(
        added.contains(&change(at, "status_added", false)),
        "{added:?}"
    );
    let removed = changes(&one, &none);
    assert!(
        removed.contains(&change(at, "status_removed", false)),
        "{removed:?}"
    );
    assert_eq!(changes(&one, &one.clone()), []);
    let other = contract([save().declines::<Other>(409)]);
    let retyped = changes(&one, &other);
    assert!(
        retyped.contains(&change(at, "answer_retyped", true)),
        "{retyped:?}"
    );
    assert!(!has(&retyped, "status_added"), "{retyped:?}");
    assert!(!has(&retyped, "status_removed"), "{retyped:?}");
}
