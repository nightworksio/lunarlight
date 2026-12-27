// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/contents.rs`.

import { base64 } from '@nightworksio/lunarlight-encoding';
import {
    ALERT_TOOLS,
    type Entry,
    type File,
    type Flow,
    type Issue,
    type Listed,
    Milestone,
    type Owner,
    type Repository,
    Validators,
} from '@nightworksio/lunarlight-forge';
import { root } from '@nightworksio/lunarlight-forge/family/read';

import { answerWith, changing, written } from '../../forge/test/answer.ts';
import { relisted, writing } from '../../forge/test/extra/core.ts';
import { time, whichOf } from '../../forge/test/item.ts';
import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import type { Answer } from '../../tools/vectors.ts';
import {
    Details,
    Ensured,
    Image,
    ImageTag,
    IssueCounts,
    type RawRead,
    WriteError,
    type Wanted,
    confirmedDirectory,
    confirmedTree,
    createOrphanBranch,
    ensureOrphanBranch,
    writeFiles,
    details,
    directory,
    fileAt,
    groupIssues,
    groupMilestone,
    groupMilestones,
    imageTag,
    imageTags,
    images,
    inMilestone,
    issueCounts,
    milestoneById,
    ownerAlerts,
    raw,
} from '../src/index.ts';
import { contents } from './family.ts';

/** The places a refusal names beside its kind, as the core's runner names them. */
export { places } from '../../forge/test/answer.ts';

/** `value` as a text, where it was not left out nor written `null`, as the Rust runner reads one. */
function nullable(value: unknown): string | undefined {
    return value === undefined || value === null ? undefined : text(value);
}

/** What names an owner: an organization or a user, by its login. */
const OWNED = ['organization', 'user'];

/** The owner `read` names on `asked`'s API, where it names one. */
function ownerOf(asked: Repository, read: Fields): Owner | undefined {
    const organization = nullable(read['organization']);
    const user = nullable(read['user']);
    if (organization !== undefined && user === undefined) {
        return asked.api().organization(organization);
    }
    if (user !== undefined && organization === undefined) {
        return asked.api().user(user);
    }
    if (organization === undefined && user === undefined) {
        return undefined;
    }
    throw new TypeError('an owner is an organization or a user');
}

/** The owner `read` names, which the call needs. */
function named(asked: Repository, read: Fields): Owner {
    const owner = ownerOf(asked, read);
    if (owner === undefined) {
        throw new TypeError('the call names no owner');
    }
    return owner;
}

/** `listing`, what it finds written as a page of `pages/…` writes it, each item by `key`. */
function listedBy<T>(
    listing: Flow<Listed<T> | undefined>,
    key: (item: T) => unknown,
): Flow<unknown> {
    return writing(listing, (found: Listed<T> | undefined) =>
        found === undefined ? null : { found: found.items().map(key), whole: found.whole() },
    );
}

/** An issue, as the core writes one, with its project beside. */
function projected(found: Issue): unknown {
    return { ...(written(found) as Fields), project: found.project() ?? null };
}

/** An entry, as `tree` writes one, with its size beside. */
function sized(found: Entry): unknown {
    return { path: found.path(), sha: found.sha(), kind: found.kind(), size: found.size() ?? null };
}

/** A file, as `file` writes one, with its etag beside. */
function tagged(found: File | undefined): unknown {
    return found === undefined
        ? null
        : { ...(written(found) as Fields), etag: found.etag() ?? null };
}

/** What a read of a file's bytes found. */
function rawWritten(found: RawRead | undefined): unknown {
    if (found === undefined) {
        return null;
    }
    return found === 'unchanged'
        ? found
        : { base64: base64(found.content()), etag: found.etag() ?? null };
}

