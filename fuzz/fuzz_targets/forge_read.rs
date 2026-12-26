//! `lunarlight_forge`'s flows read any answer without stopping the process.
//!
//! The first byte picks the forge, whether the answer has a `Link`, and
//! the call: one issue, pull request, commit, release, file or branch, a
//! listing of any of the first four or a tree, a comment, a pull request or
//! a branch made, a change of one file or several written, a commit's
//! checks, a branch's required checks, a comment or a pull request kept, a
//! GitHub App's installation looked up, its token asked for or revoked, a
//! tag or a milestone or a listing of them, deployments and a deployment's
//! statuses, variables, one read or one made, a job started again, a pull
//! request queued or taken out of its queue, security alerts, and an
//! organization's packages, a package's versions or its activity, or many
//! files read in one GraphQL query or written in one GraphQL commit, or
//! whose account the token is, a status set or a check run made, a tree
//! whose absence is confirmed, files or a whole tree written from a known
//! head, several repositories' releases and tags in one query, or a GitLab
//! token read by itself. The second picks the status from a few a forge
//! answers with. With a `Link`, the text up to the first newline is its
//! value and the rest is the body; without, all of it is the body.
//!
//! A listing's next page is below the API it was asked of, and what it
//! found is within the most items it reads. An item read is one that was
//! asked for, and an error has a kind.

#![no_main]

#[path = "service_response.rs"]
mod service_response;

use libfuzzer_sys::fuzz_target;
use lunarlight_forge::{
    Api, Error, Flow, Forge, Limits, Member, Repository, Step, VariableOptions, Which,
};
use lunarlight_http::Response;

/// The statuses the second byte picks from.
const STATUSES: [u16; 11] = [200, 201, 304, 400, 401, 403, 404, 409, 412, 422, 429];

/// A commit sha a branch is made from.
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// The most items a listing reads here, small so that a page reaches it.
const MOST: usize = 3;

/// What a kind's name is written with.
fn named(error: &Error) {
    let kind = error.kind();
    assert!(!kind.is_empty());
    assert!(
        kind.bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    );
    let _ = (error.to_string(), format!("{error:?}"));
}

/// What `flow` makes of `response`, its next page held below `base`.
fn answered<F: Flow<Error = Error>>(
    mut flow: F,
    response: Response,
    base: &str,
    most: Option<usize>,
) where
    F::Output: Found,
{
    flow.start();
    match flow.answer(response) {
        Err(error) => named(&error),
        Ok(Step::Send(next)) => {
            let url = next.url.expose();
            assert!(url.starts_with(&format!("{base}/")), "{}", url.as_str());
        }
        Ok(Step::Done(found)) => {
            if let (Some(most), Some(count)) = (most, found.count()) {
                assert!(count <= most);
            }
            let _ = format!("{:?}", found.count());
        }
    }
}

/// How many items a flow found, where it lists them.
trait Found {
    fn count(&self) -> Option<usize>;
}

impl<T> Found for Option<lunarlight_forge::Listed<T>> {
    fn count(&self) -> Option<usize> {
        self.as_ref().map(|listed| listed.items().len())
    }
}

macro_rules! single {
    ($($type:ty),*) => {$(
        impl Found for Option<$type> {
            fn count(&self) -> Option<usize> {
                None
            }
        }
        impl Found for $type {
            fn count(&self) -> Option<usize> {
                None
            }
        }
    )*};
}

single!(
    lunarlight_forge::Issue,
    lunarlight_forge::PullRequest,
    lunarlight_forge::Commit,
    lunarlight_forge::Release,
    lunarlight_forge::Comment,
    lunarlight_forge::File,
    lunarlight_forge::Branch,
    lunarlight_forge::Committed,
    lunarlight_forge::Required,
    lunarlight_forge::Kept<lunarlight_forge::Comment>,
    lunarlight_forge::Kept<lunarlight_forge::PullRequest>,
    Vec<Option<Vec<u8>>>,
    lunarlight_forge::Installation,
    lunarlight_forge::InstallationToken,
    lunarlight_forge::Tag,
    lunarlight_forge::Milestone,
    lunarlight_forge::Variable,
    lunarlight_forge::Identity,
    lunarlight_forge::CommitStatus,
    lunarlight_forge::CheckRun,
    lunarlight_forge::TokenInfo,
    Vec<lunarlight_forge::Found>
);

