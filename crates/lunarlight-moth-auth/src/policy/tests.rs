use http::StatusCode;
use lunarlight_moth::{App, Runs};

use super::*;
use crate::session::{Admitted, Sessions};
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

/// Anyone, signed in or not, lists what is public.
struct ListPublic;

impl Policy for ListPublic {
    type Subject = MaybeSession;
    type Resource = ();

    const ABILITY: &str = "note.list";

    fn rules(_: &MaybeSession, (): &()) -> Ruling {
        Ruling::Allowed
    }
}

/// Whoever holds a bearer token reads what a program does.
struct ByToken;

impl Policy for ByToken {
    type Subject = Bearer;
    type Resource = ();

    const ABILITY: &str = "note.export";

    fn rules(_: &Bearer, (): &()) -> Ruling {
        Ruling::Allowed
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
const fn forbidden(ability: &'static str) -> AuthRefusal {
    AuthRefusal::Forbidden { ability }
}

/// The refusal of a thing hidden by the policy of `ability`.
const fn hidden(ability: &'static str) -> AuthRefusal {
    AuthRefusal::NotFound {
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
    let missing = AuthRefusal::NotFound { hidden: None };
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
        Err(AuthRefusal::NotFound { hidden: None })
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

/// What an application whose routes ask [`EditNote`], [`ReadNote`] and
/// [`ListPublic`] answers a `GET` of `path` from a request admitted as
/// `admitted` says.
fn asked(path: &str, admitted: Option<Result<Session, AuthRefusal>>) -> (StatusCode, String) {
    let app = App::new(())
        .get("/edit", |gate: Allowed<EditNote>| async move {
            gate.on(&ADAS)?;
            Ok::<_, AuthRefusal>(format!("edited by {}", gate.subject().subject()))
        })
        .unwrap()
        .get("/read", |gate: Allowed<ReadNote>| async move {
            let note = gate.found(Some(ADAS))?;
            Ok::<_, AuthRefusal>(format!("read {}'s", note.owner))
        })
        .unwrap()
        .get("/gone", |gate: Allowed<ReadNote>| async move {
            let note = gate.found(None)?;
            Ok::<_, AuthRefusal>(format!("read {}'s", note.owner))
        })
        .unwrap()
        .get("/list", |gate: Allowed<ListPublic>| async move {
            gate.on(&())?;
            let who = gate.into_subject().0;
            Ok::<_, AuthRefusal>(who.map_or_else(
                || "listed for a guest".to_owned(),
                |session| format!("listed for {}", session.subject()),
            ))
        })
        .unwrap();
    let mut request = http::Request::get(format!("https://notes.example{path}"))
        .body(Vec::<u8>::new())
        .unwrap();
    if let Some(admitted) = admitted {
        request.extensions_mut().insert(Admitted(admitted));
    }
    let response = run(app.answer(request));
    (
        response.status(),
        String::from_utf8(response.body().clone()).unwrap(),
    )
}

#[test]
fn a_handler_names_the_policy_it_needs_and_asks_it_of_what_it_found() {
    let by = |subject: &str| Some(Ok(session(subject)));
    assert_eq!(
        asked("/edit", by("ada")),
        (StatusCode::OK, "edited by ada".to_owned())
    );
    assert_eq!(
        asked("/edit", by("admin")),
        (StatusCode::OK, "edited by admin".to_owned())
    );
    assert_eq!(asked("/edit", by("bo")).0, StatusCode::FORBIDDEN);
    assert_eq!(asked("/edit", by("suspended")).0, StatusCode::FORBIDDEN);
    assert_eq!(asked("/edit", by("ghost")).0, StatusCode::NOT_FOUND);
    assert_eq!(
        asked("/read", by("ada")),
        (StatusCode::OK, "read ada's".to_owned())
    );
    // A note hidden from Bo is answered as one that is not there, to the
    // byte.
    let hidden = asked("/read", by("bo"));
    assert_eq!(hidden.0, StatusCode::NOT_FOUND);
    assert_eq!(hidden, asked("/gone", by("bo")));
    assert_eq!(hidden, asked("/gone", by("ada")));
    assert!(!hidden.1.contains("note.read"), "{}", hidden.1);
}

#[test]
fn a_request_from_nobody_is_refused_as_its_session_is() {
    // No session, and one refused, are each the session's own refusal.
    let none = Some(Err(AuthRefusal::NoSession));
    assert_eq!(asked("/edit", none).0, StatusCode::UNAUTHORIZED);
    let idle = Some(Err(AuthRefusal::SessionIdle));
    assert_eq!(asked("/read", idle).0, StatusCode::UNAUTHORIZED);
    // An application that admits no session is told so.
    assert_eq!(asked("/edit", None).0, StatusCode::INTERNAL_SERVER_ERROR);
    // A policy of anyone takes a guest, whatever their cookie was.
    let guest = (StatusCode::OK, "listed for a guest".to_owned());
    assert_eq!(asked("/list", Some(Err(AuthRefusal::NoSession))), guest);
    assert_eq!(asked("/list", None), guest);
    assert_eq!(
        asked("/list", Some(Ok(session("ada")))),
        (StatusCode::OK, "listed for ada".to_owned())
    );
}

#[test]
fn a_route_needs_what_admits_its_policy_s_subject() {
    let app = App::new(())
        .get("/edit", |_: Allowed<EditNote>| async {})
        .unwrap()
        .get("/list", |_: Allowed<ListPublic>| async {})
        .unwrap()
        .get("/token", |_: Allowed<ByToken>| async {})
        .unwrap();
    assert_eq!(
        run(app.start(Runs::nothing())).unwrap_err().to_string(),
        "the application lacks what its routes take: \
         GET /edit takes a session, which `AppAuth::sessions` gives; \
         GET /list takes a session, which `AppAuth::sessions` gives; \
         GET /token takes a bearer token, which `AppAuth::bearers` gives"
    );
}

#[test]
fn a_bearer_token_asks_as_a_session_does() {
    // A request nothing admitted a token of is the application's to mend.
    let nothing = http::Extensions::new();
    assert_eq!(
        Bearer::asking(&nothing).unwrap_err().kind(),
        Bearer::admitted(&nothing).unwrap_err().kind()
    );
    assert_eq!(Bearer::asking(&nothing).unwrap_err().kind(), "setting");
    assert_eq!(
        Session::asking(&nothing).unwrap_err(),
        Session::admitted(&nothing).unwrap_err()
    );
    assert_eq!(MaybeSession::asking(&nothing), Ok(MaybeSession(None)));
    let mut carried = http::Extensions::new();
    let ada = session("ada");
    carried.insert(Admitted(Ok(ada.clone())));
    assert_eq!(Session::asking(&carried), Ok(ada.clone()));
    assert_eq!(MaybeSession::asking(&carried), Ok(MaybeSession(Some(ada))));
}
