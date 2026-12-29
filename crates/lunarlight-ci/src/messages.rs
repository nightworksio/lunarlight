//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The output is a value a step of a CI job hands on, by its name.
pub(crate) const fn output_name() -> Message<'static> {
    Message::plain("ci.output.name", "the name is empty, or holds a line break, `=` or `<`")
}

/// The delimiter is a line that ends the value.
pub(crate) const fn output_delimiter() -> Message<'static> {
    Message::plain("ci.output.delimiter", "the delimiter is empty, holds a line break, or is in the name")
}

/// The delimiter is a line that ends the value.
pub(crate) const fn output_delimiter_in_value() -> Message<'static> {
    Message::plain("ci.output.delimiter_in_value", "the delimiter is in the value")
}

/// The name is that of an environment variable.
pub(crate) fn unset(name: &str) -> Message<'_> {
    let english = format!("{name} is not set");
    Message::new("ci.unset", english)
        .public("name", name)
}

/// What says that a request was refused. The status is the number a service answers with.
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what} with {status}");
    Message::new("ci.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// What says that a request was refused. The answer is what the service said of it, in its own words.
pub(crate) fn part_said<'m>(what: &'m dyn Says, answer: &'m str) -> Message<'m> {
    let english = format!("{what}: {answer}");
    Message::new("ci.part.said", english)
        .public("what", what.said())
        .private("answer", answer)
}

/// What says that an address is refused, and the fault why.
pub(crate) fn part_fault<'m>(what: &'m dyn Says, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {fault}");
    Message::new("ci.part.fault", english)
        .public("what", what.said())
        .public("fault", fault.said())
}

/// What says that nothing answered a request, and the reason how far it got.
pub(crate) fn part_unanswered<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("ci.part.unanswered", english)
        .public("what", what.said())
        .public("reason", reason.said())
}

/// What says that an answer is longer than is read.
pub(crate) fn part_limit(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is 1 byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("ci.part.limit", english)
        .public("what", what.said())
        .public("most", most)
}

/// A CI is a service that runs the jobs of a project.
pub(crate) const fn id_token_no_ci() -> Message<'static> {
    Message::plain("ci.id_token.no_ci", "no CI known here runs this job, so it has no ID token")
}

/// The CI is a service that runs jobs, by its name. An ID token is a text a job proves itself by.
pub(crate) fn id_token_unsupported(ci: &str) -> Message<'_> {
    let english = format!("{ci} hands a job no ID token in a way read here; name the variable that holds one");
    Message::new("ci.id_token.unsupported", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name. A service connection is a setting of it.
pub(crate) fn id_token_unnamed_connection<'m>(ci: &'m str, variable: &'m str) -> Message<'m> {
    let english = format!("{ci} makes an ID token for a service connection; name it, or run the step in a task that sets {variable}");
    Message::new("ci.id_token.unnamed_connection", english)
        .public("ci", ci)
        .public("variable", variable)
}

/// The CI is a service that runs jobs, by its name. `id_tokens` is a word of the job's configuration, and stays as it is.
pub(crate) fn id_token_unnamed(ci: &str) -> Message<'_> {
    let english = format!("{ci} holds an ID token in the variable the job's id_tokens names; name that variable");
    Message::new("ci.id_token.unnamed", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name.
pub(crate) fn id_token_not_set(ci: &str) -> Message<'_> {
    let english = format!("{ci} set no variable that holds the ID token");
    Message::new("ci.id_token.not_set", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name. The URL and the token are names of environment variables, and `System.AccessToken` is one of a variable of the CI.
pub(crate) fn id_token_not_mapped<'m>(ci: &'m str, url: &'m str, token: &'m str) -> Message<'m> {
    let english = format!("{ci} hands this step no {url} and {token}; map System.AccessToken into the step's environment");
    Message::new("ci.id_token.not_mapped", english)
        .public("ci", ci)
        .public("url", url)
        .public("token", token)
}

/// The CI is a service that runs jobs, by its name. The URL and the token are names of environment variables, and id-token is a word of the job's configuration.
pub(crate) fn id_token_not_granted<'m>(ci: &'m str, url: &'m str, token: &'m str) -> Message<'m> {
    let english = format!("{ci} hands this job no {url} and {token}; give the job write access to id-token in its permissions");
    Message::new("ci.id_token.not_granted", english)
        .public("ci", ci)
        .public("url", url)
        .public("token", token)
}