/// A token revoked finds nothing.
impl Found for () {
    fn count(&self) -> Option<usize> {
        None
    }
}

fn repository(pick: u8) -> Repository {
    let api = match pick % 3 {
        0 => Api::github(),
        1 => Api::gitlab(),
        _ => Api::codeberg(),
    };
    let path = if pick % 3 == 1 {
        "group/sub/app"
    } else {
        "acme/app"
    };
    api.limits(Limits::default().items(MOST).page(2))
        .repository(path)
        .unwrap()
}

fuzz_target!(|data: &[u8]| {
    let [first, second, rest @ ..] = data else {
        return;
    };
    let repository = repository(*first);
    let status = STATUSES[usize::from(*second) % STATUSES.len()];
    let response = service_response::response(status, (first & 0x80 != 0).then_some("Link"), rest);
    let base = repository.api().base().to_owned();
    let revision = || lunarlight_forge::Revision::new(SHA);
    let one = lunarlight_forge::Change::new("m").update("a/b", b"x", revision());
    let several = one.clone().create("c", b"").delete("d", revision());
    // A GitHub App's calls are GitHub's alone, whichever forge was picked.
    let app = Api::github().limits(Limits::default().items(MOST).page(2));
    let github = app.base().to_owned();
    let narrowing = lunarlight_forge::Narrowing::new()
        .repository("app")
        .permission("contents", "read");
    // GitLab's vulnerabilities are asked of its GraphQL API, beside its REST
    // one, and a GitHub merge queue's of GitHub's, below its base.
    let graphql = base.strip_suffix("/v4").unwrap_or(&base).to_owned();
    let owner = repository.api().organization("acme").unwrap();
    match (first >> 2) % 50 {
        0 => answered(repository.issue(7).unwrap(), response, &base, None),
        1 => answered(repository.pull(7).unwrap(), response, &base, None),
        2 => answered(repository.commit("abc").unwrap(), response, &base, None),
        3 => answered(repository.release("v1").unwrap(), response, &base, None),
        4 => answered(repository.issues(Which::All), response, &base, Some(MOST)),
        5 => answered(repository.pulls(Which::Open), response, &base, Some(MOST)),
        6 => answered(
            repository.commits(None).unwrap(),
            response,
            &base,
            Some(MOST),
        ),
        7 => answered(repository.releases(), response, &base, Some(MOST)),
        8 => answered(
            repository.comment_on_pull(7, "x").unwrap(),
            response,
            &base,
            None,
        ),
        9 => answered(
            repository
                .open_pull(&lunarlight_forge::NewPull::new("t", "h", "main"))
                .unwrap(),
            response,
            &base,
            None,
        ),
        10 => answered(
            repository.file("main", "a/b").unwrap(),
            response,
            &base,
            None,
        ),
        11 => answered(repository.branch("main").unwrap(), response, &base, None),
        12 => answered(
            repository.create_branch("b", SHA).unwrap(),
            response,
            &base,
            None,
        ),
        13 => answered(
            repository.tree("main", Some("a")).unwrap(),
            response,
            &base,
            Some(MOST),
        ),
        14 => answered(
            repository.commit_files("main", &one).unwrap(),
            response,
            &base,
            None,
        ),
        15 => answered(
            repository.commit_files("main", &several).unwrap(),
            response,
            &base,
            None,
        ),
        16 => answered(
            repository.checks("abc").unwrap(),
            response,
            &base,
            Some(MOST),
        ),
        17 => answered(
            repository.required_checks("main").unwrap(),
            response,
            &base,
            None,
        ),
        18 => answered(
            repository
                .keep_comment(lunarlight_forge::On::Pull(7), "bot", "report", "x")
                .unwrap(),
            response,
            &base,
            None,
        ),
        19 => answered(
            app.installation(lunarlight_forge::Installed::Owner("acme"))
                .unwrap(),
            response,
            &github,
            None,
        ),
        20 => answered(
            app.installation_token(9, &narrowing).unwrap(),
            response,
            &github,
            None,
        ),
        21 => answered(
            app.revoke_installation_token().unwrap(),
            response,
            &github,
            None,
        ),
        22 => answered(repository.tag("release/v1").unwrap(), response, &base, None),
        23 => answered(repository.tags(), response, &base, Some(MOST)),
        24 => answered(repository.milestone(3).unwrap(), response, &base, None),
        25 => answered(
            repository.milestones(Which::Open),
            response,
            &base,
            Some(MOST),
        ),
        26 => {
            if let Ok(flow) = repository.deployments(Some("production")) {
                answered(flow, response, &base, Some(MOST));
            }
        }
        27 => {
            if let Ok(flow) = repository.deployment_statuses(41) {
                answered(flow, response, &base, Some(MOST));
            }
        }
        28 => answered(repository.variables(), response, &base, Some(MOST)),
        29 => answered(
            repository.variable("REGION").unwrap(),
            response,
            &base,
            None,
        ),
        30 => answered(
            repository
                .create_variable("REGION", "eu", VariableOptions::new())
                .unwrap(),
            response,
            &base,
            None,
        ),
        31 => answered(repository.rerun_job(9).unwrap(), response, &base, None),
        32 => {
            if let Ok(flow) = repository.enqueue(7, SHA) {
                answered(flow, response, &graphql, None);
            }
        }
        33 => {
            if let Ok(flow) = repository.dequeue(7) {
                answered(flow, response, &graphql, None);
            }
        }
        34 => {
            let tool = Some(lunarlight_forge::AlertTool::CodeScanning);
            if let Ok(flow) = repository.alerts(tool, Which::Open) {
                answered(flow, response, &graphql, Some(MOST));
            }
        }
        35 => {
            if let Ok(flow) = owner.packages(Some("npm")) {
                answered(flow, response, &base, Some(MOST));
            }
        }
        36 => {
            if let Ok(flow) = owner.package_versions("npm", "app") {
                answered(flow, response, &base, Some(MOST));
            }
        }
        37 => {
            if let Ok(flow) = owner.activity() {
                answered(flow, response, &base, Some(MOST));
            }
        }
        40 => {
            if let Ok(flow) = repository.commit_files_graphed("main", &several) {
                answered(flow, response, &graphql, None);
            }
        }
        39 => {
            let files = [
                lunarlight_forge::FileAt::new("main", "a"),
                lunarlight_forge::FileAt::new("main", "b/c"),
            ];
            if let Ok(flow) = repository.texts(&files) {
                answered(flow, response, &graphql, None);
            }
        }
        41 => answered(repository.api().identity(), response, &base, None),
        42 => {
            let passed = lunarlight_forge::NewStatus::new(lunarlight_forge::StatusState::Passed);
            if let Ok(flow) = repository.set_status(SHA, &passed.context("lint")) {
                answered(flow, response, &base, None);
            }
        }
        43 => {
            let run = lunarlight_forge::NewCheckRun::new("lint", SHA);
            if let Ok(flow) = repository.create_check_run(&run) {
                answered(flow, response, &base, None);
            }
        }
        44 => answered(
            repository.confirmed_tree("main", Some("a/b")).unwrap(),
            response,
            &base,
            Some(MOST),
        ),
        45 => {
            let files = lunarlight_forge::Files::new("m")
                .hold("a", b"x")
                .remove("b");
            if let Ok(flow) = repository.commit_at("main", &files, SHA) {
                answered(flow, response, &graphql, None);
            }
        }
        46 => {
            let files = lunarlight_forge::Files::new("m").hold("a", b"x");
            if let Ok(flow) = repository.replace_tree("main", &files, SHA) {
                answered(flow, response, &graphql, None);
            }
        }
        47 => {
            let members = match repository.api().forge() {
                Forge::GitLab => [Member::Project(7), Member::Project(8)],
                _ => [Member::Path("acme/app"), Member::Path("acme/web")],
            };
            let batch = repository.api().batch(&members);
            if let Ok(flow) = batch.and_then(|batch| batch.releases(MOST)) {
                // Each repository has its own newest releases, and GitHub's
                // its tags besides.
                answered(
                    flow.clone().tags(MOST).unwrap_or(flow),
                    response,
                    &graphql,
                    None,
                );
            }
        }
        48 => {
            if let Ok(flow) = repository.api().token_self() {
                answered(flow, response, &base, None);
            }
        }
        38 => {
            let pull = lunarlight_forge::NewPull::new("Bump", "deps", "main").body("Why");
            if let Ok(flow) = repository.keep_pull(&pull, "bot", "deps") {
                answered(flow, response, &base, None);
            }
        }
        _ => {
            if let Ok(flow) = repository.packages(None) {
                answered(flow, response, &base, Some(MOST));
            }
        }
    }
});