/** The flow `listing` makes of the reference and the path `value` names, each entry with its size. */
function placed(
    asked: Repository,
    value: unknown,
    listing: (
        asked: Repository,
        reference: string,
        path?: string,
    ) => Flow<Listed<Entry> | undefined>,
): Flow<unknown> {
    const read = fields(value, ['reference', 'path']);
    return listedBy(
        listing(asked, nullable(read['reference']) ?? '', nullable(read['path'])),
        sized,
    );
}

/** The flow the call `name` of this family makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'details':
            fields(value, []);
            return details(asked);
        case 'milestone_by_id':
            return milestoneById(asked, number(value));
        case 'group_milestones': {
            const read = fields(value, [...OWNED, 'which']);
            return groupMilestones(named(asked, read), whichOf(read['which']));
        }
        case 'group_milestone': {
            const read = fields(value, [...OWNED, 'id']);
            return groupMilestone(named(asked, read), number(read['id']));
        }
        case 'group_milestones_relisted': {
            const read = fields(value, [...OWNED, 'validators']);
            const validators = list(read['validators']).map((one) => {
                const { etag, last_modified } = fields(one, ['etag', 'last_modified']);
                return new Validators(nullable(etag), nullable(last_modified));
            });
            const listing = groupMilestones(named(asked, read), 'all');
            return relisted(listing.relisted(validators), (one: Milestone) => one.number());
        }
        case 'issue_counts': {
            const read = fields(value, ['title', ...OWNED]);
            return issueCounts(ownerOf(asked, read) ?? asked, nullable(read['title']) ?? '');
        }
        case 'group_issues': {
            const read = fields(value, [...OWNED, 'which']);
            return listedBy(groupIssues(named(asked, read), whichOf(read['which'])), projected);
        }
        case 'in_milestone':
            return issuesIn(asked, fields(value, ['which', 'milestone']));
        case 'owner_alerts': {
            const read = fields(value, [...OWNED, 'tool', 'which']);
            const said = nullable(read['tool']);
            const tool = ALERT_TOOLS.find((one) => one === said);
            if (said !== undefined && tool === undefined) {
                throw new TypeError(`no such tool: ${said}`);
            }
            return ownerAlerts(named(asked, read), tool, whichOf(read['which']));
        }
        case 'images':
            fields(value, []);
            return images(asked);
        case 'image_tags':
            return imageTags(asked, number(value));
        case 'image_tag': {
            const read = fields(value, ['image', 'name']);
            return imageTag(asked, number(read['image']), text(read['name']));
        }
        case 'directory':
            return placed(asked, value, directory);
        case 'confirmed_tree':
            return placed(asked, value, confirmedTree);
        case 'confirmed_directory':
            return placed(asked, value, confirmedDirectory);
        case 'raw': {
            const read = fields(value, ['path', 'reference', 'etag']);
            const reading = raw(asked, nullable(read['path']) ?? '', nullable(read['reference']));
            const etag = nullable(read['etag']);
            return etag === undefined
                ? writing(reading, rawWritten)
                : writing(reading.conditional(etag), rawWritten);
        }
        case 'file_at': {
            const read = fields(value, ['path', 'reference']);
            const reading = fileAt(
                asked,
                nullable(read['path']) ?? '',
                nullable(read['reference']),
            );
            return writing(reading, tagged);
        }
        case 'create_orphan_branch':
            return createOrphanBranch(asked, ...changing(value));
        case 'ensure_orphan_branch':
            return ensureOrphanBranch(asked, ...changing(value));
        case 'write_files':
            return setting(asked, value);
        default:
            throw new TypeError('the family names no such call');
    }
}

/**
 * A set of files written, as the case's files say what the caller's function answers for each: what
 * it found written as `{ commits }`, and what it failed with as `{ failed }` beside the requests
 * it had asked for by then.
 */
