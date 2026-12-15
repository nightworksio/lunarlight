// The calls of the core past those `answer.ts` and `rest.ts` name, and the `host/…` cases, as
// `crates/lunarlight-forge/tests/vectors/core.rs` writes them: listings that stop at a link outside
// the API, asked again by their validators, or counted; reads that keep their answer's date; queries
// and connections a caller writes for a forge's GraphQL API, several repositories' releases and tags
// in one query; tags read to their commits; and a forge's host read into its API.

import { type Fields, fields, list, text } from '../../../tools/vectors.ts';
import {
    type Flow,
    type Issue,
    type Listing,
    type Milestone,
    type PullRequest,
    type Release,
    type Relisted,
    type Relisting,
    type Repository,
    type Tag,
    Validators,
} from '../../src/index.ts';
import type { Calls } from '../calls.ts';

/** What a relisting found, with how each of its items is written. */
class Written<T> {
    readonly found: Relisted<T> | undefined;
    readonly key: (item: T) => unknown;

    constructor(found: Relisted<T> | undefined, key: (item: T) => unknown) {
        this.found = found;
        this.key = key;
    }

    /** What it found, as a `relisted` call writes it. */
    written(): unknown {
        const { found } = this;
        if (found === undefined) {
            return null;
        }
        if (found === 'unchanged') {
            return found;
        }
        return {
            found: found.listed.items().map(this.key),
            whole: found.listed.whole(),
            validators: found.validators.map((one) => ({
                etag: one.etag ?? null,
                last_modified: one.lastModified ?? null,
            })),
        };
    }
}

/**
 * A listing asked again by its validators, what it finds written as a `relisted` call writes it,
 * each item by `key`: for a family whose listings are asked so too.
 */
export function relisted<T>(relisting: Relisting<T>, key: (item: T) => unknown): Flow<unknown> {
    return {
        start: () => relisting.start(),
        answer: (response) => {
            const step = relisting.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Written(step.found, key) }
                : step;
        },
    };
}

/** The listing `of` names, asked again by `validators`. */
function relist(asked: Repository, value: unknown): Flow<unknown> {
    const read = fields(value, ['of', 'validators']);
    const validators = list(read['validators']).map((one) => {
        const { etag, last_modified } = fields(one, ['etag', 'last_modified']);
        return new Validators(
            etag === null ? undefined : text(etag),
            last_modified === null ? undefined : text(last_modified),
        );
    });
    const again = <T>(listing: Listing<T>, key: (item: T) => unknown): Flow<unknown> =>
        relisted(listing.relisted(validators), key);
    switch (text(read['of'])) {
        case 'issues':
            return again(asked.issues('all'), (one: Issue) => one.number());
        case 'pulls':
            return again(asked.pulls('all'), (one: PullRequest) => one.number());
        case 'releases':
            return again(asked.releases(), (one: Release) => one.tag());
        case 'tags':
            return again(asked.tags(), (one: Tag) => one.name());
        case 'milestones':
            return again(asked.milestones('all'), (one: Milestone) => one.number());
        default:
            throw new TypeError('no listing is relisted so');
    }
}

/** The calls of the core past those `answer.ts` names, the flow each makes, and what it finds. */
export const core: Calls = {
    calls: ['relisted'],
    flow: (asked, name, value) => {
        switch (name) {
            case 'relisted':
                return relist(asked, value);
            default:
                throw new TypeError('the core names no such call');
        }
    },
    written: (found) => (found instanceof Written ? found.written() : undefined),
};

/**
 * What a `host/…` case finds: the forge, the API and whether it is a server of its own, each `null`
 * where the input does not ask it.
 */
export const host: (input: Fields) => unknown = () => ({ forge: null, api: null, server: null });
