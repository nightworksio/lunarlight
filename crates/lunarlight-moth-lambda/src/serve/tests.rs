use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

use lunarlight_aws_lambda::{Function, Invocation, RuntimeError};
use lunarlight_http::Method::{Get, Post};
use lunarlight_http::{Headers, Response};
use lunarlight_moth::{After, App, Later, Leave};
use lunarlight_port::Boxed;
use lunarlight_rand::Undrawn;
use lunarlight_secret::SecretText;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};

use super::*;
use crate::handed::Waited;
use crate::testing::{RUNTIME, clock, handed, runtime, taken};

type Tested = Host<Arc<ScriptedHttp>, StoppedClock, Undrawn>;

/// The host the application is built for, over `http`, which the test
/// keeps and ends: the application's client, which no test here sends
/// through.
fn host(http: &Arc<ScriptedHttp>) -> Tested {
    let vars: BTreeMap<&str, &str> = [
        ("AWS_REGION", "eu-west-1"),
        ("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
        ("AWS_SECRET_ACCESS_KEY", "a-secret-key"),
    ]
    .into();
    let read = |name: &str| vars.get(name).map(|value| (*value).to_owned());
    Host::from_vars(read, Arc::clone(http), clock(), Undrawn).unwrap()
}

/// The body of the one failure the runtime API was told the function could
/// not start with.
fn told(api: &ScriptedHttp) -> String {
    let sent = api.sent();
    assert_eq!(sent.len(), 1);
    let request = sent.first().unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        format!("{RUNTIME}/init/error")
    );
    String::from_utf8(request.body.clone()).unwrap()
}

#[test]
fn a_function_built_and_started_takes_invocations_until_the_runtime_api_is_gone() {
    let http = Arc::new(ScriptedHttp::default());
    let gone = Response::new(503, Headers::new(), "");
    let api = ScriptedHttp::default().answering(Get, format!("{RUNTIME}/invocation/next"), gone);
    let ended = answered(served(
        &runtime(),
        &api,
        Ok(host(&http)),
        |host: Tested| async move {
            assert_eq!(host.region(), "eu-west-1");
            Lambda::new(App::new(()))
        },
    ))
    .unwrap();
    assert_eq!(ended.kind(), "stopped");
    assert!(matches!(ended, ServeError::Stopped(RunError::Refused(503))));
    api.finish().unwrap();
    http.finish().unwrap();
}

/// What keeps, as its work is done, what each host said it does then.
struct Asked(Arc<Mutex<Vec<Then>>>);

impl After for Asked {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let asked = Arc::clone(&self.0);
        Some(Box::pin(async move {
            asked.lock().unwrap().push(then);
        }))
    }
}

