// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/pulls.rs`.

import {
    type Flow,
    type Listed,
    NewPull,
    On,
    type PullRequest,
    type QueueEntry,
    type Repository,
} from '@nightworksio/lunarlight-forge';

import { answerWith, written as coreWritten } from '../../forge/test/answer.ts';
import { counted } from '../../forge/test/extra/core.ts';
import { time, whichOf } from '../../forge/test/item.ts';
import { restWritten } from '../../forge/test/rest.ts';
import { type Answer, fields, number, text } from '../../tools/vectors.ts';
import {
    Approval,
    Detailed,
    MERGE_METHODS,
    Merge,
    Merged,
    UPDATES,
    type Identified,
    LabelEvent,
    type Located,
    Note,
    PushRecord,
    Review,
    approve,
    car,
    comments,
    graphqlTakes,
    inMergeQueue,
    labelEvents,
    merge,
    mergeTrains,
    openPulls,
    pullDetailed,
    pullsInto,
    pullsFrom,
    keepPull,
    pushes,
    reviews,
    updateBranch,
} from '../src/index.ts';
import { pulls } from './family.ts';

/** The places a refusal names beside its kind, as the core's runner names them. */
export { places } from '../../forge/test/answer.ts';

/** An account as this family's vectors write one, with its number, or `null`. */
function account(held: Identified | undefined): unknown {
    return held === undefined
        ? null
        : { login: held.login(), bot: held.bot(), id: held.id() ?? null };
}

/** A pull request as `pull` writes one. */
function pull(found: PullRequest): Record<string, unknown> {
    return {
        number: found.number(),
        title: found.title(),
        body: found.body() ?? null,
        state: found.state(),
        draft: found.draft(),
        base: found.base() ?? null,
        head: found.head() ?? null,
        head_sha: found.headSha() ?? null,
        labels: found.labels(),
        url: found.url(),
        created: time(found.created()),
        updated: time(found.updated()),
        merged: time(found.merged()),
        closed: time(found.closed()),
    };
}

/** A pull request read in detail, as `pull_detailed` writes one. */
function detailed(found: Detailed): unknown {
    const pipeline = found.headPipeline();
    return {
        ...pull(found.pull()),
        author: account(found.author()),
        merged_by: account(found.mergedBy()),
        node_id: found.nodeId() ?? null,
        head_repository: found.headRepository() ?? null,
        source_project: found.sourceProject() ?? null,
        target_project: found.targetProject() ?? null,
        fork: found.fork() ?? null,
        reviewers: found.reviewers().map(account),
        milestone: found.milestone() ?? null,
        association: found.association() ?? null,
        mergeable: found.mergeable() ?? null,
        merge_state: found.mergeState() ?? null,
        conflicts: found.conflicts() ?? null,
        auto_merge: found.autoMerge() ?? null,
        head_pipeline:
            pipeline === undefined
                ? null
                : { id: pipeline.id(), sha: pipeline.sha(), status: pipeline.status() },
        diverged: found.diverged() ?? null,
        merge_base: found.mergeBase() ?? null,
        repository_id: found.repositoryId() ?? null,
        base_visibility: found.baseVisibility() ?? null,
        locked: found.locked(),
    };
}

/** What an issue or a pull request `value` names: `{ "issue" }` or `{ "pull" }`, by its number. */
function on(value: unknown): On {
    const { issue, pull } = fields(value, ['issue', 'pull']);
    return issue === undefined ? On.pull(number(pull)) : On.issue(number(issue));
}

/** What a flow found, written as this family's vectors write it, which the runner hands back. */
class Written {
    readonly write: () => unknown;

    constructor(write: () => unknown) {
        this.write = write;
    }
}

/** `flow`, what it finds written by `write`. */
function writing<F>(flow: Flow<F>, write: (found: F) => unknown): Flow<unknown> {
    return {
        start: () => flow.start(),
        answer: (response) => {
            const step = flow.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Written(() => write(step.found)) }
                : step;
        },
    };
}

/** A listing, what it finds written `{ "found", "whole" }`, each item by `key`. */
function listing<T>(flow: Flow<Listed<T> | undefined>, key: (item: T) => unknown): Flow<unknown> {
    return writing(flow, (found) =>
        found === undefined ? null : { found: found.items().map(key), whole: found.whole() },
    );
}

/** An entry of a merge queue, written as the core writes one, with its branch beside. */
function entry(found: QueueEntry): unknown {
    return { ...(restWritten(found) as object), branch: found.branch() ?? null };
}

/** What a `merge` call may hold. */
const MERGING = ['number', 'method', 'head', 'title', 'message'];

