//! The example deployment of `deploy/` holds to what the handler reads: the
//! bindings it names, the route prefix that keeps a client off the path of
//! an invocation, and as many tries of a message as its consumer gives it.
//!
//! Each function's directory is the name of the job or the queue it is
//! for, which is the path the Functions host invokes it at.

#![cfg(test)]

use lunarlight_json::{Document, Node, Options, Step, Value, parse};
use lunarlight_moth_azure::{ASIDE, MESSAGE};
use lunarlight_queue::STANDARD_TRIES;

const HOST: &str = include_str!("../deploy/host.json");
const APP: &str = include_str!("../deploy/app/function.json");
const NIGHTLY: &str = include_str!("../deploy/nightly/function.json");
const ERRANDS: &str = include_str!("../deploy/errands/function.json");

fn read(text: &str) -> Document<'_> {
    parse(text, &Options::new()).unwrap()
}

/// The member at `path` of `node`.
fn at<'a>(node: Node<'a>, path: &[&str]) -> Node<'a> {
    path.iter()
        .fold(node, |node, name| node.get(Step::Key(name)).unwrap())
}

/// The text at `path` of `node`.
fn text<'a>(node: Node<'a>, path: &[&str]) -> &'a str {
    at(node, path).as_str().unwrap()
}

/// The binding numbered `index` of `function`.
fn binding<'a>(function: &'a Document<'_>, index: usize) -> Node<'a> {
    let bindings = at(function.root(), &["bindings"]);
    bindings.get(Step::Index(index)).unwrap()
}

/// The bindings of `function`, each as its type, its direction and its
/// name.
fn bindings(function: &Document<'_>) -> Vec<[String; 3]> {
    let Value::Array(bindings) = at(function.root(), &["bindings"]).value() else {
        panic!("its bindings are no array");
    };
    bindings
        .items()
        .map(|binding| ["type", "direction", "name"].map(|name| text(binding, &[name]).to_owned()))
        .collect()
}

/// `bindings`, as [`bindings`] reads them.
fn owned(bindings: &[[&str; 3]]) -> Vec<[String; 3]> {
    bindings
        .iter()
        .map(|binding| binding.map(str::to_owned))
        .collect()
}

#[test]
fn the_functions_host_forwards_each_client_s_request_under_a_prefix() {
    let host = read(HOST);
    let root = host.root();
    assert_eq!(text(root, &["version"]), "2.0");
    let forwards = at(root, &["customHandler", "enableForwardingHttpRequest"]);
    assert!(matches!(forwards.value(), Value::Bool(true)));
    let path = ["customHandler", "description", "defaultExecutablePath"];
    assert_eq!(text(root, &path), "handler");
    // A client's request reaches no path of an invocation while it is not
    // empty.
    assert_eq!(text(root, &["extensions", "http", "routePrefix"]), "api");
    let app = read(APP);
    assert_eq!(
        bindings(&app),
        owned(&[["httpTrigger", "in", "req"], ["http", "out", "res"]])
    );
    assert_eq!(text(binding(&app, 0), &["route"]), "{*path}");
}

#[test]
fn a_queue_s_message_is_tried_as_often_as_its_consumer_tries_it() {
    let host = read(HOST);
    let most = at(host.root(), &["extensions", "queues", "maxDequeueCount"]);
    assert_eq!(most.as_u64(), Some(u64::from(STANDARD_TRIES.most())));
}

#[test]
fn a_timer_s_function_fires_at_the_instants_of_its_job() {
    let nightly = read(NIGHTLY);
    assert_eq!(
        bindings(&nightly),
        owned(&[["timerTrigger", "in", "timer"]])
    );
    // Three in the morning, in six fields: the first counts the seconds.
    assert_eq!(text(binding(&nightly, 0), &["schedule"]), "0 0 3 * * *");
}

#[test]
fn a_queue_s_function_names_its_bindings_as_the_handler_does() {
    let errands = read(ERRANDS);
    assert_eq!(
        bindings(&errands),
        owned(&[["queueTrigger", "in", MESSAGE], ["queue", "out", ASIDE]])
    );
    assert_eq!(text(binding(&errands, 0), &["queueName"]), "errands");
    assert_eq!(text(binding(&errands, 1), &["queueName"]), "errands-poison");
}