#[test]
fn the_work_after_each_answer_is_done_before_the_next_invocation_is_asked_for() {
    let http = Arc::new(ScriptedHttp::default());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let next = format!("{RUNTIME}/invocation/next");
    let gone = Response::new(503, Headers::new(), "");
    let api = ScriptedHttp::default()
        .answering(Get, next.clone(), handed("r-1", r#"{"hello":"world"}"#))
        .answering(Post, format!("{RUNTIME}/invocation/r-1/error"), taken())
        .answering(Get, next, gone);
    let after = Asked(Arc::clone(&asked));
    let ended = answered(served(
        &runtime(),
        &api,
        Ok(host(&http)),
        |_: Tested| async move { Lambda::new(App::new(()).after(after)) },
    ))
    .unwrap();
    assert!(matches!(ended, ServeError::Stopped(RunError::Refused(503))));
    assert_eq!(*asked.lock().unwrap(), [Then::Stops]);
    api.finish().unwrap();
    http.finish().unwrap();
}

/// What leaves work for each event of the program's own, and answers.
struct Leaving(Leave, Arc<Mutex<Vec<&'static str>>>);

impl Function for Leaving {
    fn invoked(&self, _: Invocation) -> impl Future<Output = Result<SecretText, Failure>> + Send {
        std::future::ready(self.left())
    }
}

impl Leaving {
    fn left(&self) -> Result<SecretText, Failure> {
        let done = Arc::clone(&self.1);
        let place = self.0.place().map_err(|busy| {
            let said = busy.to_string();
            Failure::new("Own.Busy", said)
        })?;
        let work = async move { done.lock().unwrap().push("worked") };
        place.leave("release", work, |_| async {});
        self.1.lock().unwrap().push("answered");
        Ok(SecretText::plain("{}"))
    }
}

#[tokio::test]
async fn work_left_for_an_event_of_the_program_s_own_is_done_before_the_next_is_asked_for() {
    let http = Arc::new(ScriptedHttp::default());
    let done = Arc::new(Mutex::new(Vec::new()));
    let next = format!("{RUNTIME}/invocation/next");
    let gone = Response::new(503, Headers::new(), "");
    let api = ScriptedHttp::default()
        .answering(Get, next.clone(), handed("r-1", r#"{"release":7}"#))
        .answering(Post, format!("{RUNTIME}/invocation/r-1/response"), taken())
        .answering(Get, next, gone);
    let leave = Leave::new(Later::new(NonZeroUsize::MIN), Waited);
    let own = Leaving(leave.clone(), Arc::clone(&done));
    let ended = served(&runtime(), &api, Ok(host(&http)), |_: Tested| async move {
        Lambda::new(App::new(()).leaving(&leave)).map(|lambda| lambda.otherwise(own))
    })
    .await;
    assert!(matches!(ended, ServeError::Stopped(RunError::Refused(503))));
    assert_eq!(*done.lock().unwrap(), ["answered", "worked"]);
    api.finish().unwrap();
    http.finish().unwrap();
}

#[test]
fn a_function_with_no_work_after_its_answers_asks_for_the_next_invocation_at_once() {
    let http = Arc::new(ScriptedHttp::default());
    let next = format!("{RUNTIME}/invocation/next");
    let gone = Response::new(503, Headers::new(), "");
    let api = ScriptedHttp::default()
        .answering(Get, next.clone(), handed("r-1", "{}"))
        .answering(Post, format!("{RUNTIME}/invocation/r-1/error"), taken())
        .answering(Get, next.clone(), handed("r-2", "{}"))
        .answering(Post, format!("{RUNTIME}/invocation/r-2/error"), taken())
        .answering(Get, next, gone);
    let ended = answered(served(
        &runtime(),
        &api,
        Ok(host(&http)),
        |_: Tested| async move { Lambda::new(App::new(())) },
    ))
    .unwrap();
    assert!(matches!(ended, ServeError::Stopped(RunError::Refused(503))));
    // Each invocation was answered, and the next asked for, in turn.
    api.finish().unwrap();
    http.finish().unwrap();
}

#[test]
fn a_host_that_cannot_be_read_is_told_to_lambda_and_nothing_is_built() {
    let api = ScriptedHttp::default().answering(Post, format!("{RUNTIME}/init/error"), taken());
    let unread = Failure::new(UNSTARTED, "the variable AWS_REGION is not set");
    let ended = answered(served(
        &runtime(),
        &api,
        Err::<Tested, _>(unread.clone()),
        |_: Tested| async { Lambda::new(App::new(())) },
    ))
    .unwrap();
    assert!(matches!(&ended, ServeError::Unstarted(failure) if *failure == unread));
    assert_eq!(ended.kind(), "unstarted");
    assert_eq!(told(&api), unread.written());
    api.finish().unwrap();
}

#[test]
fn a_build_that_fails_is_told_to_lambda_with_its_words_withheld() {
    let http = Arc::new(ScriptedHttp::default());
    let api = ScriptedHttp::default().answering(Post, format!("{RUNTIME}/init/error"), taken());
    let ended = answered(served(
        &runtime(),
        &api,
        Ok(host(&http)),
        |_: Tested| async { Err::<Lambda<()>, _>("no table: postgres://app:hunter2@db/app") },
    ))
    .unwrap();
    let ServeError::Unstarted(failure) = ended else {
        panic!("a build that fails is no start");
    };
    assert_eq!(failure.kind(), UNSTARTED);
    assert!(failure.message().starts_with("no table:"), "{failure}");
    assert!(!failure.message().contains("hunter2"), "{failure}");
    assert_eq!(told(&api), failure.written());
    api.finish().unwrap();
    http.finish().unwrap();
}

#[test]
fn a_start_step_that_fails_is_told_to_lambda_by_its_name() {
    let http = Arc::new(ScriptedHttp::default());
    let api = ScriptedHttp::default().answering(Post, format!("{RUNTIME}/init/error"), taken());
    let ended = answered(served(
        &runtime(),
        &api,
        Ok(host(&http)),
        |_: Tested| async {
            let app = App::new(()).starting("migrate", async {
                Err::<(), io::Error>(io::Error::other("the database said hunter2"))
            });
            Lambda::new(app)
        },
    ))
    .unwrap();
    let ServeError::Unstarted(failure) = ended else {
        panic!("a step that fails is no start");
    };
    assert!(failure.message().contains("migrate"), "{failure}");
    assert!(!failure.message().contains("hunter2"), "{failure}");
    api.finish().unwrap();
    http.finish().unwrap();
}

#[test]
fn a_runtime_api_that_breaks_as_it_is_told_stops_the_function() {
    let broken = Response::new(500, Headers::new(), "");
    let api = ScriptedHttp::default().answering(Post, format!("{RUNTIME}/init/error"), broken);
    let unread = Failure::new(UNSTARTED, "no host");
    let ended = answered(served(
        &runtime(),
        &api,
        Err::<Tested, _>(unread),
        |_: Tested| async { Lambda::new(App::new(())) },
    ))
    .unwrap();
    assert!(matches!(ended, ServeError::Stopped(RunError::Refused(500))));
    api.finish().unwrap();
}

#[test]
fn a_program_not_run_by_lambda_ends_before_anything_starts() {
    let ended = serve(
        |_: &str| None,
        Policy::STANDARD,
        |_: LambdaHost| async { Lambda::new(App::new(())) },
    );
    assert!(matches!(ended, ServeError::NotLambda(RuntimeError::Unset)));
    assert_eq!(ended.kind(), "not_lambda");
    assert!(
        ended
            .to_string()
            .starts_with("this is no Lambda function: ")
    );
    let elsewhere = serve(
        |_: &str| Some("127.0.0.1:9001/elsewhere".to_owned()),
        Policy::STANDARD,
        |_: LambdaHost| async { Lambda::new(App::new(())) },
    );
    assert!(matches!(
        elsewhere,
        ServeError::NotLambda(RuntimeError::NotAnAddress)
    ));
}

/// A runtime API at an address of this machine where nothing listens.
fn nowhere(name: &str) -> Option<String> {
    (name == "AWS_LAMBDA_RUNTIME_API").then(|| "127.0.0.1:1".to_owned())
}

#[test]
fn a_function_that_cannot_be_hosted_did_not_start_where_lambda_cannot_be_told() {
    // The host cannot be read, with no credentials; and no client is built
    // of a policy that leaves names unchecked. Lambda is not reached, which
    // is no answer of its runtime API's.
    let unchecked = BuildError::Unchecked.to_string();
    let cases = [
        (
            Policy::STANDARD,
            "the variable AWS_ACCESS_KEY_ID is not set",
        ),
        (
            Policy::STANDARD.outward(Outward::NamesUnchecked),
            unchecked.as_str(),
        ),
    ];
    for (policy, why) in cases {
        let ended = serve(nowhere, policy, |_: LambdaHost| async {
            Lambda::new(App::new(()))
        });
        assert!(matches!(ended, ServeError::Unstarted(_)), "{ended:?}");
        assert!(ended.to_string().contains(why), "{ended}");
    }
}

#[test]
fn each_end_is_named_and_says_why() {
    let ended = [
        ServeError::NoRuntime(io::Error::other("no threads")),
        ServeError::NoClient(BuildError::Unchecked),
        ServeError::Unstarted(Failure::new(UNSTARTED, "no table")),
        ServeError::Stopped(RunError::Refused(500)),
    ];
    let said: Vec<(&str, String)> = ended
        .iter()
        .map(|ended| (ended.kind(), ended.to_string()))
        .collect();
    assert_eq!(
        said,
        [
            (
                "no_runtime",
                "tokio's runtime could not be made: no threads".to_owned()
            ),
            (
                "no_client",
                format!(
                    "the client of the runtime API could not be built: {}",
                    BuildError::Unchecked
                )
            ),
            (
                "unstarted",
                "the function did not start: Moth.Unstarted: no table".to_owned()
            ),
            (
                "stopped",
                "the function stopped: the runtime API answered 500".to_owned()
            ),
        ]
    );
}
