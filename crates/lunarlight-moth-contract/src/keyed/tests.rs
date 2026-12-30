use std::time::Duration;

use lunarlight_moth::{App, Group, IdempotencyRefused, Idempotent, RequestId};
use lunarlight_store::Once;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};
use serde_json::{Value, json};

use super::*;
use crate::app::AppContract;
use crate::contract::Contract;
use crate::diff::diff;
use crate::error::Kind;
use crate::operation::Operation;
use crate::testing::NewNote;

/// The contract of one operation, asked with a key as `keyed` says.
fn contract(keyed: Option<Keyed>) -> Contract {
    let operation = Operation::post("pay", "/payments");
    let operation = match keyed {
        Some(keyed) => operation.keyed(keyed),
        None => operation,
    };
    Contract::new().with(operation).unwrap()
}

/// The document of `contract`, as JSON for a test to read and to change.
fn json_of(contract: &Contract) -> Value {
    serde_json::from_str(&contract.openapi("Payments", "1.0.0")).unwrap()
}

/// Where the document says what the one operation is answered with.
const RESPONSES: &str = "/paths/~1payments/post/responses";

/// The place of the member `member` of the problem of `status`.
fn member(status: &str, member: &str) -> String {
    format!("{RESPONSES}/{status}/content/application~1problem+json/schema/properties/{member}")
}

#[test]
fn the_kinds_are_those_moth_refuses_a_key_by_each_on_its_status() {
    let wait = Duration::ZERO;
    let every = [
        IdempotencyRefused::Missing,
        IdempotencyRefused::Unread,
        IdempotencyRefused::Callerless,
        IdempotencyRefused::Reused,
        IdempotencyRefused::Busy { wait },
        IdempotencyRefused::Unsettled,
        IdempotencyRefused::Unkept,
        IdempotencyRefused::Unavailable,
    ];
    for refused in every {
        let on = kinds(Some(Keyed::Required), refused.status().as_u16());
        assert!(on.contains(&refused.kind()), "{refused:?}");
    }
    let named = |keyed| -> Vec<&str> {
        let on = statuses(keyed).map(|status| kinds(keyed, status));
        on.flatten().copied().collect()
    };
    assert_eq!(named(Some(Keyed::Required)).len(), every.len());
    let optional = named(Some(Keyed::Optional));
    assert_eq!(optional.len(), every.len() - 1);
    assert!(!optional.contains(&MISSING));
    assert_eq!(named(None), Vec::<&str>::new());
    assert_eq!(kinds(None, 409), Vec::<&str>::new());
    assert_eq!(kinds(Some(Keyed::Required), 404), Vec::<&str>::new());
}

#[test]
fn a_document_names_the_header_and_each_refusal_of_a_key_and_is_read_back() {
    let plain = contract(None).openapi("Payments", "1.0.0");
    assert!(!plain.contains(HEADER), "{plain}");
    assert!(!plain.contains("idempotency_key"), "{plain}");
    for (keyed, unnamed) in [
        (
            Keyed::Required,
            json!(["idempotency_key_missing", "idempotency_key_unread"]),
        ),
        (Keyed::Optional, json!(["idempotency_key_unread"])),
    ] {
        let contract = contract(Some(keyed));
        let document = json_of(&contract);
        let operation = &document["paths"]["/payments"]["post"];
        let header = json!([{
            "name": "Idempotency-Key",
            "in": "header",
            "required": keyed == Keyed::Required,
            "schema": { "type": "string" },
        }]);
        assert_eq!(operation["parameters"], header);
        let kind = |status: &str| document.pointer(&member(status, "kind"));
        let any = json!({ "type": "string" });
        let open = |named: Value| json!({ "anyOf": [{ "enum": named }, any] });
        assert_eq!(kind("400"), Some(&open(unnamed)));
        assert_eq!(
            kind("403"),
            Some(&open(json!(["idempotency_key_callerless"])))
        );
        let conflicts = json!([
            "idempotency_key_busy",
            "idempotency_key_unsettled",
            "idempotency_key_unkept",
        ]);
        assert_eq!(kind("409"), Some(&open(conflicts)));
        assert_eq!(kind("422"), Some(&open(json!(["idempotency_key_reused"]))));
        assert_eq!(
            kind("503"),
            Some(&open(json!(["idempotency_key_unavailable"])))
        );
        assert_eq!(kind("default"), None);
        assert_eq!(document.pointer(&member("409", "code")), None);
        let written = contract.openapi("Payments", "1.0.0");
        assert_eq!(Contract::read(&written).unwrap(), contract);
        let (read, skipped) = Contract::read_any(&written).unwrap();
        assert_eq!(read.operations()[0].asks_a_key(), Some(keyed));
        assert_eq!(skipped.len(), 0);
    }
}