/** The merge a `merge` call asks for. */
function merging(value: unknown): Merge {
    const { method, head, title, message } = fields(value, MERGING);
    const by = MERGE_METHODS.find((one) => one === method);
    if (by === undefined) {
        throw new TypeError('no such merge method');
    }
    let asked = new Merge(by, text(head));
    if (title !== undefined) {
        asked = asked.title(text(title));
    }
    return message === undefined ? asked : asked.message(text(message));
}

/** The flow the call `name` of this family makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'pull_detailed':
            return pullDetailed(asked, number(value));
        case 'pulls_into': {
            const { which, base } = fields(value, ['which', 'base']);
            return pullsInto(asked, whichOf(which), text(base));
        }
        case 'keep_pull': {
            const { title, head, base, body, draft, by, marker } = fields(value, [
                'title',
                'head',
                'base',
                'body',
                'draft',
                'by',
                'marker',
            ]);
            let pull = new NewPull(text(title), text(head), text(base));
            pull = body === undefined ? pull : pull.body(text(body));
            const keeping = keepPull(
                asked,
                draft === true ? pull.draft() : pull,
                text(by),
                text(marker),
            );
            return writing(keeping, (kept) =>
                kept === undefined ? null : { kept: kept.name(), pull: coreWritten(kept.item()) },
            );
        }
        case 'pulls_from': {
            const { which, head } = fields(value, ['which', 'head']);
            return pullsFrom(asked, whichOf(which), text(head));
        }
        case 'comments':
            return comments(asked, on(value));
        case 'label_events':
            return labelEvents(asked, on(value));
        case 'pushes': {
            const { pull } = fields(value, ['pull']);
            return pushes(asked, Detailed.one(asked.forge(), text(pull)));
        }
        case 'reviews':
            return reviews(asked, number(value));
        case 'approve': {
            const { number: pull, head } = fields(value, ['number', 'head']);
            return approve(asked, number(pull), text(head));
        }
        case 'merge':
            return merge(asked, number(fields(value, MERGING)['number']), merging(value));
        case 'update_branch': {
            const { number: pull, update, head } = fields(value, ['number', 'update', 'head']);
            const way = UPDATES.find((one) => one === update);
            if (way === undefined) {
                throw new TypeError('no such update');
            }
            return updateBranch(asked, number(pull), way, text(head));
        }
        case 'enqueue_with_node': {
            const { number: pull, head, node } = fields(value, ['number', 'head', 'node']);
            return asked.enqueue(number(pull), text(head)).withNode(text(node));
        }
        case 'dequeue_with_node': {
            const { number: pull, node } = fields(value, ['number', 'node']);
            return asked.dequeue(number(pull)).withNode(text(node));
        }
        case 'merge_trains':
            fields(value, []);
            return listing(mergeTrains(asked), entry);
        case 'car':
            return writing(car(asked, number(value)), (found) =>
                found === undefined ? null : entry(found),
            );
        case 'counted_queue':
            return counted(asked.queue(text(value)), entry);
        case 'in_merge_queue':
            return writing(inMergeQueue(asked, number(value)), (found) => found ?? null);
        case 'graphql_takes':
            return writing(graphqlTakes(asked.api(), text(value)), (found) => found ?? null);
        case 'open_pulls': {
            const { organization, user } = fields(value, ['organization', 'user']);
            const api = asked.api();
            const owner =
                organization === undefined
                    ? api.user(text(user))
                    : api.organization(text(organization));
            return counted(openPulls(owner), (found: Located<Detailed>) => ({
                repository: found.repository() ?? null,
                repository_id: found.repositoryId() ?? null,
                pull: detailed(found.item()),
            }));
        }
        default:
            throw new TypeError('the family names no such call');
    }
}

/** What a flow of this family found, as its vectors write it, or nothing where it is none of its. */
function written(found: unknown): unknown {
    if (found instanceof Written) {
        return found.write();
    }
    if (found instanceof Detailed) {
        return detailed(found);
    }
    if (found instanceof Note) {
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
    if (found instanceof LabelEvent) {
        return {
            id: found.id(),
            actor: account(found.actor()),
            at: time(found.at()),
            label: found.label(),
            added: found.added(),
        };
    }
    if (found instanceof Review) {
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
    if (found instanceof Merged) {
        return { sha: found.sha() ?? null };
    }
    if (found instanceof Approval) {
        return { approved_by: found.approvedBy().map(account) };
    }
    if (found instanceof PushRecord) {
        return {
            at: time(found.at()),
            before: found.before() ?? null,
            after: found.after() ?? null,
            forced: found.forced() ?? null,
            actor: account(found.actor()),
        };
    }
    return undefined;
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({ calls: pulls.calls, flow, written });