/// The refusal says why a credential is sent by no request. The CI is a service that runs jobs, by its name.
pub(crate) fn id_token_bad_token<'m>(refusal: &'m dyn Says, ci: &'m str) -> Message<'m> {
    let english = format!("{refusal}, so no ID token is asked of {ci}");
    Message::new("ci.id_token.bad_token", english)
        .public("refusal", refusal.said())
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name.
pub(crate) fn id_token_address(ci: &str) -> Message<'_> {
    let english = format!("{ci} names an address for ID tokens that is refused");
    Message::new("ci.id_token.address", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name.
pub(crate) fn id_token_refused(ci: &str) -> Message<'_> {
    let english = format!("{ci} refused the request for an ID token");
    Message::new("ci.id_token.refused", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name.
pub(crate) fn id_token_too_long(ci: &str) -> Message<'_> {
    let english = format!("{ci} answered the request for an ID token with more than is read");
    Message::new("ci.id_token.too_long", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name.
pub(crate) fn id_token_unanswered(ci: &str) -> Message<'_> {
    let english = format!("{ci} answered the request for an ID token with no token");
    Message::new("ci.id_token.unanswered", english)
        .public("ci", ci)
}

/// The CI is a service that runs jobs, by its name. JWT is the format the token is written in.
pub(crate) fn id_token_unreadable(ci: &str, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = format!("the ID token from {ci} is no JWT of at most {most} bytes");
    Message::new("ci.id_token.unreadable", english)
        .public("ci", ci)
        .public("most", most)
}

/// The CI is a service that runs jobs, by its name. The audience is the service a token is made for.
pub(crate) fn id_token_audience(ci: &str) -> Message<'_> {
    let english = format!("the ID token from {ci} is not meant for the audience asked");
    Message::new("ci.id_token.audience", english)
        .public("ci", ci)
}

/// An ID token is a text a job proves itself by.
pub(crate) const fn id_token_unreachable() -> Message<'static> {
    Message::plain("ci.id_token.unreachable", "the request for an ID token went unanswered")
}

/// The URL and the token are names of environment variables. The runner is the program that runs a job, and an action a part of one.
pub(crate) fn results_not_set<'m>(url: &'m str, token: &'m str) -> Message<'m> {
    let english = format!("{url} or {token} is not set; the runner hands them to an action, and a step passes them on");
    Message::new("ci.results.not_set", english)
        .public("url", url)
        .public("token", token)
}

/// The results service is the one a job keeps its cache and the files it made in.
pub(crate) const fn results_address() -> Message<'static> {
    Message::plain("ci.results.address", "the address of the results service is refused")
}

/// The results service is the one a job keeps its cache and the files it made in. The field is a name of its answer.
pub(crate) fn results_address_at(field: &str) -> Message<'_> {
    let english = format!("the address the results service answered as {field} is refused");
    Message::new("ci.results.address_at", english)
        .public("field", field)
}

/// The runtime token is a text a job proves itself by. An artifact is a file a job made.
pub(crate) const fn results_no_run() -> Message<'static> {
    Message::plain("ci.results.no_run", "the runtime token names no run and job for an artifact to belong to")
}

/// The results service is the one a job keeps its cache and the files it made in.
pub(crate) const fn results_refused() -> Message<'static> {
    Message::plain("ci.results.refused", "the results service refused the request")
}

/// The results service is the one a job keeps its cache and the files it made in.
pub(crate) const fn results_too_long() -> Message<'static> {
    Message::plain("ci.results.too_long", "the results service answered with more than is read")
}

