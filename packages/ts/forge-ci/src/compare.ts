// Two references compared, by how far each is ahead of the other, and the files a pull request
// changes.

import { type Forge, Get, Listing, type Repository } from '@nightworksio/lunarlight-forge';
import { get, numbered, queried, segment } from '@nightworksio/lunarlight-forge/family/ask';
import { pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    flag,
    items,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';

/**
 * How a head stands to its base, as their commits tell it: `ahead` where the head holds every
 * commit of the base and more, `behind` where the base holds every commit of the head and more,
 * `diverged` where each holds a commit the other does not, `identical` where they hold the same.
 */
export type CompareStatus = 'ahead' | 'behind' | 'diverged' | 'identical';

/** Every status a comparison names, in the order the Rust crate's `CompareStatus::ALL` holds them. */
export const COMPARE_STATUSES: readonly CompareStatus[] = [
    'ahead',
    'behind',
    'diverged',
    'identical',
];

/** A head compared with its base. */
export class Compared {
    readonly #ahead: number;
    readonly #behind: number | undefined;

    /** @internal */
    constructor(ahead: number, behind: number | undefined) {
        this.#ahead = ahead;
        this.#behind = behind;
    }

    /** How many commits the head holds that the base does not. */
    ahead(): number {
        return this.#ahead;
    }

    /** How many commits the base holds that the head does not, where the forge counts them, as GitHub alone does. */
    behind(): number | undefined {
        return this.#behind;
    }

    /** How the head stands to its base, where both counts are known. */
    status(): CompareStatus | undefined {
        const behind = this.#behind;
        if (behind === undefined) {
            return undefined;
        }
        if (this.#ahead === 0) {
            return behind === 0 ? 'identical' : 'behind';
        }
        return behind === 0 ? 'ahead' : 'diverged';
    }
}

/** The comparison `forge` answered with. */
function compared(forge: Forge, body: string): Compared {
    const found = members(root(body));
    if (forge === 'github') {
        return new Compared(number(found, 'ahead_by'), number(found, 'behind_by'));
    }
    if (forge === 'gitlab') {
        return new Compared(items(needed(found, 'commits')).length, undefined);
    }
    return new Compared(number(found, 'total_commits'), undefined);
}

/**
 * The flow that compares the head `head` with its base `base`, each a branch, a tag or a commit,
 * by the commits each holds past the commit they share: nothing where either is not there.
 *
 * GitHub is asked for one commit of the comparison and Forgejo for no file, as only the counts are
 * read; GitLab names every commit and every change of the head, which it is read within the most
 * bytes an answer reads, and counts none behind.
 *
 * @throws {ForgeError} `bad_name` where `base` or `head` is empty, `.` or `..`, or longer than
 *   `MOST_NAME`
 */
export function compare(asked: Repository, base: string, head: string): Get<Compared> {
    let tail = `/compare/${segment(base)}...${segment(head)}?per_page=1`;
    if (asked.forge() === 'gitlab') {
        tail = `/repository/compare?from=${queried(base)}&to=${queried(head)}`;
    } else if (asked.forge() === 'forgejo') {
        tail = `/compare/${segment(base)}...${segment(head)}?files=false&verification=false`;
    }
    return new Get(asked.forge(), get(asked, tail), compared);
}

/**
 * What a pull request did to a file, as every forge's words are read into one: `added`;
 * `removed`, GitHub's `removed` and Forgejo's `deleted`; `modified`, a change to what it holds,
 * GitHub's `modified` and Forgejo's `changed`; `renamed` from its previous path; `copied` from it;
 * `changed`, a change but not of what it holds, such as its mode, as GitHub names `changed`;
 * `unchanged`; and `other`, a word no forge here names otherwise.
 */
export type FileStatus =
    'added' | 'removed' | 'modified' | 'renamed' | 'copied' | 'changed' | 'unchanged' | 'other';

/** Every status a changed file names, in the order the Rust crate's `FileStatus::ALL` holds them. */
export const FILE_STATUSES: readonly FileStatus[] = [
    'added',
    'removed',
    'modified',
    'renamed',
    'copied',
    'changed',
    'unchanged',
    'other',
];

/** The status `forge` names `said`. */
function named(forge: Forge, said: string): FileStatus {
    if (said === 'deleted') {
        return 'removed';
    }
    if (said === 'changed' && forge === 'forgejo') {
        return 'modified';
    }
    return FILE_STATUSES.find((one) => one === said) ?? 'other';
}

/** One file a pull request changes. */
export class ChangedFile {
    readonly #path: string;
    readonly #previous: string | undefined;
    readonly #status: FileStatus;
    readonly #said: string;

    /** @internal */
    constructor(path: string, previous: string | undefined, status: FileStatus, said: string) {
        this.#path = path;
        this.#previous = previous;
        this.#status = status;
        this.#said = said;
    }

    /** Its path, after the change. */
    path(): string {
        return this.#path;
    }

    /** Its path before the change, where it was moved or copied from another. */
    previous(): string | undefined {
        return this.#previous;
    }

    /** What the change did to it. */
    status(): FileStatus {
        return this.#status;
    }

    /**
     * The forge's own word for what the change did, which {@link ChangedFile.status} reads:
     * GitHub's and Forgejo's `status`, and on GitLab, which flags it, the name of its status.
     */
    said(): string {
        return this.#said;
    }
}

/** The files one page of `forge`'s lists, and how many it lists in all. */
function files(forge: Forge, body: string): readonly [readonly ChangedFile[], number] {
    const read = items(root(body)).map((node) => {
        const found = members(node);
        if (forge === 'gitlab') {
            let status: FileStatus = 'modified';
            if (flag(found, 'new_file')) {
                status = 'added';
            } else if (flag(found, 'deleted_file')) {
                status = 'removed';
            } else if (flag(found, 'renamed_file')) {
                status = 'renamed';
            }
            const previous = status === 'renamed' ? maybeText(found, 'old_path') : undefined;
            return new ChangedFile(text(found, 'new_path'), previous, status, status);
        }
        const said = text(found, 'status');
        const previous = maybeText(found, 'previous_filename');
        return new ChangedFile(
            text(found, 'filename'),
            previous === '' ? undefined : previous,
            named(forge, said),
            said,
        );
    });
    return [read, read.length];
}

/** The most files of a pull request that GitHub lists, however many it changes. */
export const MOST_GITHUB_FILES = 3_000;

/**
 * The listing of the files the pull request `number` changes, in the order the forge lists them,
 * or nothing where there is no such pull request: GitLab's diffs of a merge request, read for
 * their paths alone.
 *
 * GitHub lists at most {@link MOST_GITHUB_FILES}, so as many are never `whole`. GitLab lists no more
 * than its operator's limits of a diff, and says nothing where it leaves some out.
 *
 * @throws {ForgeError} `bad_name` where `number` is larger than `MOST_NUMBER`
 */
export function changedFiles(asked: Repository, number: number): Listing<ChangedFile> {
    const pull = numbered(number);
    const size = String(pageSize(asked.api()));
    let tail = `/pulls/${pull}/files?per_page=${size}`;
    if (asked.forge() === 'gitlab') {
        tail = `/merge_requests/${pull}/diffs?per_page=${size}`;
    } else if (asked.forge() === 'forgejo') {
        tail = `/pulls/${pull}/files?limit=${size}`;
    }
    const listing = new Listing(asked.api(), asked.url() + tail, files);
    return asked.forge() === 'github' ? listing.endingAt(MOST_GITHUB_FILES) : listing;
}
