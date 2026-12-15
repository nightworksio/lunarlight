use super::*;

fn id(text: &str) -> RequestId {
    RequestId::new(text).unwrap()
}

#[test]
fn an_id_is_held_only_where_a_path_carries_it_as_it_is() {
    for held in [
        "8476a536-e9f4-11e8-9739-2dfe598c3fcd",
        "A.b_c~d",
        "7",
        "...a",
    ] {
        assert_eq!(
            RequestId::new(held).map(|id| id.to_string()).as_deref(),
            Some(held)
        );
        assert_eq!(id(held).as_str(), held);
    }
    for refused in [
        "", ".", "..", "...", "a/b", "a b", "a?b", "a#b", "a%2Fb", "..\u{e9}", "a\nb",
    ] {
        assert_eq!(RequestId::new(refused), None, "{refused:?}");
    }
}

#[test]
fn a_context_says_what_it_was_given_and_nothing_else() {
    let context = Context::new(id("request-1"));
    assert_eq!(context.id(), &id("request-1"));
    assert_eq!(context.deadline(), None);
    assert_eq!(context.function_arn(), None);
    assert_eq!(context.trace_id(), None);
    let at = Timestamp::from_millisecond(1_542_409_706_888).unwrap();
    assert_eq!(context.with_deadline(at).deadline(), Some(at));
    let full = Context {
        id: id("request-2"),
        deadline: None,
        function_arn: Some(
            "arn:aws:lambda:us-east-2:123456789012:function:custom-runtime".to_owned(),
        ),
        trace_id: Some(
            "Root=1-5bef4de7-ad49b0e87f6ef6c87fc2e700;Parent=9a9197af755a6419;Sampled=1".to_owned(),
        ),
    };
    assert_eq!(
        full.function_arn(),
        Some("arn:aws:lambda:us-east-2:123456789012:function:custom-runtime")
    );
    assert_eq!(
        full.trace_id(),
        Some("Root=1-5bef4de7-ad49b0e87f6ef6c87fc2e700;Parent=9a9197af755a6419;Sampled=1")
    );
}

#[test]
fn an_invocation_shows_its_event_by_its_length_alone() {
    let invocation = Invocation::new(Context::new(id("request-1")), r#"{"token":"hunter2"}"#);
    let shown = format!("{invocation:?}");
    assert!(shown.contains("19 bytes"), "{shown}");
    let one = Invocation::new(Context::new(id("request-1")), "1");
    assert!(format!("{one:?}").contains("event: 1 byte }"), "{one:?}");
    assert!(shown.contains("request-1"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(invocation.event(), br#"{"token":"hunter2"}"#);
    assert_eq!(invocation.context(), &Context::new(id("request-1")));
    let (context, event) = invocation.into_parts();
    assert_eq!(context, Context::new(id("request-1")));
    assert_eq!(event, br#"{"token":"hunter2"}"#);
}
