// A repository on a forge, and the flows that read and write it.

import { percentForm } from '@nightworksio/lunarlight-encoding';
import { type HttpRequest } from '@nightworksio/lunarlight-http';

import { type Alert, type AlertTool, githubAlerts } from './alert.ts';
import type { Api, NewIssue, NewPull, NewRelease, PullEdit } from './api.ts';
import { type Sent, bodyOf } from './body.ts';
import { checkedSigned } from './author.ts';
import { Branch, HEADS, fullSha } from './branch.ts';
import { Check, Checking, Requiring } from './check.ts';
import {
    type Change,
    Committing,
    checkedChange,
    checkedPath,
    movedReference,
    pathSegments,
} from './files.ts';
import { ReadFile } from './reading.ts';
import { MovingFrom } from './swap.ts';
import { Entry } from './tree.ts';
import { ForgeError } from './error.ts';
import { type Forge, type Which, githubAlone, sizedBy, stateOf } from './forge.ts';
import {
    type Deployment,
    type DeploymentStatus,
    deploymentStatuses,
    deployments,
} from './deployment.ts';
import { Acting, Create, Get } from './flow.ts';
import { Comment, Commit, Issue, Release } from './items.ts';
import { PullRequest } from './pull.ts';
import { Keeping, type On, commentsAt, keptComment, markerOf } from './keep.ts';
import { Listing } from './listing.ts';
import { type Milestone, milestone, milestones } from './milestone.ts';
import { type Package, projectPackages } from './package.ts';
import { type Queueing, dequeue, enqueue } from './queue.ts';
import { type QueueEntry, queue } from './queued.ts';
import { type Tag, type Tagging, completeTag, confirmTag, tag, tags } from './tag.ts';
import {
    type Making,
    type Variable,
    VariableOptions,
    createVariable,
    deleteVariable,
    updateVariable,
    variable,
    variables,
} from './variable.ts';
import { vulnerabilities } from './vulnerabilities.ts';
import { blank, branchNamed, escaped, numbered, queried, segment } from './names.ts';

/** What a GitLab merge request's title of a draft starts with, which is how one is opened as a draft. */
const GITLAB_DRAFT = 'Draft: ';

/** What a Forgejo pull request's title of a draft starts with, which is how one is opened as a draft. */
const FORGEJO_DRAFT = 'WIP: ';

/** A repository on a forge, and the flows that read and write it. */
export class Repository {
    readonly #api: Api;
    readonly #path: string;
    readonly #url: string;

    /** @internal */
    constructor(api: Api, path: string, url: string) {
        this.#api = api;
        this.#path = path;
        this.#url = url;
    }

    /** The API it is asked through. */
    api(): Api {
        return this.#api;
    }

    /** The forge it is on. */
    forge(): Forge {
        return this.#api.forge();
    }

    /** Its path, as it was given. */
    path(): string {
        return this.#path;
    }

    /** The URL of its API, below which every request of it goes. */
    url(): string {
        return this.#url;
    }

    /**
     * The flow that lists the issues `which` names, the most recently changed first where the
     * forge orders them: GitHub and GitLab by when each last changed, Forgejo by when each was made,
     * which a poll reads back by {@link Listing.since}. Pull requests are left out.
     */
    issues(which: Which): Listing<Issue> {
        const forge = this.forge();
        const size = this.#size();
        const state = stateOf(which, forge);
        const tail = {
            github: `/issues?state=${state}&sort=updated&direction=desc&per_page=${size}`,
            gitlab: `/issues?state=${state}&order_by=updated_at&sort=desc&per_page=${size}`,
            forgejo: `/issues?state=${state}&type=issues&limit=${size}`,
        }[forge];
        const since = forge === 'gitlab' ? 'updated_after' : 'since';
        return Listing.weighing(
            this.#api,
            this.#url + tail,
            (on, body) => Issue.weighed(on, body),
            since,
        );
    }

    /**
     * The flow that reads the issue `number`: it, or nothing where there is none, or where the
     * number is a pull request's.
     *
     * @throws {ForgeError} `bad_name` where `number` is not a whole number of none or more
     */
    issue(number: number): Get<Issue> {
        return new Get(this.forge(), this.#get(`/issues/${numbered(number)}`), (on, body) =>
            Issue.one(on, body),
        );
    }

