use lunarlight_testkit::exchange::response;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{matrix, slack};

const ANN: &str = "@ann:m.example";
const BOB: &str = "@bob:m.example";
const BOT: &str = "@bot:m.example";
const ROOM: &str = "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/state/";

/// A room's first event, of `version`, which `ANN` made with `more`.
fn made(version: &str, more: &Json) -> Json {
    let mut event = json!({
        "type": "m.room.create", "sender": ANN, "state_key": "",
        "content": { "room_version": version, "m.federate": true },
    });
    if !more.is_null() {
        event["content"]["additional_creators"] = more.clone();
    }
    event
}

/// Matrix's answer for a state that was never set.
fn unset() -> Response {
    let body = r#"{"errcode":"M_NOT_FOUND","error":"Event not found."}"#;
    response(404, &[], body)
}

fn said(body: &Json) -> Response {
    response(200, &[], body.to_string())
}

fn read(made: &Json, levels: &Response) -> Result<PowerLevels, Error> {
    matrix().read_power_levels([&said(made), levels])
}

fn refused<T: std::fmt::Debug>(read: Result<T, Error>) -> (Kind, Option<u16>) {
    let error = read.unwrap_err();
    (error.reason(), error.status())
}

#[test]
fn a_room_s_state_is_asked_of_the_target_s_room() {
    let [made, levels] = matrix().power_levels().unwrap();
    let rules = matrix().join_rules().unwrap();
    let history = matrix().history_visibility().unwrap();
    for (request, event) in [
        (made, "m.room.create?format=event"),
        (levels, "m.room.power_levels"),
        (rules, "m.room.join_rules"),
        (history, "m.room.history_visibility"),
    ] {
        assert_eq!(request.url.expose().as_str(), format!("{ROOM}{event}"));
        assert_eq!(request.most, Some(MOST_PAGE_BYTES));
        assert!(request.headers.get("Authorization").is_some());
    }
    let elsewhere = matrix().in_room("!ops:other.example").unwrap();
    let request = elsewhere.join_rules().unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://m.example/_matrix/client/v3/rooms/%21ops%3Aother.example/state/m.room.join_rules"
    );
    assert!(request.headers.get("Authorization").is_some());
    let error = matrix().in_room("#ops:other.example").unwrap_err();
    assert_eq!(error.reason(), Kind::BadPlace);
    let unsupported = (Kind::Unsupported, None);
    let answer = unset();
    assert_eq!(refused(slack().in_room("!ops:other.example")), unsupported);
    assert_eq!(refused(slack().power_levels()), unsupported);
    assert_eq!(refused(slack().join_rules()), unsupported);
    assert_eq!(refused(slack().history_visibility()), unsupported);
    let read = slack().read_power_levels([&answer, &answer]);
    assert_eq!(refused(read), unsupported);
    assert_eq!(refused(slack().read_join_rules(&answer)), unsupported);
    let read = slack().read_history_visibility(&answer);
    assert_eq!(refused(read), unsupported);
}

#[test]
fn each_act_takes_the_level_the_room_names_for_it() {
    let levels = said(&json!({
        "users": { BOB: 60, BOT: 5 }, "users_default": 1,
        "events": { "m.room.message": 6, "m.room.pinned_events": 7, "m.room.redaction": 8 },
        "events_default": 10, "state_default": 20, "invite": 30, "kick": 40, "ban": 41,
        "redact": 3, "notifications": { "room": 42, "other": 43 },
    }));
    let levels = read(&made("10", &Json::Null), &levels).unwrap();
    for (act, needed) in [
        (RoomAct::MESSAGE, 6),
        (RoomAct::PIN, 7),
        (RoomAct::Send("m.reaction"), 10),
        (RoomAct::Set("m.room.name"), 20),
        (RoomAct::Invite, 30),
        (RoomAct::Kick, 40),
        (RoomAct::Ban, 41),
        // Another's event is redacted by an event of its own level.
        (RoomAct::Redact, 8),
        (RoomAct::PingRoom, 42),
    ] {
        assert_eq!(levels.needed(act), needed, "{act:?}");
    }
    assert_eq!(levels.power(BOB), Power::Level(60));
    assert_eq!(levels.power(BOT), Power::Level(5));
    assert_eq!(levels.power("@eve:m.example"), Power::Level(1));
    // Who made a room before version 12 has the level it names.
    assert_eq!(levels.power(ANN), Power::Level(1));
    assert!(!levels.may(BOT, RoomAct::MESSAGE));
    assert!(levels.may(BOB, RoomAct::PIN));
    // As much as is needed is enough.
    let even = said(&json!({ "users": { BOT: 50 } }));
    let even = read(&made("10", &Json::Null), &even).unwrap();
    assert!(even.may(BOT, RoomAct::PIN));
    assert!(!even.may(BOB, RoomAct::PIN));
}

