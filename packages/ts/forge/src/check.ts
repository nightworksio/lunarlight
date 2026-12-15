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

import type { Repository } from './repository.ts';
import { checked } from './answer.ts';
import type { Forge } from './forge.ts';
import { Listed, type Listing } from './listing.ts';
import { type CheckValidators, Rechecking } from './rechecking.ts';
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

    private constructor(
        id: number | undefined,
        name: string,
        kind: CheckKind,
        state: CheckState,
        said: string,
        url: string | undefined,
        description: string | undefined,
        allowedToFail: boolean,
    ) {
        this.#id = id;
        this.#name = name;
        this.#kind = kind;
        this.#state = state;
        this.#said = said;
        this.#url = url;
        this.#description = description;
        this.#allowedToFail = allowedToFail;
    }

    /**
     * The check runs one page of GitHub's lists, and how many it lists in all.
     *
     * @internal
     */
    static runs(body: string): readonly [readonly Check[], number] {
        const runs = items(needed(members(root(body)), 'check_runs'));
        const checks = runs.map((node) => {
            const found = members(node);
            const id = maybeNumber(found, 'id');
            const name = text(found, 'name');
            const status = text(found, 'status');
            const conclusion = maybeText(found, 'conclusion');
            const url = maybeText(found, 'html_url');
            const output = maybe(found, 'output');
            const title = output === undefined ? undefined : maybeText(members(output), 'title');
            const state = runState(status, conclusion);
            return new Check(id, name, 'run', state, conclusion ?? status, url, title, false);
        });
        return [checks, runs.length];
    }

    /**
     * The statuses one page of `forge`'s lists of a commit's statuses lists, and how many it lists
     * in all: GitLab's commit statuses, GitHub's and Forgejo's combined status.
     *
     * @internal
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
        const checks = nodes.map((node) => {
            const found = members(node);
            const id = maybeNumber(found, 'id');
            const name = text(found, gitlab ? 'name' : 'context');
            const said = text(found, stateIn(forge, found));
            const allowed = gitlab && flag(found, 'allow_failure');
            const description = maybeText(found, 'description');
            const url = maybeText(found, 'target_url');
            const state = statusState(forge, said, allowed);
            return new Check(id, name, 'status', state, said, url, description, allowed);
        });
        return [checks, nodes.length];
    }

    /**
     * Its id on the forge, where it names one: a check run's, a status's, a GitLab job's, which a
     * caller tells one of a commit's checks from another of the same name by, such as a
     * pipeline's own from those of another pipeline on the commit.
     */
    id(): number | undefined {
        return this.#id;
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

    /** @internal */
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
            this.#found.push(...step.found.items());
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
     * The same checks, asked again by `validators`, those each page of their listings was answered
     * with when they were last read, as a `Rechecked` listing hands them back: a poll of a
     * commit's checks, which reads them again only where a page changed. Given none, they are read
     * whole, as this reads them.
     */
    relisted(validators: CheckValidators): Rechecking {
        return new Rechecking(this.#runs, this.#statuses, validators);
    }
}

/** What a branch requires before a pull request into it is merged. */
export class Required {
    readonly #checks: readonly string[];
    readonly #pipeline: boolean;

    /** @internal */
    constructor(checks: readonly string[] = [], pipeline = false) {
        this.#checks = checks;
        this.#pipeline = pipeline;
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
    readonly #rules: Listing<string>;
    #stage: Asking = 'branch';
    /**
     * The names of the checks required, in the order they were first named, each once: a set, so
     * that a name is looked up in time that does not grow with how many a forge lists. `start`
     * sets it as every run begins.
     */
    #checks!: Set<string>;

    /** @internal */
    constructor(repository: Repository, branch: HttpRequest, rules: Listing<string>) {
        this.#repository = repository;
        this.#branch = branch;
        this.#rules = rules;
    }

    /**
     * The checks one page of GitHub's rules of a branch requires, and how many rules it lists.
     *
     * @internal
     */
    static rules(body: string): readonly [readonly string[], number] {
        const rules = items(root(body));
        const checks: string[] = [];
        for (const node of rules) {
            const found = members(node);
            const kind = text(found, 'type');
            // A rule of another type is set with anything, which is not read, but is written once.
            const parameters = maybe(found, 'parameters');
            if (kind !== 'required_status_checks') {
                continue;
            }
            if (parameters === undefined) {
                throw malformed();
            }
            const named = needed(members(parameters), 'required_status_checks');
            for (const check of items(named)) {
                checks.push(text(members(check), 'context'));
            }
        }
        return [checks, rules.length];
    }

    start(): HttpRequest {
        this.#stage = 'branch';
        this.#checks = new Set();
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
            // A GitHub that keeps no rulesets has no such listing.
            this.#add(step.found?.items() ?? []);
            return this.#done(false);
        }
        if (stage === 'project') {
            const found = members(root(checked(forge, response)));
            return this.#done(flag(found, 'only_allow_merge_if_pipeline_succeeds'));
        }
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const body = checked(forge, response);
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
        return { act: 'done', found: new Required([...this.#checks], pipeline) };
    }
}