/// The method is a request the results service knows.
pub(crate) const fn results_unanswered() -> Message<'static> {
    Message::plain("ci.results.unanswered", "the results service answered with what its method does not")
}

/// The method is a request the results service knows, and the field a name of its answer.
pub(crate) fn results_unanswered_at(field: &str) -> Message<'_> {
    let english = format!("the results service answered with what its method does not, at {field}");
    Message::new("ci.results.unanswered_at", english)
        .public("field", field)
}

/// `ok` is a field of the answer, and stays as it is.
pub(crate) const fn results_unsaid() -> Message<'static> {
    Message::plain("ci.results.unsaid", "the results service's answer does not say whether it did what it was asked: it holds no readable ok")
}

/// The results service is the one a job keeps its cache and the files it made in.
pub(crate) const fn results_not_kept() -> Message<'static> {
    Message::plain("ci.results.not_kept", "the results service did not keep what it was asked to")
}

/// The results service is the one a job keeps its cache and the files it made in.
pub(crate) const fn results_unreachable() -> Message<'static> {
    Message::plain("ci.results.unreachable", "the results service went unanswered")
}

/// uses is a word of the workflow's file, and stays as it is.
pub(crate) const fn uses_empty() -> Message<'static> {
    Message::plain("ci.uses.empty", "uses names nothing")
}

/// uses is a word of the workflow's file, and stays as it is. The runner is the program that runs a job.
pub(crate) const fn uses_expression() -> Message<'static> {
    Message::plain("ci.uses.expression", "uses holds an expression, which a runner does not evaluate there")
}

/// uses is a word of the workflow's file, and stays as it is. A ref is the version of an action.
pub(crate) const fn uses_no_reference() -> Message<'static> {
    Message::plain("ci.uses.no_reference", "uses names an action with no ref after an @")
}

/// uses is a word of the workflow's file, and stays as it is, as do the four forms.
pub(crate) const fn uses_malformed() -> Message<'static> {
    Message::plain("ci.uses.malformed", "uses is not owner/repository[/path]@ref, https://host/owner/repository[/path]@ref, ./path or docker://image")
}

/// What is a message of its own.
pub(crate) fn workflow_line(line: impl Into<Whole>, what: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let english = format!("line {line}: {what}");
    Message::new("ci.workflow.line", english)
        .public("line", line)
        .public("what", what.said())
}

/// The runner is the program that runs a job.
pub(crate) const fn workflow_shape() -> Message<'static> {
    Message::plain("ci.workflow.shape", "a value is not in the shape a runner reads a workflow in")
}

/// A step is one command of a job, and its output a value it hands on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_output_what() -> Sentence<'static> {
    Sentence::plain("ci.explained.output.what", "A step's output could not be written.")
}

/// A step is one command of a job.
#[cfg(feature = "problem")]
pub(crate) const fn explained_output_means() -> Sentence<'static> {
    Sentence::plain("ci.explained.output.means", "Nothing was written, so no later step reads it.")
}

/// The output is a value a step hands on, by its name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_output_name() -> Sentence<'static> {
    Sentence::plain("ci.explained.output.name", "Name the output with no line break, `=` or `<` in it.")
}

/// The delimiter is a line that ends the value. The runner is the program that runs a job.
#[cfg(feature = "problem")]
pub(crate) const fn explained_output_delimiter() -> Sentence<'static> {
    Sentence::plain("ci.explained.output.delimiter", "Draw a new delimiter at random, one line long, as the runner's toolkit does.")
}

/// The variable is one of the environment a job runs in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_what() -> Sentence<'static> {
    Sentence::plain("ci.explained.unset.what", "A variable the job needs is not set.")
}

/// It is said of a variable a job needs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_means() -> Sentence<'static> {
    Sentence::plain("ci.explained.unset.means", "Nothing that needs it is done.")
}

