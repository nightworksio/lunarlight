use super::*;
use crate::session::{Session, Sessions};
use crate::testing::{Ports, run};

/// A note, as the application keeps one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Note {
    owner: &'static str,
    public: bool,
}

/// A note is read by its owner and, where it is public, by anyone
/// signed in; from anyone else it is hidden.
struct ReadNote;

impl Policy for ReadNote {
    type Subject = Session;
    type Resource = Note;

    const ABILITY: &str = "note.read";

    fn rules(session: &Session, note: &Note) -> Ruling {
        Ruling::visible_if(note.public || note.owner == session.subject())
    }
}

/// A note is edited by its owner alone. Who may read it is told so, an
/// administrator edits any, and a suspended account none.
struct EditNote;

impl Policy for EditNote {
    type Subject = Session;
    type Resource = Note;

    const ABILITY: &str = "note.edit";

    fn first(session: &Session) -> Option<Ruling> {
        match session.subject() {
            "admin" => Some(Ruling::Allowed),
            "suspended" => Some(Ruling::Denied),
            "ghost" => Some(Ruling::Hidden),
            _ => None,
        }
    }

    fn rules(session: &Session, note: &Note) -> Ruling {
        Ruling::allowed_if(note.owner == session.subject())
    }
}

/// A rule of a subject of the application's own, with no session in it.
struct Publish;

impl Policy for Publish {
    type Subject = u8;
    type Resource = str;

    const ABILITY: &str = "note.publish";

    fn rules(rank: &u8, shelf: &str) -> Ruling {
        Ruling::allowed_if(*rank >= 3 && shelf == "front")
    }
}

/// Ada's note, which only she reads.
const ADAS: Note = Note {
    owner: "ada",
    public: false,
};

/// Ada's note that anyone signed in reads.
const SHOWN: Note = Note {
    owner: "ada",
    public: true,
};

/// A session of `subject`, as a sign-in begins one.
fn session(subject: &str) -> Session {
    let ports = Ports::seeded(1);
    let none = http::HeaderMap::new();
    run(Sessions::new().start(&*ports.kv, &ports.random, &ports.clock, &none, subject))
        .unwrap()
        .session()
        .clone()
}

/// The refusal of a thing denied.
const fn forbidden(ability: &'static str) -> SignInRefusal {
    SignInRefusal::Forbidden { ability }
}

/// The refusal of a thing hidden by the policy of `ability`.
const fn hidden(ability: &'static str) -> SignInRefusal {
    SignInRefusal::NotFound {
        hidden: Some(ability),
    }
}

#[test]
fn a_ruling_is_made_of_a_condition_and_held_as_a_refusal() {
    assert_eq!(Ruling::allowed_if(true), Ruling::Allowed);
    assert_eq!(Ruling::allowed_if(false), Ruling::Denied);
    assert_eq!(Ruling::visible_if(true), Ruling::Allowed);
    assert_eq!(Ruling::visible_if(false), Ruling::Hidden);
    assert_eq!(Ruling::Allowed.held("a.b"), Ok(()));
    assert_eq!(Ruling::Denied.held("a.b"), Err(forbidden("a.b")));
    assert_eq!(Ruling::Hidden.held("a.b"), Err(hidden("a.b")));
}

#[test]
fn a_policy_is_asked_with_no_request_and_no_store() {
    // The rule itself, of a subject of the application's own.
    assert_eq!(Publish::rules(&3, "front"), Ruling::Allowed);
    assert_eq!(Publish::rules(&2, "front"), Ruling::Denied);
    assert_eq!(Publish::rules(&3, "back"), Ruling::Denied);
    assert_eq!(Publish::first(&0), None);
    // And as a handler asks it.
    let editor = Allowed::<Publish>::of(3).unwrap();
    assert_eq!(editor.on("front"), Ok(()));
    assert_eq!(editor.on("back"), Err(forbidden("note.publish")));
    assert_eq!(*editor.subject(), 3);
    assert_eq!(editor.into_subject(), 3);
    let reader = Allowed::<Publish>::of(2).unwrap();
    assert_eq!(reader.on("front"), Err(forbidden("note.publish")));
}

#[test]
fn a_thing_is_denied_to_who_may_know_of_it_and_hidden_from_who_may_not() {
    let (ada, bo) = (session("ada"), session("bo"));
    let reads = |session: &Session| Allowed::<ReadNote>::of(session.clone()).unwrap();
    let edits = |session: &Session| Allowed::<EditNote>::of(session.clone()).unwrap();
    assert_eq!(reads(&ada).on(&ADAS), Ok(()));
    assert_eq!(reads(&bo).on(&ADAS), Err(hidden("note.read")));
    assert_eq!(reads(&bo).on(&SHOWN), Ok(()));
    assert_eq!(edits(&ada).on(&SHOWN), Ok(()));
    assert_eq!(edits(&bo).on(&SHOWN), Err(forbidden("note.edit")));
    assert_eq!(edits(&ada).subject().subject(), "ada");
}

#[test]
fn what_a_lookup_found_is_handed_on_or_refused_as_a_thing_not_there() {
    let (ada, bo) = (session("ada"), session("bo"));
    let reads = |session: &Session| Allowed::<ReadNote>::of(session.clone()).unwrap();
    assert_eq!(reads(&ada).found(Some(ADAS)), Ok(ADAS));
    let missing = SignInRefusal::NotFound { hidden: None };
    assert_eq!(reads(&ada).found(None), Err(missing));
    assert_eq!(reads(&bo).found(Some(ADAS)), Err(hidden("note.read")));
    // A thing denied is not handed on either.
    let edits = Allowed::<EditNote>::of(bo).unwrap();
    assert_eq!(edits.found(Some(SHOWN)), Err(forbidden("note.edit")));
}

#[test]
fn what_is_ruled_of_the_subject_alone_is_ruled_before_the_thing_is_found() {
    // An administrator edits what its owner alone would.
    let admin = Allowed::<EditNote>::of(session("admin")).unwrap();
    assert_eq!(admin.on(&ADAS), Ok(()));
    assert_eq!(admin.found(Some(ADAS)), Ok(ADAS));
    // A thing that is not there is not there for an administrator either.
    assert_eq!(
        admin.found(None),
        Err(SignInRefusal::NotFound { hidden: None })
    );
    // One ruled out is refused with nothing looked up.
    let suspended = Allowed::<EditNote>::of(session("suspended"));
    assert_eq!(suspended.unwrap_err(), forbidden("note.edit"));
    let ghost = Allowed::<EditNote>::of(session("ghost"));
    assert_eq!(ghost.unwrap_err(), hidden("note.edit"));
    // Whoever is not ruled of alone is ruled of by the thing.
    let ada = Allowed::<EditNote>::of(session("ada")).unwrap();
    assert_eq!(ada.on(&ADAS), Ok(()));
    let bo = Allowed::<EditNote>::of(session("bo")).unwrap();
    assert_eq!(bo.on(&ADAS), Err(forbidden("note.edit")));
}

#[test]
fn a_policy_shows_its_ability_and_who_asks() {
    let gate = Allowed::<Publish>::of(3).unwrap();
    assert_eq!(
        format!("{gate:?}"),
        "Allowed { ability: \"note.publish\", subject: 3, .. }"
    );
}
