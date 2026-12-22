// A repository's pull requests past those the core reads: one read in detail, those into one
// base, those from one head, and one of a branch kept up to date.

import {
    ForgeError,
    Get,
    Keeping,
    Listing,
    NewPull,
    PullEdit,
    PullRequest,
    type Repository,
    type Which,
} from '@nightworksio/lunarlight-forge';
import { blank, get, markerOf, numbered, queried } from '@nightworksio/lunarlight-forge/family/ask';
import { percentForm } from '@nightworksio/lunarlight-forge/family/files';
import {
    type Weighed,
    pageSize,
    stateOf,
    weighed,
} from '@nightworksio/lunarlight-forge/family/listing';

import { Detailed } from './detail.ts';

/**
 * The flow that reads `repository`'s pull request `number` in detail: as the core's `pull` does,
 * and on GitLab with how many commits its base holds that its head lacks, which GitLab counts only
 * where it is asked, as `Detailed.diverged` says. Nothing where there is none.
 *
 * @throws {ForgeError} `bad_name` where `number` is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function pullDetailed(repository: Repository, number: number): Get<Detailed> {
    const named = numbered(number);
    const tail =
        repository.forge() === 'gitlab'
            ? `/merge_requests/${named}?include_diverged_commits_count=true`
            : `/pulls/${named}`;
    return new Get(repository.forge(), get(repository, tail), (forge, body) =>
        Detailed.one(forge, body),
    );
}

/**
 * The flow that lists `repository`'s pull requests `which` names into the branch `base`, the most
 * recently changed first: asked of GitHub by its `base` and of GitLab by its `target_branch`.
 * Forgejo names no base to ask for, so every page of its pull requests is read, and those into
 * another base are passed over: the most pages its limits read count every page, not those that
 * hold a pull request into the base alone, and a poll weighs the pull requests passed over all the
 * same, as it weighs GitHub's pull requests among its issues.
 *
 * @throws {ForgeError} `bad_name` where `base` is empty or longer than `MOST_NAME`
 */
export function pullsInto(
    repository: Repository,
    which: Which,
    base: string,
): Listing<PullRequest> {
    const named = queried(base);
    const forge = repository.forge();
    const size = String(pageSize(repository.api()));
    const state = stateOf(which, forge);
    const tail = {
        github: `/pulls?state=${state}&base=${named}&sort=updated&direction=desc&per_page=${size}`,
        gitlab: `/merge_requests?state=${state}&target_branch=${named}&order_by=updated_at&sort=desc&per_page=${size}`,
        forgejo: `/pulls?state=${state}&sort=recentupdate&limit=${size}`,
    }[forge];
    const url = repository.url() + tail;
    if (forge !== 'forgejo') {
        return Listing.weighing(repository.api(), url, (on, body) => PullRequest.weighed(on, body));
    }
    return Listing.weighing(repository.api(), url, (on, body) =>
        PullRequest.weighed(on, body).map(([stamp, pull]) => [
            stamp,
            pull?.base() === base ? pull : undefined,
        ]),
    );
}

/**
 * The flow that lists `repository`'s pull requests `which` names from the branch `head` of the
 * repository itself, the most recently changed first: asked of GitHub by its `head`, the
 * repository's owner and the branch, and of GitLab by its `source_branch`. Forgejo names no head
 * to ask for, so every page of its pull requests is read, as `pullsInto` reads them. A fork's pull
 * request from a branch of the same name is passed over on every forge, where the forge says it is
 * a fork's.
 *
 * @throws {ForgeError} `bad_name` where `head` is empty or longer than `MOST_NAME`
 */
export function pullsFrom(
    repository: Repository,
    which: Which,
    head: string,
): Listing<PullRequest> {
    const named = queried(head);
    const forge = repository.forge();
    const size = String(pageSize(repository.api()));
    const state = stateOf(which, forge);
    const path = repository.path();
    const owner = percentForm(path.slice(0, path.indexOf('/')));
    const tail = {
        github: `/pulls?state=${state}&head=${owner}:${named}&sort=updated&direction=desc&per_page=${size}`,
        gitlab: `/merge_requests?state=${state}&source_branch=${named}&order_by=updated_at&sort=desc&per_page=${size}`,
        forgejo: `/pulls?state=${state}&sort=recentupdate&limit=${size}`,
    }[forge];
    return Listing.weighing(repository.api(), repository.url() + tail, (on, body) =>
        weighed(on, body, (at, node): Weighed<PullRequest> => {
            const [stamp, pull] = PullRequest.weigh(at, node);
            const ours = pull.head() === head && Detailed.read(at, node).fork() !== true;
            return [stamp, ours ? pull : undefined];
        }),
    );
}

/**
 * The flow that keeps `repository`'s pull request `marker` names of the branch `pull` is from up to
 * date with `pull`, its text written with the marker after it, as the account `author`: the one
 * whose token the flow is run with, and the only one whose pull request it edits. The open pull
 * requests of the branch are listed as `pullsFrom` lists them; one is edited to the title, the
 * text and the base of `pull`, or made as `pull`.
 *
 * @throws {ForgeError} `empty` where the title, either branch or the text of `pull` is blank or
 *   none, and `bad_name` where the author is blank, the marker is as `keepComment` refuses, or the
 *   head is longer than `MOST_NAME`
 */
export function keepPull(
    repository: Repository,
    pull: NewPull,
    author: string,
    marker: string,
): Keeping<PullRequest> {
    const { title, head, base, body, draft } = pull.asked;
    const text = body ?? '';
    if ([title, head, base, text].some((said) => blank(said))) {
        throw new ForgeError('empty');
    }
    const line = markerOf(author, marker);
    const written = `${text}\n\n${line}`;
    const list = pullsFrom(repository, 'open', head);
    return new Keeping(repository, list, author, line, written, {
        seen: (found) => ({
            id: found.number(),
            author: found.author()?.login(),
            text: found.body(),
            rest: found.title() === title && found.base() === base,
        }),
        read: (forge, answered) => PullRequest.one(forge, answered),
        write: (id) =>
            (id === undefined
                ? repository.openPull(new NewPull(title, head, base, written, draft))
                : repository.editPull(id, new PullEdit(title, written, base))
            ).start(),
        conflicts: true,
    });
}
