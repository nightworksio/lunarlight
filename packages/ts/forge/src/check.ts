// What CI said of a commit: its checks, each read into one state, and what a branch requires of
// them before a pull request into it is merged.

import type { Node } from '@nightworksio/lunarlight-json';
import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import { append } from '@nightworksio/lunarlight-shared';

import type { Repository } from './repository.ts';
import { checked } from './answer.ts';
import type { Forge } from './forge.ts';
import { Listed, type Listing } from './listing.ts';
import {
    type Members,
    flag,
    items,
    listed,
    malformed,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    root,
    text,
    texts,
} from './read.ts';

/**
 * Where a check stands, as every forge's states are read into one: `pending` where it is not done
 * yet, queued, running or waiting for a person; `passed` where it is done and does not stand in
 * the way, passed, skipped or neutral; `failed` where it failed, errored, was cancelled or timed
 * out.
 */
export type CheckState = 'pending' | 'passed' | 'failed';

/** Every state a check is in, in the order each language lists them. */
export const CHECK_STATES: readonly CheckState[] = ['pending', 'passed', 'failed'];

/**
 * Which of a forge's two kinds of check one is: a GitHub check `run`, which an app reports, or a
 * commit `status`, by its context on GitHub and Forgejo, or a GitLab pipeline's job or an external
 * status by its name.
 */
export type CheckKind = 'run' | 'status';

/** Every kind of check, in the order each language lists them. */
export const CHECK_KINDS: readonly CheckKind[] = ['run', 'status'];

/** The conclusions of a GitHub check run that do not stand in the way. */
const PASSING_RUN: ReadonlySet<string> = new Set(['success', 'neutral', 'skipped']);

/** What a check is made of, as a page of the forge's lists names it. */
interface Fields {
    readonly id: number | undefined;
    readonly name: string;
    readonly kind: CheckKind;
    readonly state: CheckState;
    readonly said: string;
    readonly url: string | undefined;
    readonly description: string | undefined;
    readonly allowedToFail: boolean;
}

/** One check of a commit. */
export class Check {
    readonly #id: number | undefined;
    readonly #name: string;
    readonly #kind: CheckKind;
    readonly #state: CheckState;
    readonly #said: string;
    readonly #url: string | undefined;
    readonly #description: string | undefined;
    readonly #allowedToFail: boolean;

    private constructor(fields: Fields) {
        this.#id = fields.id;
        this.#name = fields.name;
        this.#kind = fields.kind;
        this.#state = fields.state;
        this.#said = fields.said;
        this.#url = fields.url;
        this.#description = fields.description;
        this.#allowedToFail = fields.allowedToFail;
    }

    /**
     * The check runs one page of GitHub's lists, and how many it lists in all.
     *
     * @internal
     */
    static runs(body: string): readonly [readonly Check[], number] {
        const runs = items(needed(members(root(body)), 'check_runs'));
        const checks = runs.map((node) => Check.run(node));
        return [checks, runs.length];
    }

    /**
     * The statuses one page of `forge`'s lists of a commit's statuses lists, and how many it lists
     * in all: GitLab's commit statuses, GitHub's and Forgejo's combined status.
     */
    static statuses(forge: Forge, body: string): readonly [readonly Check[], number] {
        const gitlab = forge === 'gitlab';
        let nodes: readonly Node[];
        if (gitlab) {
            nodes = items(root(body));
        } else {
            const statuses = maybe(members(root(body)), 'statuses');
            nodes = statuses === undefined ? [] : items(statuses);
        }
        const checks = nodes.map((node) => Check.status(forge, node));
        return [checks, nodes.length];
    }

    /** The check run `node` describes, as GitHub writes one. */
    static run(node: Node): Check {
        const found = members(node);
        const id = maybeNumber(found, 'id');
        const name = text(found, 'name');
        const status = text(found, 'status');
        const conclusion = maybeText(found, 'conclusion');
        const url = maybeText(found, 'html_url');
        const output = maybe(found, 'output');
        const title = output === undefined ? undefined : maybeText(members(output), 'title');
        const state = runState(status, conclusion);
        return new Check({
            id,
            name,
            kind: 'run',
            state,
            said: conclusion ?? status,
            url,
            description: title,
            allowedToFail: false,
        });
    }