    /**
     * The flow that opens `issue`, and reads it as it was opened.
     *
     * @throws {ForgeError} `empty` where its title is blank, and `unsupported` where it is
     *   labelled by name on Forgejo, whose API takes labels by their ids, by id on GitHub or
     *   GitLab, whose APIs take them by name, or on GitLab with a name holding `,`, which GitLab's
     *   list of names is parted by; and `bad_name` where a label's id is not a whole number of none
     *   or more, or is larger than {@link MOST_NUMBER}
     */
    openIssue(issue: NewIssue): Create<Issue> {
        const { title, body, labels, labelIds } = issue.asked;
        if (blank(title)) {
            throw new ForgeError('empty');
        }
        const forge = this.forge();
        const sent: Record<string, Sent> = { title };
        if (body !== undefined) {
            sent[forge === 'gitlab' ? 'description' : 'body'] = body;
        }
        if (labels.length > 0) {
            if (forge === 'github') {
                sent['labels'] = labels;
            } else if (forge === 'gitlab' && !labels.some((label) => label.includes(','))) {
                sent['labels'] = labels.join(',');
            } else {
                throw new ForgeError('unsupported');
            }
        }
        if (labelIds.length > 0) {
            if (forge !== 'forgejo') {
                throw new ForgeError('unsupported');
            }
            labelIds.forEach(numbered);
            sent['labels'] = labelIds;
        }
        return new Create(forge, this.#send('/issues', sent), (on, body) => Issue.one(on, body));
    }

    /** The flow that lists the pull requests `which` names, the most recently changed first. */
    pulls(which: Which): Listing<PullRequest> {
        const forge = this.forge();
        const size = this.#size();
        const state = stateOf(which, forge);
        const tail = {
            github: `/pulls?state=${state}&sort=updated&direction=desc&per_page=${size}`,
            gitlab: `/merge_requests?state=${state}&order_by=updated_at&sort=desc&per_page=${size}`,
            forgejo: `/pulls?state=${state}&sort=recentupdate&limit=${size}`,
        }[forge];
        return Listing.weighing(this.#api, this.#url + tail, (on, body) =>
            PullRequest.weighed(on, body),
        );
    }

    /**
     * The flow that reads the pull request `number`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `number` is not a whole number of none or more
     */
    pull(number: number): Get<PullRequest> {
        const pulls = this.forge() === 'gitlab' ? 'merge_requests' : 'pulls';
        return new Get(this.forge(), this.#get(`/${pulls}/${numbered(number)}`), (on, body) =>
            PullRequest.one(on, body),
        );
    }

    /**
     * The flow that opens `pull`, and reads it as it was opened.
     *
     * @throws {ForgeError} `empty` where its title or either branch is blank
     */
    openPull(pull: NewPull): Create<PullRequest> {
        const { title, head, base, body, draft } = pull.asked;
        if (blank(title) || blank(head) || blank(base)) {
            throw new ForgeError('empty');
        }
        const forge = this.forge();
        const gitlab = forge === 'gitlab';
        let marked = '';
        if (draft && gitlab) {
            marked = GITLAB_DRAFT;
        } else if (draft && forge === 'forgejo') {
            marked = FORGEJO_DRAFT;
        }
        const sent: Record<string, Sent> = {
            title: marked + title,
            [gitlab ? 'source_branch' : 'head']: head,
            [gitlab ? 'target_branch' : 'base']: base,
        };
        if (body !== undefined) {
            sent[gitlab ? 'description' : 'body'] = body;
        }
        if (forge === 'github') {
            sent['draft'] = draft;
        }
        const pulls = gitlab ? '/merge_requests' : '/pulls';
        return new Create(forge, this.#send(pulls, sent), (on, body) => PullRequest.one(on, body));
    }

    /**
     * The flow that changes the pull request `number` as `edit` says, and reads it as it was
     * changed.
     *
     * @throws {ForgeError} `empty` where `edit` changes nothing, or names a blank title or base;
     *   and `bad_name` where `number` is not a whole number of none or more up to `MOST_NUMBER`
     */
    editPull(number: number, edit: PullEdit): Create<PullRequest> {
        const { title, body, base } = edit.asked;
        const named = [title, base].filter((text) => text !== undefined);
        const nothing = title === undefined && body === undefined && base === undefined;
        if (nothing || named.some((text) => blank(text))) {
            throw new ForgeError('empty');
        }
        const gitlab = this.forge() === 'gitlab';
        const parts: readonly (readonly [string, string | undefined])[] = [
            ['title', title],
            [gitlab ? 'description' : 'body', body],
            [gitlab ? 'target_branch' : 'base', base],
        ];
        const sent: Record<string, Sent> = {};
        for (const [name, text] of parts) {
            if (text !== undefined) {
                sent[name] = text;
            }
        }
        return this.#pullChanged(number, sent);
    }

    /**
     * The flow that closes the pull request `number` without merging it, and reads it as it was
     * closed.
     *
     * @throws {ForgeError} `bad_name` where `number` is not a whole number of none or more up to
     *   `MOST_NUMBER`
     */
    closePull(number: number): Create<PullRequest> {
        const sent: Record<string, Sent> =
            this.forge() === 'gitlab' ? { state_event: 'close' } : { state: 'closed' };
        return this.#pullChanged(number, sent);
    }

    /**
     * The flow that lists the commits reachable from `reference`, a branch, a tag or a commit, or
     * from the default branch where it names none, the newest first. On Forgejo, what each commit
     * changed is not asked for, which it would otherwise work out for every one.
     *
     * @throws {ForgeError} `bad_name` where `reference` is empty or longer than is read
     */
    commits(reference?: string): Listing<Commit> {
        const forge = this.forge();
        const size = this.#size();
        const tail = {
            github: `/commits?per_page=${size}`,
            gitlab: `/repository/commits?per_page=${size}`,
            forgejo: `/commits?limit=${size}&stat=false&verification=false&files=false`,
        }[forge];
        const listing = Listing.weighing(this.#api, this.#url + tail, (on, body) =>
            Commit.weighed(on, body),
        );
        if (reference === undefined) {
            return listing;
        }
        return listing.asking(forge === 'gitlab' ? 'ref_name' : 'sha', queried(reference));
    }

    /**
     * The flow that reads the commit `sha`, or the one a branch or a tag names: it, or nothing
     * where there is none.
     *
     * @throws {ForgeError} `bad_name` where `sha` is empty, `.` or `..`, or longer than is read
     */
    commit(sha: string): Get<Commit> {
        const named = segment(sha);
        const tail = {
            github: `/commits/${named}`,
            gitlab: `/repository/commits/${named}`,
            forgejo: `/git/commits/${named}`,
        }[this.forge()];
        return new Get(this.forge(), this.#get(tail), (on, body) => Commit.one(on, body));
    }

    /**
     * The flow that reads the last commit reachable from `reference`, a branch, a tag or a commit,
     * that changed `path`, a file or what lies below a directory: it, or nothing where none did, as
     * where nothing is at the path. Its committer's time is when the path last changed there, which
     * no read of a file or a tree says.
     *
     * One page of one commit is asked of the forge's listing of commits, so the forge walks the
     * history and answers the newest alone.
     *
     * @throws {ForgeError} `bad_path` where `path` is not a file's path, and `bad_name` where
     *   `reference` is empty or longer than is read
     */
    lastCommit(reference: string, path: string): Get<Commit> {
        const named = percentForm(checkedPath(path));
        const from = queried(reference);
        const tail = {
            github: `/commits?per_page=1&sha=${from}&path=${named}`,
            gitlab: `/repository/commits?per_page=1&ref_name=${from}&path=${named}`,
            forgejo: `/commits?limit=1&stat=false&verification=false&files=false&sha=${from}&path=${named}`,
        }[this.forge()];
        return new Get(this.forge(), this.#get(tail), (on, body) => Commit.newest(on, body));
    }

    /**
     * The flow that lists the releases, the newest first. GitHub and Forgejo list drafts only to a
     * token that may push. What a poll of them finds is as {@link Listing.readBack} says.
     */
    releases(): Listing<Release> {
        const forge = this.forge();
        const first = `${this.#url}/releases?${sizedBy(forge)}=${this.#size()}`;
        return Listing.weighing(this.#api, first, (on, body) => Release.weighed(on, body));
    }

    /**
     * The flow that reads the release of the tag `tag`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `tag` is empty, `.` or `..`, or longer than is read
     */
    release(tag: string): Get<Release> {
        const named = segment(tag);
        const tail = this.forge() === 'gitlab' ? `/releases/${named}` : `/releases/tags/${named}`;
        return new Get(this.forge(), this.#get(tail), (on, body) => Release.one(on, body));
    }

    /**
     * The flow that publishes `release`, and reads it as it was published.
     *
     * @throws {ForgeError} `empty` where its tag is blank, and `unsupported` where it is a draft or
     *   a pre-release on GitLab, which has neither
     */
    publish(release: NewRelease): Create<Release> {
        const { tag, target, name, body, draft, prerelease } = release.asked;
        if (blank(tag)) {
            throw new ForgeError('empty');
        }
        const forge = this.forge();
        const gitlab = forge === 'gitlab';
        if (gitlab && (draft || prerelease)) {
            throw new ForgeError('unsupported');
        }
        const sent: Record<string, Sent> = { tag_name: tag };
        if (target !== undefined) {
            sent[gitlab ? 'ref' : 'target_commitish'] = target;
        }
        if (name !== undefined) {
            sent['name'] = name;
        }
        if (body !== undefined) {
            sent[gitlab ? 'description' : 'body'] = body;
        }
        if (!gitlab) {
            sent['draft'] = draft;
            sent['prerelease'] = prerelease;
        }
        return new Create(forge, this.#send('/releases', sent), (on, body) =>
            Release.one(on, body),
        );
    }

    /**
     * The flow that comments `text` on the issue `number`.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where `number` is not a
     *   whole number of none or more
     */
    commentOnIssue(number: number, text: string): Create<Comment> {
        return this.#comment(`/issues/${numbered(number)}/notes`, number, text);
    }

    /**
     * The flow that comments `text` on the pull request `number`: on GitHub and Forgejo as on an
     * issue, which shares its numbers, and on GitLab as a note on the merge request.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where `number` is not a
     *   whole number of none or more
     */
    commentOnPull(number: number, text: string): Create<Comment> {
        return this.#comment(`/merge_requests/${numbered(number)}/notes`, number, text);
    }

    /** The flow that comments `text` at `notes` on GitLab, and on the issue `number` elsewhere. */
    #comment(notes: string, number: number, text: string): Create<Comment> {
        if (blank(text)) {
            throw new ForgeError('empty');
        }
        const tail = this.forge() === 'gitlab' ? notes : `/issues/${numbered(number)}/comments`;
        return new Create(this.forge(), this.#send(tail, { body: text }), (on, body) =>
            Comment.one(on, body),
        );
    }

    /**
     * The flow that reads the file at `path` on `branch`, a branch, a tag or a commit, with what a
     * write names to replace it.
     *
     * @throws {ForgeError} `bad_path` where `path` is not a file's path, and `bad_name` where
     *   `branch` is empty or longer than is read
     */
    file(branch: string, path: string): ReadFile {
        return ReadFile.at(this, path, branch);
    }

    /**
     * The flow that writes `change` on `branch` as one commit, each of its files compared with what
     * it expects.
     *
     * GitHub takes one file through its contents API and several through its Git data API, which
     * writes each file as a plain file; Forgejo takes one through its contents API and several
     * through its own API of changed files; GitLab takes any through its commits API.
     *
     * @throws {ForgeError} `bad_name` where `branch` names nothing, a revision is empty or longer
     *   than is read, or an author is not as git writes one; `bad_path` where a path is not a
     *   file's; `empty` where the message is blank, the change writes no file or an author is
     *   blank; `too_many` where it writes more than {@link MOST_CHANGED} files or one twice; and
     *   `unsupported` where it names a committer on GitLab
     */
    commitFiles(branch: string, change: Change): Committing {
        const checked = checkedChange(branch, change);
        checkedSigned(change.signed(), this.forge());
        return new Committing(this, branch, checked);
    }

    /**
     * The flow that writes `change` on `branch` as one commit made on `head`, the commit the caller
     * read the branch at, as {@link commitFiles} writes one.
     *
     * GitHub may answer a read of a branch with the head it had before a write it has just taken. A
     * commit of several files that started from that answer would compare its files at a commit
     * the caller did not read, and be refused. So the caller that knows the head names it: the
     * commit's tree is read from the commit itself, which never changes, each file is compared at
     * it, and the branch is moved on only where it is still at it. A branch that moved on from
     * `head` is a `conflict`.
     *
     * Only GitHub's commit of several files starts from a head: every other write compares its
     * files in the commit itself, and is written as {@link commitFiles} writes it.
     *
     * @throws {ForgeError} as {@link commitFiles}, and `bad_name` where `head` is empty, `.` or
     *   `..`, or longer than is read
     */
    commitFilesFrom(branch: string, change: Change, head: string): Committing {
        segment(head);
        return new Committing(this, branch, checkedChange(branch, change), head);
    }

    /**
     * The flow that reads the branch `name`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
     */
    branch(name: string): Get<Branch> {
        const named = segment(name);
        const tail =
            this.forge() === 'gitlab' ? `/repository/branches/${named}` : `/branches/${named}`;
        return new Get(this.forge(), this.#get(tail), (on, body) => Branch.one(on, body));
    }

    /**
     * The flow that makes the branch `name` at the commit `from`, and reads it as it was made.
     *
     * A branch is made from a commit's full sha alone, as a branch or a tag named in its place
     * would be read as each forge reads it, which differs, and a short sha as GitHub reads none.
     *
     * @throws {ForgeError} `bad_name` where `name` is no name git gives a branch, as
     *   `git check-ref-format --branch` holds one, or is longer than is read, or `from` is not a
     *   full sha of 40 or 64 lower-case hexadecimal digits. The forge refuses a
     *   branch that is there as `conflict`, and a commit that is not there as `missing` or
     *   `conflict`, as it tells them.
     */
    createBranch(name: string, from: string): Create<Branch> {
        branchNamed(name);
        if (!fullSha(from)) {
            throw new ForgeError('bad_name');
        }
        const forge = this.forge();
        let request: HttpRequest;
        if (forge === 'github') {
            request = this.#send('/git/refs', { ref: HEADS + name, sha: from });
        } else if (forge === 'gitlab') {
            const tail = `/repository/branches?branch=${queried(name)}&ref=${escaped(from)}`;
            request = this.#send(tail, {});
        } else {
            request = this.#send('/branches', { new_branch_name: name, old_ref_name: from });
        }
        return new Create(forge, request, (on, body) => Branch.made(on, body), true);
    }

    /**
     * The flow that removes the branch `name`.
     *
     * @throws {ForgeError} `bad_name` where `name` is no name git gives a branch, as
     *   `git check-ref-format --branch` holds one, or is longer than is read. The forge refuses a
     *   branch that is not there as `missing` on GitLab and Forgejo, which answer it `404`; GitHub
     *   answers it `422`, as it answers a branch it will not remove, which is refused as
     *   `answered` with what GitHub said.
     */
    deleteBranch(name: string): Acting {
        branchNamed(name);
        const forge = this.forge();
        let tail: string;
        if (forge === 'github') {
            tail = `/git/refs/heads/${pathSegments(name)}`;
        } else if (forge === 'gitlab') {
            tail = `/repository/branches/${segment(name)}`;
        } else {
            tail = `/branches/${segment(name)}`;
        }
        return new Acting(forge, this.#api.request('DELETE', this.#url + tail));
    }

    /**
     * The flow that moves the branch `name` to the commit `to`, its full sha, and reads it as it
     * was moved: only to a commit that follows on from where it is, unless `force` says to move it
     * wherever it is, as a caller that keeps a branch of its own sets it back. `force` writes over
     * whatever the branch is at, so a caller that read it first moves it by
     * {@link Repository.moveBranchFrom}, from the commit it read alone.
     *
     * GitHub alone moves a branch. GitLab and Forgejo only remove one and make it again, between
     * which another may write to it.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo; `bad_name` where `name` is no name
     *   git gives a branch, as `git check-ref-format --branch` holds one, or is longer than is
     *   read, or `to` is not a full sha of 40 or 64 lower-case hexadecimal digits. The forge
     *   refuses as `conflict` a `to` that does not follow on from where the branch is where
     *   `force` is not set, and a branch that is not there, both of which GitHub answers `422`.
     */
    moveBranch(name: string, to: string, force: boolean): Create<Branch> {
        githubAlone(this.forge());
        branchNamed(name);
        if (!fullSha(to)) {
            throw new ForgeError('bad_name');
        }
        const request = movedReference(this, name, to, force);
        return new Create('github', request, (on, body) => Branch.made(on, body), true);
    }

    /**
     * The flow that moves the GitHub branch `name` to the commit `to`, any commit, and only where it
     * is still at the commit `from`: the compare-and-swap that sets a branch a caller keeps back, or
     * on, without writing over a commit another writer moved it to since the caller read it at
     * `from`. Both are full shas. It answers the commit the branch was moved to.
     *
     * GitHub compares the branch as it moves it, so no write in between is lost. GitLab and Forgejo
     * move no branch, as {@link Repository.moveBranch} says.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo; `bad_name` where `name` is no name
     *   git gives a branch, as `git check-ref-format --branch` holds one, or is longer than is read,
     *   or `from` or `to` is not a full sha in lower case
     */
    moveBranchFrom(name: string, from: string, to: string): MovingFrom {
        githubAlone(this.forge());
        branchNamed(name);
        if (!fullSha(from) || !fullSha(to)) {
            throw new ForgeError('bad_name');
        }
        return new MovingFrom(this, name, from, to);
    }

    /**
     * The flow that lists the entries of the tree at `reference`, a branch, a tag or a commit,
     * below `path`, or below its root where it names none, however deep, each with its path from
     * the root.
     *
     * GitHub answers it in one page, which it cuts short past its own limit, and the listing is not
     * whole where it does; Forgejo and GitLab page it.
     *
     * @throws {ForgeError} `bad_path` where `path` is not a path, and `bad_name` where `reference`
     *   names nothing
     */
    tree(reference: string, path?: string): Listing<Entry> {
        return Entry.listing(this, reference, path, true);
    }

    /**
     * The flow that reads every check of the commit `sha`: its check runs and its statuses on
     * GitHub, each in the order the forge lists them, its statuses elsewhere, the latest of each
     * name on GitHub and Forgejo and of each job on GitLab. GitHub and Forgejo take a branch or a
     * tag in place of a commit; GitLab takes a commit's sha alone.
     *
     * Each listing is read within the limits a listing is, and what was found is not whole where
     * either stopped at them.
     *
     * @throws {ForgeError} `bad_name` where `sha` is empty, `.` or `..`, or longer than is read
     */
    checks(sha: string): Checking {
        const named = segment(sha);
        const forge = this.forge();
        const size = this.#size();
        const runs =
            forge === 'github'
                ? new Listing(
                      this.#api,
                      `${this.#url}/commits/${named}/check-runs?per_page=${String(size)}`,
                      (_, body) => Check.runs(body),
                  )
                : undefined;
        let tail = `/commits/${named}/status?per_page=${String(size)}`;
        if (forge === 'gitlab') {
            tail = `/repository/commits/${named}/statuses?per_page=${String(size)}`;
        } else if (forge === 'forgejo') {
            tail = `/commits/${named}/status?limit=${String(size)}`;
        }
        return new Checking(
            runs,
            new Listing(this.#api, this.#url + tail, (on, body) => Check.statuses(on, body)),
        );
    }

    /**
     * The flow that reads what the branch `name` requires of a pull request into it before it is
     * merged.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
     */
    requiredChecks(name: string): Requiring {
        const named = segment(name);
        const branch =
            this.forge() === 'gitlab' ? `/repository/branches/${named}` : `/branches/${named}`;
        const first = `${this.#url}/rules/branches/${named}?per_page=${String(this.#size())}`;
        const rules = new Listing(this.#api, first, (_, body) => Requiring.rules(body));
        return new Requiring(this, this.#get(branch), rules);
    }

    /**
     * The flow that keeps the comment `marker` names on what it is `on` up to date with `text`,
     * which is written with the marker after it, as the account `author`: the one whose token the
     * flow is run with, and the only one whose comment it edits. The comments are listed oldest
     * first.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where the number is not a
     *   whole number of none or more, or is larger than {@link MOST_NUMBER}, the author is blank,
     *   or the marker is blank, longer than {@link MOST_NAME}, on more than one line, holds `--`,
     *   `<` or `>`, or starts or ends with `-`
     */
    keepComment(on: On, author: string, marker: string, text: string): Keeping<Comment> {
        if (blank(text)) {
            throw new ForgeError('empty');
        }
        const number = numbered(on.number);
        const line = markerOf(author, marker);
        const tail = commentsAt(this.forge(), on, number, String(this.#size()));
        const list = new Listing(this.#api, this.#url + tail, (at, body) => Comment.page(at, body));
        const body = `${text}\n\n${line}`;
        return new Keeping(this, list, author, line, body, keptComment(this, on, body));
    }

    /**
     * The flow that lists the tags: GitHub as it orders them, by name, GitLab the last changed
     * first, and Forgejo the newest first.
     *
     * An annotated tag that Forgejo lists has no `commit` until {@link completeTag} has asked, as the
     * listing names what the tag points at and not what that is. GitLab names a commit for each,
     * which of an annotated tag is `unconfirmed`.
     */
    tags(): Listing<Tag> {
        return tags(this);
    }

    /**
     * The flow that reads the tag `name`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, longer than is read, or holds a name
     *   between its `/`s that is empty, `.` or `..`
     */
    tag(name: string): Tagging {
        return tag(this, name);
    }

    /**
     * The flow that reads of `named`, which a listing, a batch or an earlier reading named, what it
     * does not say and the forge does, and finds the whole tag, asking for no more than that; or
     * nothing where there is nothing more to ask.
     *
     * GitLab says all it says of a tag in its listing, and {@link confirmTag} asks whether it is so.
     * Forgejo's says all but whether an annotated tag points at a commit, which one request asks; where it answers that it reaches none, the tag
     * is found as it was given. GitHub's listing says a name and a commit alone, so the tag is read
     * as {@link tag} reads it, where a batch names the tag's object, which is then all that is read.
     * A tag that points at a tag object is followed on from there.
     *
     * @throws {ForgeError} `bad_name` as {@link tag} says, and `malformed` where the tag names an
     *   object by what is no full sha
     */
    completeTag(named: Tag): Tagging | undefined {
        return completeTag(this, named);
    }

    /**
     * The flow that asks GitLab whether `named`, an annotated tag, reaches the commit it names, as
     * `Tag.unconfirmed` says it may not, in one request; or nothing where the commit is no forge's
     * word alone.
     *
     * It finds the tag with the commit its object reaches, or, where it reaches none, with that
     * object as its target, as GitLab does not say what the object points at.
     *
     * @throws {ForgeError} `malformed` where the tag names its object by what is no full sha
     */
    confirmTag(named: Tag): Tagging | undefined {
        return confirmTag(this, named);
    }

    /**
     * The flow that lists the milestones `which` names, as each forge orders them: GitHub by when
     * each is due, the soonest first, GitLab and Forgejo the first made first.
     */
    milestones(which: Which): Listing<Milestone> {
        return milestones(this, which);
    }

    /**
     * The flow that reads the milestone `number`: it, or nothing where there is none. GitLab reads
     * a milestone by an id of its instance, so there its listing is asked for the one with the
     * number.
     *
     * @throws {ForgeError} `bad_name` where `number` is no whole number of none or more up to
     *   `MOST_NUMBER`
     */
    milestone(number: number): Get<Milestone> {
        return milestone(this, number);
    }

    /**
     * The flow that lists its deployments, the newest first, to the environment `environment` alone
     * where it names one.
     *
     * @throws {ForgeError} `unsupported` on Forgejo, which has no deployments, and `bad_name` where
     *   `environment` is empty or longer than is read
     */
    deployments(environment?: string): Listing<Deployment> {
        return deployments(this, environment);
    }

    /**
     * The flow that lists the statuses of the GitHub deployment `id`, the newest first: the states
     * it reached.
     *
     * @throws {ForgeError} `unsupported` on GitLab, whose deployment holds its one state itself, and
     *   on Forgejo, which has no deployments; and `bad_name` where `id` is no whole number of none
     *   or more up to `MOST_NUMBER`
     */
    deploymentStatuses(id: number): Listing<DeploymentStatus> {
        return deploymentStatuses(this, id);
    }

    /**
     * The flow that lists its CI variables: GitHub's and Forgejo's Actions variables, GitLab's
     * project variables. GitHub lists at most 30 of them on a page, whatever a page asks for, and
     * leads to the next. How many there are in all is the listing's `total` where GitHub says, by
     * its `total_count`, and GitLab, by its `X-Total`.
     */
    variables(): Listing<Variable> {
        return variables(this);
    }

    /**
     * The flow that reads the variable `name`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
     */
    variable(name: string): Get<Variable> {
        return variable(this, name);
    }

    /**
     * The flow that makes the variable `name`, holding `value`, sent as a `Secret` body, and kept
     * as `options` says on GitLab, as each forge keeps one where it says none. One that is there
     * is refused as `conflict`.
     *
     * @throws {ForgeError} as {@link Repository.variable} says, and `unsupported` where an option
     *   is asked for of GitHub or Forgejo
     */
    createVariable(
        name: string,
        value: string,
        options: VariableOptions = new VariableOptions(),
    ): Making {
        return createVariable(this, name, value, options);
    }

    /**
     * The flow that sets the variable `name`, which is there, to hold `value`, sent as a `Secret`
     * body, and on GitLab to be kept as `options` says.
     *
     * @throws {ForgeError} as {@link Repository.variable} says, and `unsupported` where an option
     *   is asked for of GitHub or Forgejo
     */
    updateVariable(
        name: string,
        value: string,
        options: VariableOptions = new VariableOptions(),
    ): Acting {
        return updateVariable(this, name, value, options);
    }

    /**
     * The flow that removes the variable `name`.
     *
     * @throws {ForgeError} as {@link Repository.variable} says
     */
    deleteVariable(name: string): Acting {
        return deleteVariable(this, name);
    }

    /**
     * The flow that hands the pull request `number` to the merge queue of its base, on the
     * condition that its head is `head`, a full sha: the forge refuses it where the branch has
     * moved on. GitHub's merge queue takes it through GitHub's GraphQL API, the pull request read
     * first for the id that API names it by; GitLab adds the merge request to its train once its
     * pipeline passes, as GitHub's queue waits for its checks.
     *
     * @throws {ForgeError} `unsupported` on Forgejo, which has no merge queue, and `bad_name` where
     *   `number` is no whole number of none or more up to `MOST_NUMBER` or `head` is not a full sha
     *   in lower case
     */
    enqueue(number: number, head: string): Queueing {
        return enqueue(this, number, head);
    }

    /**
     * The flow that takes the pull request `number` out of its merge queue: through GitHub's
     * GraphQL API, or by cancelling the merge request's automatic merge on GitLab, which takes it
     * off its train, the way a GitLab before 19.5 does it where the newer is not routed.
     *
     * @throws {ForgeError} as {@link Repository.enqueue} says, but for the head
     */
    dequeue(number: number): Queueing {
        return dequeue(this, number);
    }

    /**
     * The flow that lists what waits in the merge queue of `branch`, a page at a time: GitHub's
     * merge queue's entries through its GraphQL API, its first ahead, and the merge requests on
     * GitLab's active merge train, the first ahead; nothing where the forge has no such repository
     * or GitHub's branch no queue.
     *
     * @throws {ForgeError} `unsupported` on Forgejo, which has no merge queue, and `bad_name` where
     *   `branch` is empty, `.` or `..`, or longer than is read
     */
    queue(branch: string): Listing<QueueEntry> {
        return queue(this, branch);
    }

    /**
     * The flow that lists its security alerts, the open ones alone where `which` says, raised by
     * `tool`, or by any tool where it names none, the newest raised first: GitHub's code scanning,
     * Dependabot or secret scanning alerts, page by page, and GitLab's vulnerabilities, which
     * GitLab lists through its GraphQL API alone and to GitLab Ultimate alone, page by page by the
     * cursor each ends at. Either is a {@link Listing}, read whole within the API's limits or read
     * back by a poll, which asks GitHub for them by when each last changed.
     *
     * @throws {ForgeError} `unsupported` on Forgejo, which raises none; on GitHub for every tool, as
     *   it lists one at a time, and for a tool it has not; and for a GitLab project named by its
     *   number, as GitLab's GraphQL API names a project by its path alone
     */
    alerts(which: Which, tool?: AlertTool): Listing<Alert> {
        return this.forge() === 'gitlab'
            ? vulnerabilities(this, tool, which)
            : githubAlerts(this, tool, which);
    }

    /**
     * The flow that lists each version of a GitLab project's packages of the type `kind`, or of
     * every type where it names none, the newest first.
     *
     * @throws {ForgeError} `unsupported` on GitHub and Forgejo, where a package is its owner's,
     *   which `Owner.packages` lists, and `bad_name` where `kind` is empty or longer than is read
     */
    packages(kind?: string): Listing<Package> {
        return projectPackages(this, kind);
    }

    /** How many items a page of its listings asks for. */
    #size(): number {
        return this.#api.readWithin().pageOn(this.forge());
    }

    /** A request reading `tail` below it. */
    #get(tail: string): HttpRequest {
        return this.#api.request('GET', this.#url + tail);
    }

    /**
     * The flow that sends `sent` to change the pull request `number`: GitLab's `PUT` of a merge
     * request, and GitHub's and Forgejo's `PATCH` of a pull request.
     */
    #pullChanged(number: number, sent: Readonly<Record<string, Sent>>): Create<PullRequest> {
        const named = numbered(number);
        const forge = this.forge();
        const [method, tail] =
            forge === 'gitlab'
                ? (['PUT', `/merge_requests/${named}`] as const)
                : (['PATCH', `/pulls/${named}`] as const);
        const request = this.#api.request(method, this.#url + tail, bodyOf(sent));
        return new Create(forge, request, (on, body) => PullRequest.one(on, body));
    }

    /** A request posting `sent` as JSON to `tail` below it. */
    #send(tail: string, sent: Readonly<Record<string, Sent>>): HttpRequest {
        return this.#api.request('POST', this.#url + tail, bodyOf(sent));
    }
}
