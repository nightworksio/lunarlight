// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/pulls.rs`.

import type { Flow, PullRequest, Repository } from '@nightworksio/lunarlight-forge';

import { answerWith } from '../../forge/test/answer.ts';
import { time, whichOf } from '../../forge/test/item.ts';
import { type Answer, fields, number, text } from '../../tools/vectors.ts';
import { Detailed, type Identified, pullDetailed, pullsInto } from '../src/index.ts';
import { pulls } from './family.ts';

/** The places a refusal names beside its kind: http's, of a header. */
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

/** The flow the call `name` of this family makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'pull_detailed':
            return pullDetailed(asked, number(value));
        case 'pulls_into': {
            const { which, base } = fields(value, ['which', 'base']);
            return pullsInto(asked, whichOf(which), text(base));
        }
        default:
            throw new TypeError('the family names no such call');
    }
}

/** What a flow of this family found, as its vectors write it, or nothing where it is none of its. */
function written(found: unknown): unknown {
    if (found instanceof Detailed) {
        return detailed(found);
    }
    return undefined;
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({ calls: pulls.calls, flow, written });