    /** The commit status `node` describes, as `forge` writes one. */
    static status(forge: Forge, node: Node): Check {
        const gitlab = forge === 'gitlab';
        const found = members(node);
        const id = maybeNumber(found, 'id');
        const name = text(found, gitlab ? 'name' : 'context');
        const said = text(found, stateIn(forge, found));
        const allowed = gitlab && flag(found, 'allow_failure');
        const description = maybeText(found, 'description');
        const url = maybeText(found, 'target_url');
        const state = statusState(forge, said, allowed);
        return new Check({
            id,
            name,
            kind: 'status',
            state,
            said,
            url,
            description,
            allowedToFail: allowed,
        });
    }

    /**
     * Its id on the forge, where it names one: a check run's, a status's, a GitLab job's, which a
     * caller tells one of a commit's checks from another of the same name by, such as a
     * pipeline's own from those of another pipeline on the commit.
     */
    id(): number | undefined {
        return this.#id;
    }

    /**
     * The state of a GitHub check run, or of a workflow run, a job or a check suite, that is
     * `status`, and `conclusion` where it is done, as a check's is read: for the forge's families.
     */
    static stateOfRun(status: string, conclusion: string | undefined): CheckState {
        return runState(status, conclusion);
    }

    /**
     * The state of a status, a pipeline or a job that `forge` says is `said`, which may fail where
     * `allowed`, as a check's is read: for the forge's families. Only GitLab says one may fail.
     */
    static stateOfStatus(forge: Forge, said: string, allowed = false): CheckState {
        return statusState(forge, said, allowed);
    }

    /**
     * The state of a run, a pipeline, a job or a task that `forge` says is `said`, which may fail
     * where `allowed`: a GitLab pipeline's or job's as a status's is read, and Forgejo's by the
     * words it names a run's states by. For the forge's families. Only GitLab says one may fail.
     */
    static stateOfRan(forge: Forge, said: string, allowed = false): CheckState {
        return ranState(forge, said, allowed);
    }

    /** Its name: a check run's, a status's context, a GitLab job's name. A branch requires a check by this name. */
    name(): string {
        return this.#name;
    }

    /** Which kind of check it is. */
    kind(): CheckKind {
        return this.#kind;
    }

    /** Where it stands. */
    state(): CheckState {
        return this.#state;
    }

    /**
     * The forge's own word for where it stands, which {@link Check.state} reads: a check run's
     * conclusion, or its status before it has one; a status's state.
     */
    said(): string {
        return this.#said;
    }

    /** Where its details are, where the forge names a page. */
    url(): string | undefined {
        return this.#url;
    }

    /** What it says of itself, where it says anything: a status's description, a check run's title. */
    description(): string | undefined {
        return this.#description;
    }

    /**
     * Whether it may fail without standing in the way, as a GitLab job that allows failure may; no
     * other forge has such a check.
     */
    allowedToFail(): boolean {
        return this.#allowedToFail;
    }
}

/**
 * The name of the member a status's state is written in: GitLab's and Forgejo's `status`, GitHub's
 * `state`, which Forgejo's is read by as well. A status that writes both is not read.
 */
function stateIn(forge: Forge, found: Members): string {
    if (forge === 'gitlab') {
        return 'status';
    }
    const [status, state] = [found.get('status'), found.get('state')];
    if (status !== undefined && state !== undefined) {
        throw malformed();
    }
    return status === undefined ? 'state' : 'status';
}

/**
 * The state of a GitHub check run, or a workflow run, that is `status`, and `conclusion` where it is
 * done.
 *
 * @internal
 */
export function runState(status: string, conclusion: string | undefined): CheckState {
    if (status !== 'completed') {
        return 'pending';
    }
    return conclusion !== undefined && PASSING_RUN.has(conclusion) ? 'passed' : 'failed';
}

/**
 * The state of a status that `forge` says is `said`, which may fail where `allowed`.
 *
 * @internal
 */
export function statusState(forge: Forge, said: string, allowed: boolean): CheckState {
    const gitlab = forge === 'gitlab';
    if (
        said === 'success' ||
        (gitlab && said === 'skipped') ||
        (forge === 'forgejo' && said === 'warning') ||
        // A manual job that may fail is one a pipeline passes without.
        (gitlab && said === 'manual' && allowed)
    ) {
        return 'passed';
    }
    if (
        said === 'failure' ||
        said === 'error' ||
        (gitlab && (said === 'failed' || said === 'canceled'))
    ) {
        return 'failed';
    }
    return 'pending';
}

