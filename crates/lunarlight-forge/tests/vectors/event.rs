//! The `event/…` cases: a webhook delivery read, and its event written.

use lunarlight_forge::{
    AlertEvent, CheckEvent, Comment, CommentEvent, Delivery, DeploymentEvent, DeploymentState,
    Error, Event, EventLimits, Forge, MergeGroupEvent, MilestoneEvent, Push, Review, ReviewEvent,
    WorkflowRun,
};
use lunarlight_http::Headers;
use serde_json::{Value as Json, json};

use crate::app::installation;
use crate::ci::{identified, suite};
use crate::item::{account, commit, info, issue, pull, release, time};
use crate::rest::{alert, deployment, deployment_status, milestone};
use crate::runner::Input;

pub(crate) fn event(input: Input) -> Result<Json, Error> {
    let headers = Headers::received(input.headers);
    let delivery = match &input.forge {
        Some(forge) => Delivery::from_forge(Forge::named(forge).unwrap(), &headers)?,
        None => Delivery::from_headers(&headers)?,
    };
    let mut limits = EventLimits::new();
    if let Some(bytes) = input.bytes {
        limits = limits.bytes(bytes);
    }
    if let Some(commits) = input.commits {
        limits = limits.commits(commits);
    }
    if let Some(commits) = input.github_pushed {
        limits = limits.github_pushed(commits);
    }
    let body = input.body.unwrap();
    let event = match delivery.read_within(body.as_bytes(), &limits)? {
        Event::Push(push) => pushed(&push),
        Event::Release(event) => json!({
            "repository": event.repository(), "source": info(event.source()),
            "action": event.action().name(),
            "said": event.said(), "release": release(event.release()),
        }),
        Event::PullRequest(event) => json!({
            "repository": event.repository(), "source": info(event.source()),
            "action": event.action().name(),
            "said": event.said(), "before": event.before(), "pull": pull(event.pull()),
        }),
        Event::WorkflowRun(run) => ran(&run),
        Event::Issue(event) => json!({
            "repository": event.repository(), "source": info(event.source()),
            "action": event.action().name(),
            "said": event.said(), "issue": issue(event.issue()),
        }),
        Event::Create(event) => json!({
            "repository": event.repository(), "source": info(event.source()),
            "said": event.said(), "branch": event.branch(), "tag": event.tag(),
        }),
        Event::Package(event) => json!({
            "source": event.source().map(info), "said": event.said(), "name": event.name(),
            "kind": event.kind(), "version": event.version(), "url": event.url(),
        }),
        Event::Repository(event) => json!({
            "repository": event.repository(), "source": info(event.source()),
            "said": event.said(),
        }),
        Event::InstallationRepositories(event) => json!({
            "installation": installation(event.installation()), "said": event.said(),
            "added": event.added().iter().map(info).collect::<Vec<_>>(),
            "removed": event.removed().iter().map(info).collect::<Vec<_>>(),
        }),
        Event::Milestone(event) => milestoned(&event),
        Event::Deployment(event) => deployed(&event),
        Event::Alert(event) => alerted(&event),
        Event::Check(event) => checked(&event),
        Event::CheckSuite(event) => json!({
            "repository": event.repository(), "source": info(event.source()),
            "said": event.said(), "actor": account(event.actor()), "suite": suite(event.suite()),
        }),
        Event::Review(event) => reviewed(&event),
        Event::Comment(event) => commented(&event),
        Event::MergeGroup(event) => grouped(&event),
        _ => Json::Null,
    };
    Ok(json!({
        "forge": delivery.forge().name(), "name": delivery.name(),
        "kind": delivery.kind().name(), "event": event,
    }))
}

fn milestoned(event: &MilestoneEvent) -> Json {
    json!({
        "source": event.source().map(info), "action": event.action().name(),
        "said": event.said(), "actor": account(event.actor()),
        "milestone": milestone(event.milestone()),
    })
}

fn deployed(event: &DeploymentEvent) -> Json {
    json!({
        "repository": event.repository(), "source": info(event.source()), "said": event.said(),
        "actor": account(event.actor()), "deployment": deployment(event.deployment()),
        "status": event.status().map(deployment_status),
        "state": event.state().map(DeploymentState::name), "changed": time(event.changed()),
    })
}

fn alerted(event: &AlertEvent) -> Json {
    json!({
        "source": event.source().map(info), "project": event.project(),
        "action": event.action().name(), "said": event.said(), "actor": account(event.actor()),
        "alert": alert(event.alert()),
    })
}

fn checked(event: &CheckEvent) -> Json {
    json!({
        "repository": event.repository(), "source": info(event.source()), "said": event.said(),
        "actor": account(event.actor()), "check": identified(event.check()), "sha": event.sha(),
        "changed": time(event.changed()),
    })
}

fn reviewed(event: &ReviewEvent) -> Json {
    json!({
        "repository": event.repository(), "source": info(event.source()), "said": event.said(),
        "actor": account(event.actor()), "action": event.action().name(),
        "review": review(event.review()), "body": event.body(), "url": event.url(),
        "pull": pull(event.pull()),
    })
}

fn review(review: &Review) -> Json {
    json!({
        "id": review.id(), "author": account(review.author()), "state": review.state().name(),
        "said": review.said(), "commit": review.commit(), "association": review.association(),
        "official": review.official(), "dismissed": review.dismissed(),
        "submitted": time(review.submitted()),
    })
}

fn commented(event: &CommentEvent) -> Json {
    json!({
        "repository": event.repository(), "source": info(event.source()), "said": event.said(),
        "actor": account(event.actor()), "action": event.action().name(),
        "comment": comment(event.comment()), "confidential": event.confidential(),
        "on": event.on().name(), "number": event.number(), "title": event.title(),
        "target_url": event.target_url(), "sha": event.sha(),
    })
}

fn comment(comment: &Comment) -> Json {
    json!({
        "id": comment.id(), "body": comment.body(), "author": account(comment.author()),
        "url": comment.url(), "created": time(Some(comment.created())),
        "updated": time(comment.updated()), "system": comment.system(),
    })
}

fn grouped(event: &MergeGroupEvent) -> Json {
    json!({
        "repository": event.repository(), "source": info(event.source()), "said": event.said(),
        "actor": account(event.actor()), "head_sha": event.head_sha(),
        "head_ref": event.head_ref(), "base_sha": event.base_sha(), "base": event.base(),
        "reason": event.reason(),
    })
}

pub(crate) fn pushed(push: &Push) -> Json {
    let commits: Vec<Json> = push
        .commits()
        .iter()
        .map(|pushed| {
            json!({
                "commit": commit(pushed.commit()), "added": pushed.added(),
                "modified": pushed.modified(), "removed": pushed.removed(),
            })
        })
        .collect();
    json!({
        "repository": push.repository(), "source": info(push.source()), "ref": push.reference(), "branch": push.branch(),
        "tag": push.tag(), "before": push.before(), "after": push.after(),
        "created": push.created(), "deleted": push.deleted(), "commits": commits,
        "paths": push.paths(), "total": push.total(), "cut_short": push.cut_short(),
    })
}

pub(crate) fn ran(run: &WorkflowRun) -> Json {
    json!({
        "repository": run.repository(), "source": info(run.source()), "id": run.id(), "number": run.number(),
        "attempt": run.attempt(), "workflow": run.workflow(), "event": run.event(),
        "reference": run.reference(), "sha": run.sha(), "state": run.state().name(),
        "said": run.said(), "url": run.url(), "title": run.title(),
        "changed": run.changed().map(|at| at.to_string()), "actor": account(run.actor()),
    })
}
