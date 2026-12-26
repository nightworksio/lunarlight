use http::StatusCode;
use lunarlight_moth::{App, Runs};
use lunarlight_signin::{Ruling, Sessions, SignInRefusal};

use super::*;
use crate::session::Admitted;
use crate::testing::{Ports, body, getting, run};

/// A note, as the application keeps one.
struct Note {
    owner: &'static str,
}

/// A note is read by its owner alone; from anyone else it is hidden.
struct ReadNote;

impl Policy for ReadNote {
    type Subject = Session;
    type Resource = Note;

    const ABILITY: &str = "note.read";

    fn rules(session: &Session, note: &Note) -> Ruling {
        Ruling::visible_if(note.owner == session.subject())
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
        let ruled = [
            ("admin", Ruling::Allowed),
            ("suspended", Ruling::Denied),
            ("ghost", Ruling::Hidden),
        ];
        let found = ruled.iter().find(|(who, _)| *who == session.subject());
        found.map(|(_, ruling)| *ruling)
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

/// Ada's note, which only she reads.
const ADAS: Note = Note { owner: "ada" };

/// A session of `subject`, as a sign-in begins one.
fn session(subject: &str) -> lunarlight_signin::Session {
    let started = Ports::seeded(1).started(&Sessions::new(), subject);
    started.session().clone()
}

/// What an application whose routes ask [`EditNote`], [`ReadNote`] and
/// [`ListPublic`] answers a `GET` of `path` from a request admitted as
/// `admitted` says.
fn asked(
    path: &str,
    admitted: Option<Result<lunarlight_signin::Session, SignInRefusal>>,
) -> (StatusCode, String) {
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
    let mut request = getting(path, http::HeaderMap::new());
    if let Some(admitted) = admitted {
        request.extensions_mut().insert(Admitted(admitted));
    }
    let response = run(app.answer(request));
    (response.status(), body(&response))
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
    let none = Some(Err(SignInRefusal::NoSession));
    assert_eq!(asked("/edit", none).0, StatusCode::UNAUTHORIZED);
    let idle = Some(Err(SignInRefusal::SessionIdle));
    assert_eq!(asked("/read", idle).0, StatusCode::UNAUTHORIZED);
    // An application that admits no session is told so.
    assert_eq!(asked("/edit", None).0, StatusCode::INTERNAL_SERVER_ERROR);
    // A policy of anyone takes a guest, whatever their cookie was.
    let guest = (StatusCode::OK, "listed for a guest".to_owned());
    assert_eq!(asked("/list", Some(Err(SignInRefusal::NoSession))), guest);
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
    let nothing = Extensions::new();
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
    let mut carried = Extensions::new();
    let ada = session("ada");
    carried.insert(Admitted(Ok(ada.clone())));
    let ada = Session::from(ada);
    assert_eq!(Session::asking(&carried), Ok(ada.clone()));
    assert_eq!(MaybeSession::asking(&carried), Ok(MaybeSession(Some(ada))));
}

#[test]
fn a_policy_shows_its_ability_and_who_asks() {
    let ada = Session::from(session("ada"));
    let gate = Allowed::<EditNote>(lunarlight_signin::Allowed::of(ada).unwrap());
    let shown = format!("{gate:?}");
    let opening = "Allowed { ability: \"note.edit\", subject: Session(";
    assert!(shown.starts_with(opening), "{shown}");
}
