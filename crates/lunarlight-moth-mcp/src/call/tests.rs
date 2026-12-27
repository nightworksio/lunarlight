use http::StatusCode;
use lunarlight_moth::{App, Handler, Logger, Part, Refusal, TestHost};
use lunarlight_testkit::answered;

use super::*;
use crate::testing::City;

/// What `call` gives for `arguments`, where it runs.
fn given<C, Args, F>(call: &F, arguments: &str, context: C) -> Result<ToolResult, String>
where
    C: Send + Sync + 'static,
    F: Call<C, Args> + Clone,
{
    /// A handler that calls a tool, for the post a tool is called for.
    struct Calls<F>(Arc<F>, String, Arc<std::sync::Mutex<Option<Called>>>);

    impl<C, Args, F: Call<C, Args>> Handler<C, Args> for Calls<F> {
        fn wiring() -> Wiring {
            F::wiring()
        }

        fn call(&self, incoming: Incoming, context: &Arc<C>) -> lunarlight_moth::Answering {
            let called = <F as Call<C, Args>>::call(&self.0, &self.1, &incoming, context);
            *self.2.lock().unwrap() = Some(called);
            lunarlight_moth::Answering::ready(().answer())
        }
    }

    let kept = Arc::new(std::sync::Mutex::new(None));
    let calls = Calls(
        Arc::new(call.clone()),
        arguments.to_owned(),
        Arc::clone(&kept),
    );
    let app = App::new(context).post::<_, Args>("/", calls).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let request = http::Request::post("/").body(Vec::new()).unwrap();
    answered(host.answer(request)).unwrap();
    let called = kept.lock().unwrap().take().unwrap();
    match called.0 {
        Reached::Running(running) => answered(running)
            .unwrap()
            .map_err(|error| error.error().map_or_else(String::new, ToString::to_string)),
        Reached::Refused(_) => Err("refused".to_owned()),
    }
}

/// An extractor that lets nobody past.
struct Nobody;

impl<C> Extract<C> for Nobody {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Err(StatusCode::FORBIDDEN)
    }
}

/// What a tool's future needs no more than a text for.
struct Context;

impl lunarlight_moth::Holds<&'static str> for Context {
    fn part(&self) -> &'static str {
        "part"
    }
}

const ARGUMENTS: &str = r#"{"city":"Utrecht"}"#;

fn text(said: &str) -> ToolResult {
    ToolResult::new(vec![lunarlight_mcp::Content::text(said)])
}

#[test]
fn a_tool_takes_its_arguments_and_what_the_application_holds() {
    let nothing = || async { "nothing" };
    assert_eq!(given(&nothing, "{}", Context), Ok(text("nothing")));
    let input = |Input(City { city }): Input<City>| async move { city };
    assert_eq!(given(&input, ARGUMENTS, Context), Ok(text("Utrecht")));
    let part = |Part(part): Part<&'static str>, _: Logger| async move { part };
    assert_eq!(given(&part, "{}", Context), Ok(text("part")));
    let both = |Input(City { city }): Input<City>, Part(part): Part<&'static str>| async move {
        format!("{city} {part}")
    };
    assert_eq!(given(&both, ARGUMENTS, Context), Ok(text("Utrecht part")));
}

#[test]
fn a_tool_an_extractor_refuses_is_not_called() {
    let alone = |_: Nobody| async { "called" };
    assert_eq!(given(&alone, "{}", ()), Err("refused".to_owned()));
    // It answers before the arguments, which are no city, fail the tool.
    let with = |_: Input<City>, _: Logger, _: Nobody| async { "called" };
    assert_eq!(given(&with, "{}", ()), Err("refused".to_owned()));
}

#[test]
fn arguments_that_are_not_their_type_are_a_failure_the_application_mends() {
    let input = |_: Input<City>| async { "called" };
    let with = |_: Input<City>, _: Logger| async { "called" };
    for failed in [given(&input, "{}", ()), given(&with, "{}", ())] {
        let words = failed.unwrap_err();
        assert!(!words.is_empty() && words != "refused", "{words}");
    }
}

#[test]
fn a_tool_is_wired_to_what_each_of_its_extractors_is() {
    fn needs<C, Args, F: Call<C, Args>>(_: &F) -> String {
        format!("{:?}", F::wiring())
    }
    let progress = |_: Input<City>, _: crate::Progress| async {};
    let alone = |_: Logger, _: crate::Progress| async {};
    let told = "a tool's progress to tell, which `Mounted::mcp_streamed` gives";
    assert!(needs::<(), _, _>(&progress).contains(told));
    assert!(needs::<(), _, _>(&alone).contains(told));
    assert!(!needs::<(), _, _>(&|| async {}).contains(told));
    assert!(!needs::<(), _, _>(&|_: Input<City>| async {}).contains(told));
}

#[test]
fn it_prints_nothing_of_a_call() {
    let shown = format!("{:?}", Input("hunter2"));
    assert!(!shown.contains("hunter2") && shown.starts_with("Input("));
    let failed = Called::failed(ToolError::shown("hunter2"));
    assert_eq!(format!("{failed:?}"), "Called(running)");
    let refused = Called::refused(Refusal::NotFound);
    assert_eq!(format!("{refused:?}"), "Called(refused)");
}
