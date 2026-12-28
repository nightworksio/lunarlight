// What this package answers for a vector of `vectors/forge/event/`, a webhook delivery, through the
// core's runner: the shape is written at the head of `crates/lunarlight-forge/tests/vectors.rs`.

import { forgeNamed } from '@nightworksio/lunarlight-forge';

import { type Answer, type Fields, number, optional, text } from '../../tools/vectors.ts';
import { answerWith, headersOf, written } from '../../forge/test/answer.ts';
import { account, info } from '../../forge/test/item.ts';
import {
    CreateEvent,
    Delivery,
    type Event,
    EventLimits,
    InstallationRepositoriesEvent,
    IssueEvent,
    PackageEvent,
    PullEvent,
    Push,
    ReleaseEvent,
    RepositoryEvent,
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