/// What each act takes where the room names nothing.
fn defaults(levels: &PowerLevels) {
    for (act, needed) in [
        (RoomAct::MESSAGE, 0),
        (RoomAct::PIN, 50),
        (RoomAct::Invite, 0),
        (RoomAct::Kick, 50),
        (RoomAct::Ban, 50),
        (RoomAct::Redact, 50),
        (RoomAct::PingRoom, 50),
    ] {
        assert_eq!(levels.needed(act), needed, "{act:?}");
    }
    assert_eq!(levels.power(BOB), Power::Level(0));
}

#[test]
fn a_room_that_names_no_level_has_the_specification_s() {
    let empty = read(&made("11", &Json::Null), &said(&json!({}))).unwrap();
    defaults(&empty);
    // Levels that are there and leave the creator out give them none.
    assert_eq!(empty.power(ANN), Power::Level(0));
    let none = read(&made("11", &Json::Null), &unset()).unwrap();
    defaults(&none);
    assert_eq!(none.power(ANN), Power::Level(100));
    // A redaction that takes less than redacting another's takes as much.
    let redact = said(&json!({ "redact": 60, "events": { "m.room.redaction": 5 } }));
    let redact = read(&made("11", &Json::Null), &redact).unwrap();
    assert_eq!(redact.needed(RoomAct::Redact), 60);
}

#[test]
fn whoever_made_a_room_from_version_12_on_has_power_without_end() {
    let high = said(&json!({ "events": { "m.room.message": 1000 }, "users": { BOB: 999 } }));
    let levels = read(&made("12", &json!([BOT])), &high).unwrap();
    for creator in [ANN, BOT] {
        assert_eq!(levels.power(creator), Power::Creator);
        assert!(levels.may(creator, RoomAct::MESSAGE));
    }
    assert!(!levels.may(BOB, RoomAct::MESSAGE));
    assert!(Power::Creator > Power::Level(i64::MAX));
    let none = read(&made("12", &Json::Null), &unset()).unwrap();
    assert_eq!(none.power(ANN), Power::Creator);
    assert_eq!(none.power(BOT), Power::Level(0));
    // Before it, those named beside the maker mean nothing, whatever they
    // are written as.
    assert!(read(&made("11", &json!([7])), &high).is_ok());
    // A version that is no number is not taken for a later one.
    for version in ["11", "org.example.12"] {
        let levels = read(&made(version, &json!([BOT])), &high).unwrap();
        assert_eq!(levels.power(ANN), Power::Level(0), "{version}");
        assert_eq!(levels.power(BOT), Power::Level(0), "{version}");
    }
}

#[test]
fn a_homeserver_that_gives_the_content_alone_is_read_where_the_maker_does_not_matter() {
    let levels = said(&json!({ "users": { BOT: 50 } }));
    let content = |version: &str| json!({ "room_version": version, "type": "m.space" });
    assert!(
        read(&content("11"), &levels)
            .unwrap()
            .may(BOT, RoomAct::PIN)
    );
    // Who made it is not said, and matters.
    let refusal = (Kind::Refused, Some(200));
    assert_eq!(refused(read(&content("12"), &levels)), refusal);
    assert_eq!(refused(read(&content("12"), &unset())), refusal);
    assert_eq!(refused(read(&content("11"), &unset())), refusal);
    // A room before version 11 names its creator in its content, and one of
    // no version is of the first.
    let old = read(&json!({ "creator": ANN }), &unset()).unwrap();
    assert_eq!(old.power(ANN), Power::Level(100));
    // A creator a later room names there is not believed.
    let forged = json!({ "room_version": "12", "creator": BOT });
    assert_eq!(refused(read(&forged, &unset())), refusal);
}