#[test]
fn a_status_of_a_key_s_refusal_is_one_of_the_operation_s_own_problems_too() {
    let operation = Operation::post("pay", "/payments")
        .body::<NewNote>()
        .checked()
        .refuses("PAID", 409)
        .refuses("GONE", 410)
        .keyed(Keyed::Required);
    let contract = Contract::new().with(operation).unwrap();
    let document = json_of(&contract);
    let responses = document.pointer(RESPONSES).unwrap().as_object().unwrap();
    let mut statuses: Vec<&str> = responses.keys().map(String::as_str).collect();
    statuses.sort_unstable();
    assert_eq!(
        statuses,
        ["204", "400", "403", "409", "410", "422", "503", "default"]
    );
    let has = |status: &str, name: &str| document.pointer(&member(status, name)).is_some();
    assert!(has("409", "code") && has("409", "kind"));
    assert!(has("410", "code") && !has("410", "kind"));
    assert!(has("422", "errors") && has("422", "kind"));
    // A key that was used for another request names no place of a body.
    let schema = "422/content/application~1problem+json/schema/required";
    assert_eq!(document.pointer(&format!("{RESPONSES}/{schema}")), None);
    let written = contract.openapi("Payments", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.operations(), contract.operations());
    assert_eq!(read.openapi("Payments", "1.0.0"), written);
    let (any, skipped) = Contract::read_any(&written).unwrap();
    assert_eq!((any, skipped), (read, Vec::new()));
}

#[test]
fn a_refusal_of_no_code_is_unread_where_no_key_is_asked() {
    let mut document = json_of(&contract(Some(Keyed::Required)));
    let operation = &mut document["paths"]["/payments"]["post"];
    operation.as_object_mut().unwrap().remove("parameters");
    let error = Contract::read(&document.to_string()).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    assert_eq!(error.at(), format!("{RESPONSES}/400"));
    let (read, skipped) = Contract::read_any(&document.to_string()).unwrap();
    assert_eq!(read.operations()[0].asks_a_key(), None);
    let mut at: Vec<&str> = skipped.iter().map(crate::Skipped::at).collect();
    at.sort_unstable();
    let refused = ["400", "403", "409", "422", "503"];
    assert_eq!(at, refused.map(|status| format!("{RESPONSES}/{status}")));
}

#[test]
fn a_kind_of_none_of_a_key_s_refusals_is_unread() {
    let mut document = json_of(&contract(Some(Keyed::Required)));
    *document
        .pointer_mut(&member("409", "kind/anyOf/0/enum"))
        .unwrap() = json!(["taken"]);
    let error = Contract::read(&document.to_string()).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    assert_eq!(error.at(), format!("{RESPONSES}/409"));
}

#[test]
fn another_header_and_a_second_of_the_key_are_unread() {
    let header = json!({ "name": HEADER, "in": "header", "required": true });
    let other = json!({ "name": "X-Tenant", "in": "header", "required": true });
    for second in [&header, &other] {
        let mut document = json_of(&contract(None));
        document["paths"]["/payments"]["post"]["parameters"] = json!([header, second]);
        let error = Contract::read(&document.to_string()).unwrap_err();
        assert_eq!(error.reason(), Kind::Unread);
        assert_eq!(error.at(), "/paths/~1payments/post/parameters/1");
    }
}

