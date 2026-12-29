// What this package answers for a vector of `vectors/forge/event/`, a webhook delivery, through the
// core's runner: the shape is written at the head of `crates/lunarlight-forge/tests/vectors.rs`.

import {
    type Check,
    type CheckSuite,
    type Comment,
    type Review,
    forgeNamed,
} from '@nightworksio/lunarlight-forge';

import { type Answer, type Fields, number, optional, text } from '../../tools/vectors.ts';
import { answerWith, headersOf, written } from '../../forge/test/answer.ts';
import { account, info, time } from '../../forge/test/item.ts';
import { restWritten } from '../../forge/test/rest.ts';
import {
    AlertEvent,
    CheckEvent,
    CheckSuiteEvent,
    CommentEvent,
    CreateEvent,
    Delivery,
    DeploymentEvent,
    type Event,
    EventLimits,
    InstallationRepositoriesEvent,
    IssueEvent,
    MergeGroupEvent,
    MilestoneEvent,
    PackageEvent,
    PullEvent,
    Push,
    ReleaseEvent,
    RepositoryEvent,
    ReviewEvent,
    WorkflowRun,
} from '../src/index.ts';
import { events } from './family.ts';

/** The places a refusal names beside its kind, as the core's runner names them. */
export { places } from '../../forge/test/answer.ts';

/** What a delivery's headers name, and its event read from its body. */
function event(input: Fields): unknown {
    const headers = headersOf(input['headers']);
    const named = optional(input['forge']);
    let delivery: Delivery;
    if (named === undefined) {
        delivery = Delivery.fromHeaders(headers);
    } else {
        const forge = forgeNamed(named);
        if (forge === undefined) {
            throw new TypeError('no such forge');
        }
        delivery = Delivery.fromForge(forge, headers);
    }
    let limits = new EventLimits();
    if (input['bytes'] !== undefined) {
        limits = limits.bytes(number(input['bytes']));
    }
    if (input['commits'] !== undefined) {
        limits = limits.commits(number(input['commits']));
    }
    if (input['github_pushed'] !== undefined) {
        limits = limits.githubPushed(number(input['github_pushed']));
    }
    const found = delivery.read(text(input['body']), limits);
    return {
        forge: delivery.forge(),
        name: delivery.name(),
        kind: delivery.kind(),
        event: found === undefined ? null : writtenEvent(found),
    };
}

/** A check, as a vector writes one, with its id. */
function check(found: Check): unknown {
    return {
        id: found.id() ?? null,
        name: found.name(),
        kind: found.kind(),
        state: found.state(),
        said: found.said(),
        url: found.url() ?? null,
        description: found.description() ?? null,
        allowed_to_fail: found.allowedToFail(),
    };
}

/** A check suite, as a vector writes one. */
function suite(found: CheckSuite): unknown {
    return {
        id: found.id(),
        app: found.app() ?? null,
        app_name: found.appName() ?? null,
        reference: found.reference() ?? null,
        sha: found.sha(),
        state: found.state(),
        said: found.said(),
        created: time(found.created()),
        updated: time(found.updated()),
    };
}

/** A review, as a vector writes one. */
function review(found: Review): unknown {
    return {
        id: found.id() ?? null,
        author: account(found.author()),
        state: found.state(),
        said: found.said(),
        commit: found.commit() ?? null,
        association: found.association() ?? null,
        official: found.official() ?? null,
        dismissed: found.dismissed(),
        submitted: time(found.submitted()),
    };
}

/** A comment, as a vector writes one, with when it changed and whether a system wrote it. */
function comment(found: Comment): unknown {
    return {
        id: found.id(),
        body: found.body(),
        author: account(found.author()),
        url: found.url() ?? null,
        created: time(found.created()),
        updated: time(found.updated()),
        system: found.system(),
    };
}