#[test]
fn a_level_is_a_whole_number_or_the_text_of_one() {
    let with = |levels: Json| read(&made("9", &Json::Null), &said(&levels));
    let text = with(json!({ "users": { BOT: " 50 " }, "events_default": "-3" })).unwrap();
    assert_eq!(text.power(BOT), Power::Level(50));
    assert_eq!(text.needed(RoomAct::MESSAGE), -3);
    for levels in [
        json!({ "users": { BOT: 50.5 } }),
        json!({ "users": { BOT: "many" } }),
        json!({ "users": { BOT: null } }),
        json!({ "users": [BOT] }),
        json!({ "users_default": true }),
        json!({ "events": { "m.room.message": [] } }),
        json!({ "events": 7 }),
        json!({ "events_default": {} }),
        json!({ "state_default": "" }),
        json!({ "invite": null }),
        json!({ "kick": "x" }),
        json!({ "ban": "x" }),
        json!({ "redact": "x" }),
        json!({ "notifications": { "room": "x" } }),
        json!({ "notifications": 50 }),
        json!([]),
    ] {
        let shown = levels.to_string();
        assert_eq!(refused(with(levels)), (Kind::Refused, Some(200)), "{shown}");
    }
    let made_of = |made: Json| refused(read(&made, &said(&json!({}))));
    let mut nobody = made("12", &Json::Null);
    nobody["sender"] = json!("alice");
    for made in [
        json!([]),
        json!({ "room_version": 12 }),
        made("12", &json!([7])),
        made("12", &json!(BOT)),
        nobody,
    ] {
        assert_eq!(made_of(made), (Kind::Refused, Some(200)));
    }
}

#[test]
fn a_refusal_is_not_a_room_that_has_set_nothing() {
    let forbidden = r#"{"errcode":"M_FORBIDDEN","error":"You are not in the room."}"#;
    let unknown = r#"{"errcode":"M_UNRECOGNIZED","error":"Unrecognized request"}"#;
    let made = made("10", &Json::Null);
    for (status, body) in [(403, forbidden), (404, unknown)] {
        let answer = response(status, &[], body);
        assert_eq!(refused(read(&made, &answer)).1, Some(status));
        assert_eq!(refused(matrix().read_join_rules(&answer)).1, Some(status));
        let history = matrix().read_history_visibility(&answer);
        assert_eq!(refused(history).1, Some(status));
    }
    // A room of no first event is none.
    let read = matrix().read_power_levels([&unset(), &unset()]);
    assert_eq!(refused(read).1, Some(404));
}

#[test]
fn a_room_s_join_rule_is_read_with_the_rooms_it_lets_in() {
    let read = |rules: Json| matrix().read_join_rules(&said(&rules)).unwrap();
    for rule in JoinRule::ALL {
        let rules = read(json!({ "join_rule": rule.name() }));
        assert_eq!(rules.rule(), rule);
        assert!(rules.rooms().is_empty() && !rules.other_conditions());
    }
    assert_eq!(
        read(json!({ "join_rule": "by_token" })).rule(),
        JoinRule::Other
    );
    let allow = json!([
        { "type": "m.room_membership", "room_id": "!ops:other.example" },
        { "type": "m.room_membership", "room_id": "!v12room" },
    ]);
    for rule in ["restricted", "knock_restricted"] {
        let rules = read(json!({ "join_rule": rule, "allow": allow }));
        assert_eq!(rules.rooms(), ["!ops:other.example", "!v12room"]);
        assert!(!rules.other_conditions());
    }
    // Another rule lets nobody in by them.
    let rules = read(json!({ "join_rule": "invite", "allow": allow }));
    assert_eq!(rules.rooms(), [] as [&str; 0]);
    for condition in [
        json!({ "type": "org.example.token", "room_id": "!ops:other.example" }),
        json!({ "type": "m.room_membership" }),
        json!({ "type": "m.room_membership", "room_id": "#ops:other.example" }),
        json!(7),
    ] {
        let rules = read(json!({ "join_rule": "restricted", "allow": [condition, allow[0]] }));
        assert!(rules.other_conditions(), "{condition}");
        assert_eq!(rules.rooms(), ["!ops:other.example"]);
    }
    let none = matrix().read_join_rules(&unset()).unwrap();
    assert_eq!((none.rule(), none.rooms().len()), (JoinRule::Invite, 0));
    assert!(!none.other_conditions());
    for rules in [
        json!({}),
        json!({ "join_rule": 7 }),
        json!({ "join_rule": "restricted", "allow": {} }),
        json!([]),
    ] {
        let read = matrix().read_join_rules(&said(&rules));
        assert_eq!(refused(read), (Kind::Refused, Some(200)), "{rules}");
    }
}

#[test]
fn a_room_s_history_is_shared_unless_it_says_otherwise() {
    let read = |body: Json| matrix().read_history_visibility(&said(&body));
    for visibility in HistoryVisibility::ALL {
        let body = json!({ "history_visibility": visibility.name() });
        assert_eq!(read(body).unwrap(), visibility);
    }
    for body in [json!({}), json!({ "history_visibility": "friends" })] {
        assert_eq!(read(body).unwrap(), HistoryVisibility::Shared);
    }
    assert_eq!(
        matrix().read_history_visibility(&unset()).unwrap(),
        HistoryVisibility::Shared
    );
    assert_eq!(refused(read(json!([]))), (Kind::Refused, Some(200)));
}