/// A CI is a service that runs the jobs of a project.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_todo() -> Sentence<'static> {
    Sentence::plain("ci.explained.unset.todo", "Set the variable for the job, as its CI's documentation says, or run the job where its CI sets it.")
}

/// An ID token is a text a job proves itself by. A run is one time a CI runs a project's jobs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_what() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.what", "The run's ID token could not be had.")
}

/// The token is one a job proves itself by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_means() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.means", "Nothing that takes the token is reached without it.")
}

/// A CI is a service that runs the jobs of a project.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_other_ci() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.other_ci", "Run the job on a CI that issues ID tokens, or name the variable that holds one.")
}

/// A CI is a service that runs the jobs of a project.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_give() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.give", "Give the job its ID token as its CI's documentation says, and name what the CI leaves to the job.")
}

/// A login is a name and a password before the host of an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_address() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.address", "Run the job where the CI's address for ID tokens is https, with no login in it.")
}

/// The audience is the service a token is made for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_audience() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.audience", "Ask for the audience the token is made for, or have the CI make it for the one asked.")
}

/// A CI is a service that runs the jobs of a project.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_token_again() -> Sentence<'static> {
    Sentence::plain("ci.explained.id_token.again", "Ask again; if the CI answers the same, read what it said.")
}

/// uses: is a word of the workflow's file, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uses_what() -> Sentence<'static> {
    Sentence::plain("ci.explained.uses.what", "A uses: names nothing a runner runs.")
}

/// The runner is the program that runs a job, and a workflow the file that says which jobs there are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uses_means() -> Sentence<'static> {
    Sentence::plain("ci.explained.uses.means", "The runner refuses the workflow before any of its jobs starts.")
}

/// The four forms stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uses_todo() -> Sentence<'static> {
    Sentence::plain("ci.explained.uses.todo", "Write it as owner/repository[/path]@ref, https://host/owner/repository[/path]@ref on Forgejo, ./path or docker://image, with no expression.")
}

/// A workflow is the file that says which jobs a CI runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_workflow_what() -> Sentence<'static> {
    Sentence::plain("ci.explained.workflow.what", "A workflow could not be read.")
}

/// It is said of a workflow, the file that says which jobs a CI runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_workflow_means() -> Sentence<'static> {
    Sentence::plain("ci.explained.workflow.means", "Nothing in it is checked.")
}

/// The line is the one the detail names, a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_workflow_shape() -> Sentence<'static> {
    Sentence::plain("ci.explained.workflow.shape", "Write the value at that line in the shape the runner reads.")
}

/// YAML is the format the file is written in, and a key a name in it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_workflow_yaml() -> Sentence<'static> {
    Sentence::plain("ci.explained.workflow.yaml", "Write the file as YAML within the bounds it is read in, each key once.")
}

/// The results service is the one a job keeps its cache and the files it made in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_what() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.what", "The results service could not be asked.")
}

/// The service is the one a job keeps its cache and the files it made in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_unknown() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.unknown", "Whether the service did what it was asked, or holds what it was asked for, is not known.")
}

/// The cache holds files between two runs, and an artifact is a file a job made.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_nothing() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.nothing", "Nothing was saved to or restored from the cache, and no artifact was kept.")
}

/// The two names are those of environment variables, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_pass_on() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.pass_on", "Pass on the ACTIONS_RESULTS_URL and ACTIONS_RUNTIME_TOKEN the runner hands an action.")
}

/// A login is a name and a password before the host of an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_address() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.address", "Reach the results service and its storage at an https address with no login in it.")
}

/// The toolkit is the program GitHub publishes to ask the service with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_look_up() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.look_up", "Look up what the service holds before doing it again; check its toolkit if it answers the same.")
}

/// The toolkit is the program GitHub publishes to ask the service with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_results_again() -> Sentence<'static> {
    Sentence::plain("ci.explained.results.again", "Ask again; GitHub changes the service as its toolkit changes, so check the toolkit if it answers the same.")
}