/**
 * The state of a GitLab pipeline or job that says `said`, which may fail where `allowed`, or of a
 * Forgejo run, job or task that says it: Forgejo names a run's states as no status of its commits
 * is named.
 *
 * @internal
 */
export function ranState(forge: Forge, said: string, allowed: boolean): CheckState {
    if (forge !== 'forgejo') {
        return statusState(forge, said, allowed);
    }
    if (said === 'success' || said === 'skipped') {
        return 'passed';
    }
    return said === 'failure' || said === 'cancelled' ? 'failed' : 'pending';
}

/**
 * The flow that reads every check of a commit: on GitHub its check runs and then its statuses, each
 * a listing of its own; elsewhere its statuses. It finds nothing where the forge has no such
 * repository or commit, or shows none to the token.
 */
export class Checking implements Flow<Listed<Check> | undefined> {
    readonly #runs: Listing<Check> | undefined;
    readonly #statuses: Listing<Check>;
    // Where the run stands, which `start` sets as every run begins.
    #onRuns!: boolean;
    #found!: Check[];
    #whole!: boolean;

    /** Made by forge and the packages of its families, of the listings of runs and of statuses. */
    constructor(runs: Listing<Check> | undefined, statuses: Listing<Check>) {
        this.#runs = runs;
        this.#statuses = statuses;
    }

