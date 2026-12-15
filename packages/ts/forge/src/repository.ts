// A repository on a forge, and the flows that read and write it.

import { longerThan } from '@nightworksio/lunarlight-bytes';
import { type HttpRequest, percentForm } from '@nightworksio/lunarlight-http';

import { type Alert, type AlertTool, githubAlerts } from './alert.ts';
import type { Api, NewIssue, NewPull, NewRelease } from './api.ts';
import { type Sent, bodyOf } from './body.ts';
import { Branch, HEADS, fullSha } from './branch.ts';
import { Check, Checking, Requiring } from './check.ts';
import {
    type Change,
    Committing,
    MOST_CHANGED,
    ReadFile,
    checkedPath,
    pathSegments,
} from './files.ts';
import { Entry } from './tree.ts';
import { ForgeError } from './error.ts';
import { type Forge, type Which, sizedBy, stateOf } from './forge.ts';
import {
    type Deployment,
    type DeploymentStatus,
    deploymentStatuses,
    deployments,
} from './deployment.ts';
import { Acting, Create, Get } from './flow.ts';
import { Comment, Commit, Issue, Release } from './items.ts';
import { PullRequest } from './pull.ts';
import { Keeping, type On } from './keep.ts';
import { Listing } from './listing.ts';
import { type Milestone, milestone, milestones } from './milestone.ts';
import { type Package, projectPackages } from './package.ts';
import { type Queueing, dequeue, enqueue } from './queue.ts';
import { type QueueEntry, queue } from './queued.ts';
import { type Tag, type Tagging, tag, tags } from './tag.ts';
import {
    type Making,
    type Variable,
    createVariable,
    deleteVariable,
    updateVariable,
    variable,
    variables,
} from './variable.ts';
import { vulnerabilities } from './vulnerabilities.ts';
import { MOST_NAME, blank, escaped, marked, numbered, queried, segment } from './names.ts';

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
        const checked = checkedPath(path);
        const reference = queried(branch);
        const tail =
            this.forge() === 'gitlab'
                ? `/repository/files/${escaped(checked)}?ref=${reference}`
                : `/contents/${pathSegments(checked)}?ref=${reference}`;
        return new ReadFile(this, checked, this.#get(tail));
    }

    /**
     * The flow that writes `change` on `branch` as one commit, each of its files compared with what
     * it expects.
     *
     * GitHub takes one file through its contents API and several through its Git data API, which
     * writes each file as a plain file; Forgejo takes one through its contents API and several
     * through its own API of changed files; GitLab takes any through its commits API.
     *
     * @throws {ForgeError} `bad_name` where `branch` names nothing or a revision is empty or longer
     *   than is read; `bad_path` where a path is not a file's; `empty` where the message is blank
     *   or the change writes no file; and `too_many` where it writes more than
     *   {@link MOST_CHANGED} files or one twice
     */
    commitFiles(branch: string, change: Change): Committing {
        segment(branch);
        if (change.isEmpty() || blank(change.message())) {
            throw new ForgeError('empty');
        }
        if (change.len() > MOST_CHANGED) {
            throw new ForgeError('too_many');
        }
        const paths = new Set<string>();
        for (const { path, revision } of change.files()) {
            if (paths.has(checkedPath(path))) {
                throw new ForgeError('too_many');
            }
            paths.add(path);
            const named = revision?.asStr();
            if (named !== undefined && (named === '' || longerThan(named, MOST_NAME))) {
                throw new ForgeError('bad_name');
            }
        }
        return new Committing(this, branch, change);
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
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read,
     *   or `from` is not a full sha of 40 or 64 lower-case hexadecimal digits. The forge refuses a
     *   branch that is there as `conflict`, and a commit that is not there as `missing` or
     *   `conflict`, as it tells them.
     */
    createBranch(name: string, from: string): Create<Branch> {
        segment(name);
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
        const below = path === undefined ? undefined : checkedPath(path);
        const forge = this.forge();
        const size = this.#size();
        let tail: string;
        if (forge === 'gitlab') {
            const at = below === undefined ? '' : `path=${percentForm(below)}&`;
            tail = `/repository/tree?${at}ref=${queried(reference)}&recursive=true&per_page=${size}`;
        } else {
            const at = below === undefined ? '' : `:${pathSegments(below)}`;
            const query = forge === 'github' ? 'recursive=1' : `recursive=true&per_page=${size}`;
            tail = `/git/trees/${segment(reference)}${at}?${query}`;
        }
        return new Listing(this.#api, this.#url + tail, (on, body) =>
            Entry.page(on, below ?? '', body),
        );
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
     * flow is run with, and the only one whose comment it edits.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where the number is not a
     *   whole number of none or more, or is larger than {@link MOST_NUMBER}, the author is blank,
     *   or the marker is blank, longer than {@link MOST_NAME}, on more than one line, holds `--`,
     *   `<` or `>`, or starts or ends with `-`
     */
    keepComment(on: On, author: string, marker: string, text: string): Keeping {
        if (blank(text)) {
            throw new ForgeError('empty');
        }
        const number = numbered(on.number);
        if (blank(author) || !marked(marker)) {
            throw new ForgeError('bad_name');
        }
        const forge = this.forge();
        const size = String(this.#size());
        let tail = `/issues/${number}/comments?per_page=${size}`;
        if (forge === 'gitlab') {
            const notes = on.pull ? 'merge_requests' : 'issues';
            tail = `/${notes}/${number}/notes?sort=asc&order_by=created_at&per_page=${size}`;
        } else if (forge === 'forgejo') {
            tail = `/issues/${number}/comments`;
        }
        const line = `<!-- ${marker} -->`;
        const list = new Listing(this.#api, this.#url + tail, (at, body) => Comment.page(at, body));
        return new Keeping(this, on, author, line, `${text}\n\n${line}`, list);
    }

    /**
     * The flow that lists the tags: GitHub as it orders them, by name, GitLab the last changed
     * first, and Forgejo the newest first.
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
     * The flow that makes the variable `name`, holding `value`, sent as a `Secret` body. One that is
     * there is refused as `conflict` where the forge answers `409`, as GitHub and Forgejo do.
     *
     * @throws {ForgeError} as {@link Repository.variable} says
     */
    createVariable(name: string, value: string): Making {
        return createVariable(this, name, value);
    }

    /**
     * The flow that sets the variable `name`, which is there, to hold `value`, sent as a `Secret`
     * body.
     *
     * @throws {ForgeError} as {@link Repository.variable} says
     */
    updateVariable(name: string, value: string): Acting {
        return updateVariable(this, name, value);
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
     * The flow that starts every job of the run `id` again: GitHub's workflow run, or Forgejo's,
     * once it has ended.
     *
     * @throws {ForgeError} `unsupported` on GitLab, which starts a pipeline's failed and cancelled
     *   jobs again but not those that passed, as {@link Repository.rerunFailed} asks, and
     *   `bad_name` where `id` is no whole number of none or more up to `MOST_NUMBER`
     */
    rerun(id: number): Acting {
        const named = numbered(id);
        if (this.forge() === 'gitlab') {
            throw new ForgeError('unsupported');
        }
        return this.#act(`/actions/runs/${named}/rerun`);
    }

    /**
     * The flow that starts the jobs of the run `id` that failed again, with the jobs that depend on
     * them: GitHub's `rerun-failed-jobs`, and GitLab's retry of a pipeline, which starts its
     * cancelled jobs again too.
     *
     * @throws {ForgeError} `unsupported` on Forgejo, which starts a whole run again or one job, and
     *   `bad_name` where `id` is no whole number of none or more up to `MOST_NUMBER`
     */
    rerunFailed(id: number): Acting {
        const named = numbered(id);
        const forge = this.forge();
        if (forge === 'forgejo') {
            throw new ForgeError('unsupported');
        }
        return this.#act(
            forge === 'gitlab'
                ? `/pipelines/${named}/retry`
                : `/actions/runs/${named}/rerun-failed-jobs`,
        );
    }

    /**
     * The flow that starts the job `id` again, with the jobs that depend on it on GitHub and
     * Forgejo: a job is named by its id in the repository on each, as GitHub's
     * `actions/jobs/{id}/rerun`, GitLab's `jobs/{id}/retry` and Forgejo's `actions/jobs/{id}/rerun`
     * name it. A Gitea names a job below its run, and answers this one as not there.
     *
     * @throws {ForgeError} `bad_name` where `id` is no whole number of none or more up to
     *   `MOST_NUMBER`
     */
    rerunJob(id: number): Acting {
        const named = numbered(id);
        return this.#act(
            this.forge() === 'gitlab' ? `/jobs/${named}/retry` : `/actions/jobs/${named}/rerun`,
        );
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

    /** The flow that posts to `tail` below it, with no body. */
    #act(tail: string): Acting {
        return new Acting(this.forge(), this.#api.request('POST', this.#url + tail));
    }

    /** How many items a page of its listings asks for. */
    #size(): number {
        return this.#api.readWithin().pageOn(this.forge());
    }

    /** A request reading `tail` below it. */
    #get(tail: string): HttpRequest {
        return this.#api.request('GET', this.#url + tail);
    }

    /** A request posting `sent` as JSON to `tail` below it. */
    #send(tail: string, sent: Readonly<Record<string, Sent>>): HttpRequest {
        return this.#api.request('POST', this.#url + tail, bodyOf(sent));
    }
}