function setting(asked: Repository, value: unknown): Flow<unknown> {
    const { branch, message, files } = fields(value, ['branch', 'message', 'files']);
    const told = new Map<string, Fields>();
    const paths: string[] = [];
    for (const file of list(files)) {
        const held = fields(file, ['path', 'hold', 'remove', 'fail']);
        paths.push(text(held['path']));
        told.set(text(held['path']), told.get(text(held['path'])) ?? held);
    }
    const wanted = (path: string): Wanted => {
        const held = told.get(path) ?? {};
        const [hold, fail] = [nullable(held['hold']), nullable(held['fail'])];
        if (fail !== undefined) {
            throw new Error(fail);
        }
        if (hold !== undefined) {
            return { want: 'hold', bytes: new TextEncoder().encode(hold) };
        }
        return { want: held['remove'] === true ? 'remove' : 'leave' };
    };
    const flow = writeFiles(asked, text(branch), paths, text(message), wanted);
    const caught: Flow<unknown> = {
        start: () => flow.start(),
        answer: (response) => {
            try {
                const step = flow.answer(response);
                return step.act === 'done' ? { act: 'done', found: { commits: step.found } } : step;
            } catch (error) {
                if (!(error instanceof WriteError)) {
                    throw error;
                }
                const said = error.kind === 'wanted' ? (error.cause as Error).message : null;
                const failed = {
                    error: error.kind,
                    path: error.path ?? null,
                    said,
                    commits: error.commits,
                };
                return { act: 'done', found: { failed } };
            }
        },
    };
    return writing(caught, (found) => found);
}

/**
 * The issues in the milestone whose answer `read` gives, as the forge answers one read by its id,
 * which `which` names.
 */
function issuesIn(asked: Repository, read: Fields): Flow<unknown> {
    const milestone = Milestone.read(asked.forge(), root(text(read['milestone'])));
    const listing = inMilestone(asked.issues(whichOf(read['which'])), milestone);
    return listedBy(listing, projected);
}

/** What this family's calls found, as a vector writes it, or nothing where it is none of theirs. */
function familyWritten(found: unknown): unknown {
    if (found instanceof Ensured) {
        const branch = found.branch();
        return branch === undefined
            ? { made: written(found.committed()) }
            : { there: written(branch) };
    }
    if (found instanceof Details) {
        return detailsWritten(found);
    }
    if (found instanceof IssueCounts) {
        return { open: found.open(), closed: found.closed(), all: found.all() };
    }
    if (found instanceof Image) {
        return {
            id: found.id(),
            name: found.name(),
            path: found.path(),
            location: found.location(),
            tags: found.tags() ?? null,
            created: time(found.created()),
        };
    }
    if (found instanceof ImageTag) {
        return {
            name: found.name(),
            path: found.path(),
            location: found.location(),
            digest: found.digest() ?? null,
            revision: found.revision() ?? null,
            size: found.size() ?? null,
            created: time(found.created()),
        };
    }
    return undefined;
}

/** A repository read whole, as `details` writes it. */
function detailsWritten(found: Details): unknown {
    const merge = found.merge();
    const trains = found.mergeTrains();
    return {
        id: found.id(),
        name: found.name(),
        title: found.title(),
        path: found.path(),
        url: found.url(),
        visibility: found.visibility(),
        topics: found.topics(),
        properties: Object.fromEntries(found.properties()),
        archived: found.archived(),
        fork: found.fork(),
        template: found.template(),
        default_branch: found.defaultBranch() ?? null,
        owner_kind: found.ownerKind() ?? null,
        merge: {
            merge: merge.merge() ?? null,
            squash: merge.squash() ?? null,
            rebase: merge.rebase() ?? null,
            fast_forward: merge.fastForward() ?? null,
            squash_option: merge.squashOption() ?? null,
        },
        merge_trains:
            trains === undefined
                ? null
                : { enabled: trains.enabled(), enforced: trains.enforced() },
        pipeline_must_succeed: found.pipelineMustSucceed() ?? null,
    };
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({
    calls: contents.calls,
    flow,
    written: familyWritten,
});