/** An event of what is done to a repository's code and its plans, as a vector writes it. */
function happened(found: Event): unknown {
    if (found instanceof MilestoneEvent || found instanceof AlertEvent) {
        const source = found.source();
        const said = {
            source: source === undefined ? null : info(source),
            action: found.action(),
            said: found.said(),
            actor: account(found.actor()),
        };
        return found instanceof MilestoneEvent
            ? { ...said, milestone: restWritten(found.milestone()) }
            : { ...said, project: found.project() ?? null, alert: restWritten(found.alert()) };
    }
    if (!(
        found instanceof DeploymentEvent ||
        found instanceof CheckEvent ||
        found instanceof CheckSuiteEvent ||
        found instanceof ReviewEvent ||
        found instanceof CommentEvent ||
        found instanceof MergeGroupEvent
    )) {
        return undefined;
    }
    const said = {
        repository: found.repository(),
        source: info(found.source()),
        said: found.said(),
        actor: account(found.actor()),
    };
    if (found instanceof DeploymentEvent) {
        const status = found.status();
        return {
            ...said,
            deployment: restWritten(found.deployment()),
            status: status === undefined ? null : restWritten(status),
            state: found.state() ?? null,
            changed: time(found.changed()),
        };
    }
    if (found instanceof CheckEvent) {
        const changed = time(found.changed());
        return { ...said, check: check(found.check()), sha: found.sha(), changed };
    }
    if (found instanceof CheckSuiteEvent) {
        return { ...said, suite: suite(found.suite()) };
    }
    if (found instanceof ReviewEvent) {
        return {
            ...said,
            action: found.action(),
            review: review(found.review()),
            body: found.body() ?? null,
            url: found.url() ?? null,
            pull: written(found.pull()),
        };
    }
    if (found instanceof CommentEvent) {
        return {
            ...said,
            action: found.action(),
            comment: comment(found.comment()),
            confidential: found.confidential(),
            on: found.on(),
            number: found.number() ?? null,
            title: found.title() ?? null,
            target_url: found.targetUrl() ?? null,
            sha: found.sha() ?? null,
        };
    }
    return {
        ...said,
        head_sha: found.headSha(),
        head_ref: found.headRef(),
        base_sha: found.baseSha(),
        base: found.base(),
        reason: found.reason() ?? null,
    };
}

/** An event, as a vector writes it. */
function writtenEvent(found: Event): unknown {
    if (found instanceof Push) {
        return {
            repository: found.repository(),
            source: info(found.source()),
            ref: found.reference(),
            branch: found.branch() ?? null,
            tag: found.tag() ?? null,
            before: found.before(),
            after: found.after(),
            created: found.created(),
            deleted: found.deleted(),
            commits: found.commits().map((pushed) => ({
                commit: written(pushed.commit()),
                added: pushed.added(),
                modified: pushed.modified(),
                removed: pushed.removed(),
            })),
            paths: found.paths(),
            total: found.total() ?? null,
            cut_short: found.cutShort(),
        };
    }
    if (found instanceof ReleaseEvent) {
        return {
            repository: found.repository(),
            source: info(found.source()),
            action: found.action(),
            said: found.said(),
            release: written(found.release()),
        };
    }
    if (found instanceof PullEvent) {
        return {
            repository: found.repository(),
            source: info(found.source()),
            action: found.action(),
            said: found.said(),
            before: found.before() ?? null,
            pull: written(found.pull()),
        };
    }
    if (found instanceof IssueEvent) {
        return {
            repository: found.repository(),
            source: info(found.source()),
            action: found.action(),
            said: found.said(),
            issue: written(found.issue()),
        };
    }
    if (found instanceof CreateEvent) {
        return {
            repository: found.repository(),
            source: info(found.source()),
            said: found.said(),
            branch: found.branch() ?? null,
            tag: found.tag() ?? null,
        };
    }
    if (found instanceof PackageEvent) {
        const source = found.source();
        return {
            source: source === undefined ? null : info(source),
            said: found.said(),
            name: found.name(),
            kind: found.kind(),
            version: found.version() ?? null,
            url: found.url() ?? null,
        };
    }
    if (found instanceof RepositoryEvent) {
        return {
            repository: found.repository(),
            source: info(found.source()),
            said: found.said(),
        };
    }
    if (found instanceof InstallationRepositoriesEvent) {
        return {
            installation: written(found.installation()),
            said: found.said(),
            added: found.added().map(info),
            removed: found.removed().map(info),
        };
    }
    if (!(found instanceof WorkflowRun)) {
        return happened(found);
    }
    return {
        repository: found.repository(),
        source: info(found.source()),
        id: found.id(),
        number: found.number() ?? null,
        attempt: found.attempt() ?? null,
        workflow: found.workflow() ?? null,
        event: found.event() ?? null,
        reference: found.reference() ?? null,
        sha: found.sha() ?? null,
        state: found.state(),
        said: found.said(),
        url: found.url() ?? null,
        title: found.title() ?? null,
        changed: found.changed()?.toString() ?? null,
        actor: account(found.actor()),
    };
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({
    calls: events.calls,
    flow: () => {
        throw new TypeError('a delivery makes no call');
    },
    written: () => undefined,
    kinds: { event },
});