    start(): HttpRequest {
        this.#found = [];
        this.#whole = true;
        this.#onRuns = this.#runs !== undefined;
        return (this.#runs ?? this.#statuses).start();
    }

    /**
     * @throws {ForgeError} as each listing is refused: where the forge refuses a page, answers one
     *   that is too long or not a listing, or names a next page that cannot be read or is outside
     *   its API
     */
    answer(response: HttpResponse): Step<Listed<Check> | undefined> {
        const list = this.#onRuns && this.#runs !== undefined ? this.#runs : this.#statuses;
        const step = list.answer(response);
        if (step.act === 'send') {
            return step;
        }
        if (step.found === undefined) {
            // The first listing says whether there is such a commit; the statuses after GitHub's
            // check runs answering that there are none of it list nothing.
            if (this.#onRuns || this.#runs === undefined) {
                return { act: 'done', found: undefined };
            }
        } else {
            this.#whole &&= step.found.whole();
            append(this.#found, step.found.items());
        }
        if (this.#onRuns) {
            this.#onRuns = false;
            return { act: 'send', request: this.#statuses.start() };
        }
        return { act: 'done', found: new Listed(this.#found, this.#whole) };
    }

    run(send: Send): Promise<Listed<Check> | undefined> {
        return run(this, send);
    }

    /**
     * Its listings: GitHub's check runs, where it reads them, and the statuses, for the forge's
     * families, which ask them again by their validators.
     */
    listings(): readonly [Listing<Check> | undefined, Listing<Check>] {
        return [this.#runs, this.#statuses];
    }
}

/** What a branch requires before a pull request into it is merged. */
export class Required {
    readonly #checks: readonly string[];
    readonly #pipeline: boolean;
    readonly #branch: Branched;

    /** @internal */
    constructor(checks: readonly string[] = [], pipeline = false, branch: Branched = UNBRANCHED) {
        this.#checks = checks;
        this.#pipeline = pipeline;
        this.#branch = branch;
    }

    /**
     * The names of the checks that must pass, each once, in the order the forge first names them:
     * on GitHub those its branch protection and its rulesets require, together; on Forgejo those
     * its branch protection names, which may be patterns a name is matched against. GitLab
     * requires no check by its name.
     */
    checks(): readonly string[] {
        return this.#checks;
    }

    /**
     * Whether every pipeline must succeed, as a GitLab project may require of each merge request;
     * no other forge has such a rule.
     */
    pipeline(): boolean {
        return this.#pipeline;
    }

    /**
     * The commit the branch's head was at when it was read, where the forge names it, so that a
     * caller that merges after it can tell the branch moved on.
     */
    head(): string | undefined {
        return this.#branch.head;
    }

    /** Whether the forge says the branch is protected, as it says with the branch. */
    protected(): boolean {
        return this.#branch.protected;
    }

    /**
     * Whether a pull request into the branch is merged through a queue: GitHub's where a ruleset's
     * `merge_queue` rule applies to it, GitLab's where its project runs merge trains. Forgejo has
     * no merge queue.
     */
    mergeQueue(): boolean {
        return this.#branch.mergeQueue;
    }

    /**
     * Whether it is everything the branch requires: not where GitHub lists more rules of the branch
     * than the limits read. A check that must pass may then be one that is not named, and a merge
     * queue one that is not said, so a caller that merges by what is required merges nothing by
     * this.
     */
    whole(): boolean {
        return !this.#branch.cut;
    }

    /** How GitHub's merge queue merges what it holds, where its rule says so in a way read here. */
    mergeQueueMethod(): MergeMethod | undefined {
        return this.#branch.mergeQueueMethod;
    }
}

/**
 * How a pull request's commits are brought into its base: `merge`, a merge commit; `squash`, one
 * commit of all its changes; `rebase`, each of its commits made again on the base; and
 * `fast_forward`, the base moved on to its head, where the head holds the base: on Forgejo alone,
 * whose call names it. GitHub's merge queue merges by the first three.
 */
export type MergeMethod = 'merge' | 'squash' | 'rebase' | 'fast_forward';

/** What a branch is when read, beside the checks it requires. */
interface Branched {
    /** Whether the rules were cut before their end. */
    readonly cut: boolean;
    readonly head: string | undefined;
    readonly protected: boolean;
    readonly mergeQueue: boolean;
    readonly mergeQueueMethod: MergeMethod | undefined;
}

/** A branch of no head, unprotected, merged through no queue. */
const UNBRANCHED: Branched = {
    cut: false,
    head: undefined,
    protected: false,
    mergeQueue: false,
    mergeQueueMethod: undefined,
};

/** The method GitHub's merge queue names `said`, where it is one of those it names. */
const QUEUED_BY: ReadonlyMap<string, MergeMethod> = new Map([
    ['MERGE', 'merge'],
    ['SQUASH', 'squash'],
    ['REBASE', 'rebase'],
]);

/** What one of GitHub's rules of a branch requires, of those read. */
type Rule = { readonly check: string } | { readonly queue: MergeMethod | undefined };

/**
 * What one of GitHub's rules of a branch, `node`, requires: the checks a rule of required status
 * checks names, or the method a merge queue merges by, and nothing of a rule of another type.
 */
function ruleIn(node: Node): readonly Rule[] {
    const found = members(node);
    const kind = text(found, 'type');
    // A rule of another type is set with anything, which is not read, but is written once.
    const parameters = maybe(found, 'parameters');
    if (kind !== 'required_status_checks' && kind !== 'merge_queue') {
        return [];
    }
    const named = parameters === undefined ? undefined : members(parameters);
    const checks = named === undefined ? undefined : requiredIn(named);
    const method = named === undefined ? undefined : maybeText(named, 'merge_method');
    if (kind === 'merge_queue') {
        return [{ queue: method === undefined ? undefined : QUEUED_BY.get(method) }];
    }
    if (named !== undefined && checks === undefined) {
        throw malformed();
    }
    return (checks ?? []).map((check) => ({ check }));
}

/** The contexts a rule's parameters, `named`, name as required status checks, if they name any. */
function requiredIn(named: Members): readonly string[] | undefined {
    if (maybe(named, 'required_status_checks') === undefined) {
        return undefined;
    }
    return items(needed(named, 'required_status_checks')).map((check) =>
        text(members(check), 'context'),
    );
}

/** Where the flow of what a branch requires stands. */
type Asking = 'branch' | 'rules' | 'project';

/**
 * The flow that reads what a branch requires: nothing where the forge has no such repository or
 * branch, or shows none to the token.
 *
 * GitHub's branch protection is read with the branch, and its rulesets' rules after it, and the
 * checks either requires are together what is required. GitLab requires a pipeline to succeed,
 * where its project says so, of a merge request into any branch. Forgejo names the checks its
 * branch protection requires with the branch.
 */
export class Requiring implements Flow<Required | undefined> {
    readonly #repository: Repository;
    readonly #branch: HttpRequest;
    readonly #rules: Listing<Rule>;
    #stage: Asking = 'branch';
    /** What the branch is, as read so far. `start` sets it as every run begins. */
    #branched!: Branched;
    /**
     * The names of the checks required, in the order they were first named, each once: a set, so
     * that a name is looked up in time that does not grow with how many a forge lists. `start`
     * sets it as every run begins.
     */
    #checks!: Set<string>;

    /** @internal */
    constructor(repository: Repository, branch: HttpRequest, rules: Listing<Rule>) {
        this.#repository = repository;
        this.#branch = branch;
        this.#rules = rules;
    }

    /**
     * What one page of GitHub's rules of a branch requires, and how many rules it lists. A rule of
     * required status checks that names no parameters requires no check; one of a merge queue that
     * names none merges by a method it does not say.
     *
     * @internal
     */
    static rules(body: string): readonly [readonly Rule[], number] {
        const rules = items(root(body));
        return [rules.flatMap(ruleIn), rules.length];
    }

    start(): HttpRequest {
        this.#stage = 'branch';
        this.#checks = new Set();
        this.#branched = UNBRANCHED;
        return this.#branch;
    }

    /**
     * @throws {ForgeError} where the forge refuses, or answers what is too long or not a branch, a
     *   project or a listing of rules
     */
    answer(response: HttpResponse): Step<Required | undefined> {
        const forge = this.#repository.forge();
        const stage = this.#stage;
        this.#stage = 'branch';
        if (stage === 'rules') {
            const step = this.#rules.answer(response);
            if (step.act === 'send') {
                this.#stage = 'rules';
                return step;
            }
            this.#branched = { ...this.#branched, cut: step.found?.whole() === false };
            // A GitHub that keeps no rulesets has no such listing.
            for (const rule of step.found?.items() ?? []) {
                if ('check' in rule) {
                    this.#add([rule.check]);
                } else {
                    this.#branched = {
                        ...this.#branched,
                        mergeQueue: true,
                        mergeQueueMethod: this.#branched.mergeQueueMethod ?? rule.queue,
                    };
                }
            }
            return this.#done(false);
        }
        if (stage === 'project') {
            const found = members(root(checked(forge, response)));
            this.#branched = { ...this.#branched, mergeQueue: flag(found, 'merge_trains_enabled') };
            return this.#done(flag(found, 'only_allow_merge_if_pipeline_succeeds'));
        }
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const body = checked(forge, response);
        this.#headed(forge, root(body));
        if (forge === 'github') {
            this.#protected(root(body));
            this.#stage = 'rules';
            return { act: 'send', request: this.#rules.start() };
        }
        if (forge === 'gitlab') {
            this.#stage = 'project';
            const repository = this.#repository;
            return { act: 'send', request: repository.api().request('GET', repository.url()) };
        }
        const found = members(root(body));
        const contexts =
            maybe(found, 'status_check_contexts') === undefined
                ? []
                : texts(found, 'status_check_contexts');
        if (flag(found, 'enable_status_check')) {
            this.#add(contexts);
        }
        return this.#done(false);
    }

    run(send: Send): Promise<Required | undefined> {
        return run(this, send);
    }

    /** The head and the protection of the branch `node` describes, as `forge` writes one. */
    #headed(forge: Forge, node: Node): void {
        const found = members(node);
        const commit = maybe(found, 'commit');
        const named = forge === 'github' ? 'sha' : 'id';
        const head = commit === undefined ? undefined : text(members(commit), named);
        this.#branched = { ...this.#branched, head, protected: flag(found, 'protected') };
    }

    /** The checks GitHub's branch protection of the branch `node` describes requires. */
    #protected(node: Node): void {
        const protection = maybe(members(node), 'protection');
        const required =
            protection === undefined
                ? undefined
                : maybe(members(protection), 'required_status_checks');
        if (required !== undefined) {
            const found = members(required);
            this.#add(texts(found, 'contexts'));
            this.#add(listed(found, 'checks').map((check) => text(members(check), 'context')));
        }
    }

    /** `names` added to what is required, each that is not there yet, in the order the forge named them. */
    #add(names: readonly string[]): void {
        for (const name of names) {
            this.#checks.add(name);
        }
    }

    /** What was found, every pipeline required to succeed where `pipeline`. */
    #done(pipeline: boolean): Step<Required | undefined> {
        return { act: 'done', found: new Required([...this.#checks], pipeline, this.#branched) };
    }
}