#[test]
fn a_key_of_another_writer_is_listed_as_any_header_is() {
    let mut document = json_of(&contract(None));
    document["paths"]["/payments"]["post"]["parameters"] = json!([{
        "name": "idempotency-key",
        "in": "header",
        "required": true,
        "schema": { "type": "string" },
    }]);
    let (read, skipped) = Contract::read_any(&document.to_string()).unwrap();
    assert_eq!(read.operations()[0].asks_a_key(), None);
    let listed: Vec<_> = skipped
        .iter()
        .map(|skipped| (skipped.at(), skipped.kind()))
        .collect();
    let at = "/paths/~1payments/post/parameters/0";
    assert_eq!(listed, [(at, "parameter")]);
    // Beside a refusal of Moth's, it is read in any case.
    let refused = json_of(&contract(Some(Keyed::Required)));
    let refused = refused.pointer(&format!("{RESPONSES}/409")).unwrap();
    document["paths"]["/payments"]["post"]["responses"]["409"] = refused.clone();
    let (read, skipped) = Contract::read_any(&document.to_string()).unwrap();
    assert_eq!(read.operations()[0].asks_a_key(), Some(Keyed::Required));
    assert_eq!(skipped.len(), 0);
}

#[test]
fn a_key_newly_required_or_no_longer_asked_breaks_a_client() {
    let (required, optional) = (Some(Keyed::Required), Some(Keyed::Optional));
    for (was, now, change) in [
        (None, required, ("key_required", true)),
        (optional, required, ("key_required", true)),
        (None, optional, ("key_optional", false)),
        (required, optional, ("key_optional", false)),
        (required, None, ("key_removed", true)),
        (optional, None, ("key_removed", true)),
    ] {
        let found = diff(&contract(was), &contract(now));
        let [difference] = found.differences() else {
            panic!("one change is found from {was:?} to {now:?}");
        };
        assert_eq!((difference.change.name(), difference.breaks), change);
        assert_eq!(difference.at, "POST /payments");
    }
    for same in [None, required, optional] {
        assert_eq!(
            diff(&contract(same), &contract(same)).differences().len(),
            0
        );
    }
}

#[test]
fn an_application_s_operation_is_asked_with_a_key_as_its_route_is() {
    let app = || {
        let once = Once::new(
            FakeKv::default(),
            StoppedClock::default(),
            FakeRandom::seeded(1),
            Vec::new(),
        );
        // Whom a key is of is nothing a contract says.
        let caller = |id: Option<RequestId>| id.map(|id| id.to_string());
        let paying = Group::new("/payments").idempotent(Idempotent::new(once, caller));
        App::new(())
            .post("/plain", || async { "plain" })
            .unwrap()
            .group(paying, |app| {
                app.post("", || async { "paid" })?
                    .get("", || async { "all" })
            })
            .unwrap()
    };
    let pay = || Operation::post("pay", "/payments");
    for operation in [pay(), pay().keyed(Keyed::Required)] {
        let app = app().describe(operation).unwrap();
        let said = app.contract().unwrap().operations()[0].asks_a_key();
        assert_eq!(said, Some(Keyed::Required));
    }
    for operation in [
        Operation::get("list payments", "/payments"),
        Operation::post("plain", "/plain"),
    ] {
        let app = app().describe(operation).unwrap();
        let said = app.contract().unwrap().operations()[0].asks_a_key();
        assert_eq!(said, None);
    }
    for (operation, at) in [
        (pay().keyed(Keyed::Optional), "POST /payments"),
        (
            Operation::post("plain", "/plain").keyed(Keyed::Required),
            "POST /plain",
        ),
    ] {
        let error = app().describe(operation).err().unwrap();
        assert_eq!((error.reason(), error.at()), (Kind::IdempotencyKey, at));
    }
}
