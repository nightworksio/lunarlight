// A repository's CI runs: GitHub's workflow runs, GitLab's pipelines and Forgejo's runs and tasks,
// listed, read one at a time and polled; the jobs of a run; GitHub's check suites; and every
// forge's commit statuses. Each is read into one `CheckState`, as a check is: GitHub's by its
// status and its conclusion, GitLab's and Forgejo's by their status, the forge's own word kept
// beside it.

import {
    Account,
    Check,
    type CheckState,
    Checking,
    type Forge,
    ForgeError,
    Get,
    Listing,
    type Moment,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import {
    type Members,
    type Polling,
    type Weighed,
    atAny,
    changed,
    flag,
    get,
    items,
    maybe,
    maybeNumber,
    malformed,
    maybeText,
    members,
    needed,
    number,
    numbered,
    pageSize,
    queried,
    root,
    segment,
    text,
} from '@nightworksio/lunarlight-forge/family';

/**
 * Where a GitLab pipeline or job that says `said`, which may fail where `allowed`, or a Forgejo
 * run, job or task that says it, stands: Forgejo names a run's states as no status of its commits
 * is named.
 */
function ranState(forge: Forge, said: string, allowed: boolean): CheckState {
    if (forge !== 'forgejo') {
        return Check.stateOfStatus(forge, said, allowed);
    }
    if (said === 'success' || said === 'skipped') {
        return 'passed';
    }
    return said === 'failure' || said === 'cancelled' ? 'failed' : 'pending';
}

/** The moment `found` writes as `name`, where it writes one. */
function momentOf(found: Members, name: string): Moment | undefined {
    return atAny(maybeText(found, name));
}

/** What a poll weighs an item by. */
interface Dated {
    id(): number;
    created(): Moment | undefined;
    updated(): Moment | undefined;
}

/**
 * `item`, weighed as a poll does: by its id, and when it last changed, else when it was made, so
 * one whose time cannot be read is weighed by its id alone.
 */
function stamped<T extends Dated>(item: T): Weighed<T> {
    const at = changed(item.id(), item.created()?.toString() ?? '', item.updated()?.toString());
    return [at, item];
}

/**
 * A listing whose every page `read` reads, each item weighed as a poll does, read back as `polling`
 * says beside it.
 */
function weighing<T extends Dated>(
    asked: Repository,
    tail: string,
    read: (forge: Forge, body: string) => readonly T[],
    polling: Omit<Polling<T>, 'weigh'> = {},
): Listing<T> {
    const page = (forge: Forge, body: string): readonly [readonly T[], number] => {
        const all = read(forge, body);
        return [all, all.length];
    };
    const weigh = (forge: Forge, body: string): readonly Weighed<T>[] =>
        read(forge, body).map(stamped);
    return new Listing(asked.api(), asked.url() + tail, page, { weigh, ...polling });
}

/**
 * Which runs a listing asks for: each it names, as the forge names it, where it names one, and
 * every run where it names none.
 */
export class RunQuery {
    readonly #status: string | undefined;
    readonly #event: string | undefined;
    readonly #branch: string | undefined;
    readonly #headSha: string | undefined;

    /** Every run. */
    constructor(status?: string, event?: string, branch?: string, headSha?: string) {
        this.#status = status;
        this.#event = event;
        this.#branch = branch;
        this.#headSha = headSha;
    }

    /**
     * Only runs whose status or conclusion the forge names `status`: GitHub's `status`, which takes
     * either; GitLab's pipeline `status`; Forgejo's run `status`.
     */
    status(status: string): RunQuery {
        return new RunQuery(status, this.#event, this.#branch, this.#headSha);
    }

    /**
     * Only runs started by `event`, as the forge names it: GitHub's and Forgejo's `push` or
     * `pull_request`, GitLab's pipeline `source`, such as `merge_request_event`.
     */
    event(event: string): RunQuery {
        return new RunQuery(this.#status, event, this.#branch, this.#headSha);
    }

    /** Only runs on the branch `branch`: GitLab's pipelines of the ref of that name, which may be a tag's. */
    branch(branch: string): RunQuery {
        return new RunQuery(this.#status, this.#event, branch, this.#headSha);
    }

    /** Only runs on the commit `sha`. */
    headSha(sha: string): RunQuery {
        return new RunQuery(this.#status, this.#event, this.#branch, sha);
    }

    /**
     * What it asks, in the order it is asked: the status, the event, the branch and the commit.
     *
     * @internal
     */
    asked(): readonly (string | undefined)[] {
        return [this.#status, this.#event, this.#branch, this.#headSha];
    }
}

/** What a run holds. */
interface RunFields {
    readonly id: number;
    readonly number: number | undefined;
    readonly attempt: number | undefined;
    readonly workflow: string | undefined;
    readonly title: string | undefined;
    readonly event: string | undefined;
    readonly reference: string | undefined;
    readonly sha: string | undefined;
    readonly state: CheckState;
    readonly said: string;
    readonly actor: Account | undefined;
    readonly url: string | undefined;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
    readonly stopped: Moment | undefined;
}

/** A CI run: a GitHub workflow run, a GitLab pipeline, a Forgejo run, or a Forgejo task, which is one job of a run run once. */
export class Run {
    readonly #of: RunFields;

    private constructor(fields: RunFields) {
        this.#of = fields;
    }

    /**
     * The run `found` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, found: Members): Run {
        if (forge === 'github') {
            const status = text(found, 'status');
            const conclusion = maybeText(found, 'conclusion');
            return new Run({
                id: number(found, 'id'),
                number: maybeNumber(found, 'run_number'),
                attempt: maybeNumber(found, 'run_attempt'),
                workflow: maybeText(found, 'name'),
                title: maybeText(found, 'display_title'),
                event: maybeText(found, 'event'),
                reference: maybeText(found, 'head_branch'),
                sha: maybeText(found, 'head_sha'),
                state: Check.stateOfRun(status, conclusion),
                said: conclusion ?? status,
                actor: Account.maybe(forge, maybe(found, 'actor')),
                url: maybeText(found, 'html_url'),
                created: momentOf(found, 'created_at'),
                updated: momentOf(found, 'updated_at'),
                stopped: undefined,
            });
        }
        if (forge === 'gitlab') {
            const said = text(found, 'status');
            const state = ranState(forge, said, false);
            const stopped = momentOf(found, 'finished_at');
            return new Run({
                id: number(found, 'id'),
                number: maybeNumber(found, 'iid'),
                attempt: undefined,
                workflow: maybeText(found, 'name'),
                title: undefined,
                event: maybeText(found, 'source'),
                reference: maybeText(found, 'ref'),
                sha: maybeText(found, 'sha'),
                state,
                said,
                actor: Account.maybe(forge, maybe(found, 'user')),
                url: maybeText(found, 'web_url'),
                created: momentOf(found, 'created_at'),
                updated: momentOf(found, 'updated_at'),
                stopped: state === 'pending' ? undefined : stopped,
            });
        }
        const said = text(found, 'status');
        const state = ranState(forge, said, false);
        const stopped = momentOf(found, 'stopped');
        return new Run({
            id: number(found, 'id'),
            number: maybeNumber(found, 'index_in_repo'),
            attempt: undefined,
            workflow: maybeText(found, 'workflow_id'),
            title: maybeText(found, 'title'),
            event: maybeText(found, 'event'),
            reference: maybeText(found, 'prettyref'),
            sha: maybeText(found, 'commit_sha'),
            state,
            said,
            actor: Account.maybe(forge, maybe(found, 'trigger_user')),
            url: maybeText(found, 'html_url'),
            created: momentOf(found, 'created'),
            updated: momentOf(found, 'updated'),
            // Forgejo writes the start of 1970 of a run that has not stopped.
            stopped: state === 'pending' ? undefined : stopped,
        });
    }

    /**
     * The task `found` describes, as Forgejo writes one.
     *
     * @internal
     */
    static task(found: Members): Run {
        const said = text(found, 'status');
        return new Run({
            id: number(found, 'id'),
            number: maybeNumber(found, 'run_number'),
            attempt: undefined,
            workflow: maybeText(found, 'workflow_id'),
            title: maybeText(found, 'display_title'),
            event: maybeText(found, 'event'),
            reference: maybeText(found, 'head_branch'),
            sha: maybeText(found, 'head_sha'),
            state: ranState('forgejo', said, false),
            said,
            actor: undefined,
            url: maybeText(found, 'url'),
            created: momentOf(found, 'created_at'),
            updated: momentOf(found, 'updated_at'),
            stopped: undefined,
        });
    }

    /** Its id on the forge, which a run started again keeps on GitHub. */
    id(): number {
        return this.#of.id;
    }

    /**
     * Its number in the repository, where the forge counts them: GitHub's `run_number`, GitLab's
     * `iid`, Forgejo's `index_in_repo` and a task's `run_number`.
     */
    number(): number | undefined {
        return this.#of.number;
    }

    /** Which attempt it is, on GitHub, which runs one again under the same id. */
    attempt(): number | undefined {
        return this.#of.attempt;
    }

    /**
     * The workflow it ran, where the forge names it: GitHub's name of it, a GitLab pipeline's name,
     * Forgejo's file of it.
     */
    workflow(): string | undefined {
        return this.#of.workflow;
    }

    /** Its title, where the forge gives one: GitHub's `display_title`, Forgejo's `title` and a task's `display_title`. */
    title(): string | undefined {
        return this.#of.title;
    }

    /** What started it, as the forge names that: `push`, `pull_request`, GitLab's `merge_request_event`. */
    event(): string | undefined {
        return this.#of.event;
    }

    /** The branch or tag it ran on, by its name. */
    reference(): string | undefined {
        return this.#of.reference;
    }

    /** The commit it ran on. */
    sha(): string | undefined {
        return this.#of.sha;
    }

    /** Where it stands: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /**
     * The forge's own word for where it stands, which {@link Run.state} reads, and how it ended
     * once it is not pending: GitHub's conclusion, or its status before it has one; a pipeline's or
     * a Forgejo run's status.
     */
    said(): string {
        return this.#of.said;
    }

    /**
     * Who started it, where the forge says: GitHub's `actor`, Forgejo's `trigger_user`, and the
     * `user` of a GitLab pipeline read one at a time, which its listing does not name.
     */
    actor(): Account | undefined {
        return this.#of.actor;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** When it was made, where the forge says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, where the forge says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }

    /**
     * When it stopped, once it is not pending, where the forge says: a GitLab pipeline's
     * `finished_at`, a Forgejo run's `stopped`. GitHub names no such time; Forgejo writes one of a
     * run that has not stopped too, which is not read.
     */
    stopped(): Moment | undefined {
        return this.#of.stopped;
    }
}

/** The runs one page of `forge`'s lists, as it reads them. */
function runsOf(forge: Forge, body: string): readonly Run[] {
    const listed = forge === 'gitlab' ? root(body) : needed(members(root(body)), 'workflow_runs');
    return items(listed).map((node) => Run.read(forge, members(node)));
}

/** The tasks one page of Forgejo's lists, as it reads them. */
function tasksOf(_forge: Forge, body: string): readonly Run[] {
    const listed = needed(members(root(body)), 'workflow_runs');
    return items(listed).map((node) => Run.task(members(node)));
}

/**
 * The listing of the runs `query` asks for, the newest first: GitHub's workflow runs, GitLab's
 * pipelines by when each last changed, and Forgejo's runs. A Forgejo older than its runs' API has
 * no such listing, and it finds nothing there, as it does where the forge has no such repository.
 *
 * A run is weighed by its id and when it last changed. GitLab is asked for its pipelines by when
 * each last changed, newest first, so a poll stops at one the poll before had read. GitHub and
 * Forgejo list runs by when each was made, newest first, and a run made before a poll and changed
 * since, as one that ends after it is read, is found where it is listed on a page the read
 * reaches: one that runs while more runs were made than the pages read list is not, and nothing
 * says so.
 *
 * The latest run of a branch is the first this lists of a query of that branch, read within
 * limits of a page of 1.
 *
 * @throws {ForgeError} `bad_name` where a value `query` names is empty or longer than
 *   `MOST_NAME`
 */
export function runs(asked: Repository, query: RunQuery = new RunQuery()): Listing<Run> {
    const forge = asked.forge();
    const size = String(pageSize(asked.api()));
    let tail = `/actions/runs?per_page=${size}`;
    let names = ['status', 'event', 'branch', 'head_sha'];
    if (forge === 'gitlab') {
        tail = `/pipelines?per_page=${size}&order_by=updated_at&sort=desc`;
        names = ['status', 'source', 'ref', 'sha'];
    } else if (forge === 'forgejo') {
        tail = `/actions/runs?limit=${size}`;
        names = ['status', 'event', 'ref', 'head_sha'];
    }
    let listing = weighing(asked, tail, runsOf);
    query.asked().forEach((value, at) => {
        const name = names[at];
        if (value === undefined || name === undefined) {
            return;
        }
        // Forgejo names a run's branch by its full reference.
        const prefix = forge === 'forgejo' && name === 'ref' ? 'refs%2Fheads%2F' : '';
        listing = listing.asking(name, prefix + queried(value));
    });
    return listing;
}

/**
 * The listing of Forgejo's tasks, the newest first: each one job of a run, run once, read as a
 * {@link Run} of its workflow, numbered by its run. A Forgejo older than its tasks' API has no such
 * listing, and it finds nothing there.
 *
 * @throws {ForgeError} `unsupported` on GitHub and GitLab, which list jobs below their run, as
 *   {@link jobs} does
 */
export function tasks(asked: Repository): Listing<Run> {
    if (asked.forge() !== 'forgejo') {
        throw new ForgeError('unsupported');
    }
    return weighing(asked, `/actions/tasks?limit=${String(pageSize(asked.api()))}`, tasksOf);
}

/**
 * The flow that reads the run `id`: GitHub's workflow run, GitLab's pipeline or Forgejo's run, or
 * nothing where there is none.
 *
 * @throws {ForgeError} `bad_name` where `id` is larger than `MOST_NUMBER`
 */
export function run(asked: Repository, id: number): Get<Run> {
    const named = numbered(id);
    const tail = asked.forge() === 'gitlab' ? `/pipelines/${named}` : `/actions/runs/${named}`;
    return new Get(asked.forge(), get(asked, tail), (forge, body) =>
        Run.read(forge, members(root(body))),
    );
}

/** Which of a run's jobs a listing asks for. */
export class JobQuery {
    readonly #failed: boolean;
    readonly #retried: boolean;

    /** Each job of its latest attempt. */
    constructor(failed = false, retried = false) {
        this.#failed = failed;
        this.#retried = retried;
    }

    /**
     * Only those that failed: GitLab's asked by their scope, `failed` and `canceled`, and every
     * forge's kept where their state is failed.
     */
    failed(): JobQuery {
        return new JobQuery(true, this.#retried);
    }

    /**
     * Those of every attempt, not only the latest: GitHub's `filter=all` and GitLab's
     * `include_retried`. Forgejo lists a run's jobs of its latest attempt alone.
     */
    retried(): JobQuery {
        return new JobQuery(this.#failed, true);
    }

    /**
     * Whether it asks only for those that failed, and for those of every attempt.
     *
     * @internal
     */
    asked(): readonly [boolean, boolean] {
        return [this.#failed, this.#retried];
    }
}

/** What a job holds. */
interface JobFields {
    readonly id: number;
    readonly name: string;
    readonly state: CheckState;
    readonly said: string;
    readonly run: number | undefined;
    readonly sha: string | undefined;
    readonly attempt: number | undefined;
    readonly allowedToFail: boolean;
    readonly retried: boolean;
    readonly url: string | undefined;
}

/** One job of a run: GitHub's and Forgejo's job, GitLab's job of a pipeline. */
export class Job {
    readonly #of: JobFields;

    private constructor(fields: JobFields) {
        this.#of = fields;
    }

    /**
     * The job `found` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, found: Members): Job {
        const id = number(found, 'id');
        const name = text(found, 'name');
        const url = maybeText(found, forge === 'gitlab' ? 'web_url' : 'html_url');
        if (forge === 'github') {
            const status = text(found, 'status');
            const conclusion = maybeText(found, 'conclusion');
            return new Job({
                id,
                name,
                state: Check.stateOfRun(status, conclusion),
                said: conclusion ?? status,
                run: maybeNumber(found, 'run_id'),
                sha: maybeText(found, 'head_sha'),
                attempt: maybeNumber(found, 'run_attempt'),
                allowedToFail: false,
                retried: false,
                url,
            });
        }
        const said = text(found, 'status');
        if (forge === 'gitlab') {
            const allowed = flag(found, 'allow_failure');
            const pipeline = maybe(found, 'pipeline');
            const of = pipeline === undefined ? undefined : members(pipeline);
            return new Job({
                id,
                name,
                state: ranState(forge, said, allowed),
                said,
                run: of === undefined ? undefined : maybeNumber(of, 'id'),
                sha: of === undefined ? undefined : maybeText(of, 'sha'),
                attempt: undefined,
                allowedToFail: allowed,
                retried: flag(found, 'retried'),
                url,
            });
        }
        return new Job({
            id,
            name,
            state: ranState(forge, said, false),
            said,
            run: maybeNumber(found, 'run_id'),
            sha: undefined,
            attempt: maybeNumber(found, 'attempt'),
            allowedToFail: false,
            retried: false,
            url,
        });
    }

    /** Its id on the forge. */
    id(): number {
        return this.#of.id;
    }

    /** Its name. */
    name(): string {
        return this.#of.name;
    }

    /** Where it stands: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /** The forge's own word for where it stands, which {@link Job.state} reads. */
    said(): string {
        return this.#of.said;
    }

    /** The id of the run it is of, where the forge names it. */
    run(): number | undefined {
        return this.#of.run;
    }

    /** The commit it ran on, where the forge names it: Forgejo names none. */
    sha(): string | undefined {
        return this.#of.sha;
    }

    /** Which attempt of its run it is of, on GitHub and Forgejo. */
    attempt(): number | undefined {
        return this.#of.attempt;
    }

    /** Whether it may fail and its pipeline pass, as GitLab says of a job. */
    allowedToFail(): boolean {
        return this.#of.allowedToFail;
    }

    /** Whether it was run again since, as GitLab says of a job it lists with those of every attempt. */
    retried(): boolean {
        return this.#of.retried;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }
}

/** The jobs one page of `forge`'s lists. */
function jobsOf(forge: Forge, body: string): readonly Job[] {
    const listed = forge === 'github' ? needed(members(root(body)), 'jobs') : root(body);
    return items(listed).map((node) => Job.read(forge, members(node)));
}

/** `jobs`, those that failed alone where `failed`. */
function kept(jobs: readonly Job[], failed: boolean): readonly Job[] {
    return failed ? jobs.filter((job) => job.state() === 'failed') : jobs;
}

/**
 * The listing of the jobs of the run `run` that `query` asks for, in the order the forge lists
 * them: Forgejo's read whole in one answer, which it does not page.
 *
 * @throws {ForgeError} `bad_name` where `run` is larger than `MOST_NUMBER`; `unsupported` where
 *   `query` asks Forgejo for the jobs of every attempt
 */
export function jobs(
    asked: Repository,
    run: number,
    query: JobQuery = new JobQuery(),
): Listing<Job> {
    const named = numbered(run);
    const forge = asked.forge();
    const size = String(pageSize(asked.api()));
    const [failed, retried] = query.asked();
    const api = asked.api();
    if (forge === 'forgejo') {
        if (retried) {
            throw new ForgeError('unsupported');
        }
        const whole = (on: Forge, body: string): readonly [readonly Job[], number, 'last'] => {
            const all = jobsOf(on, body);
            return [kept(all, failed), all.length, 'last'];
        };
        return new Listing(api, `${asked.url()}/actions/runs/${named}/jobs`, whole);
    }
    let tail = `/actions/runs/${named}/jobs?per_page=${size}&filter=${retried ? 'all' : 'latest'}`;
    if (forge === 'gitlab') {
        tail = `/pipelines/${named}/jobs?per_page=${size}`;
        if (failed) {
            tail += '&scope%5B%5D=failed&scope%5B%5D=canceled';
        }
        if (retried) {
            tail += '&include_retried=true';
        }
    }
    const page = (on: Forge, body: string): readonly [readonly Job[], number] => {
        const all = jobsOf(on, body);
        return [kept(all, failed), all.length];
    };
    return new Listing(api, asked.url() + tail, page);
}

/**
 * The flow that reads the job `id`, or nothing where there is none.
 *
 * @throws {ForgeError} `bad_name` where `id` is larger than `MOST_NUMBER`
 */
export function job(asked: Repository, id: number): Get<Job> {
    const named = numbered(id);
    const tail = asked.forge() === 'gitlab' ? `/jobs/${named}` : `/actions/jobs/${named}`;
    return new Get(asked.forge(), get(asked, tail), (forge, body) =>
        Job.read(forge, members(root(body))),
    );
}

/** What a check suite holds. */
interface SuiteFields {
    readonly id: number;
    readonly app: string | undefined;
    readonly appName: string | undefined;
    readonly reference: string | undefined;
    readonly sha: string;
    readonly state: CheckState;
    readonly said: string;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
}

/** A GitHub check suite: the check runs one app made of one commit. */
export class CheckSuite {
    readonly #of: SuiteFields;

    private constructor(fields: SuiteFields) {
        this.#of = fields;
    }

    /**
     * The check suite `found` describes, as GitHub writes one.
     *
     * @internal
     */
    static read(found: Members): CheckSuite {
        const status = maybeText(found, 'status') ?? 'queued';
        const conclusion = maybeText(found, 'conclusion');
        const app = maybe(found, 'app');
        const made = app === undefined ? undefined : members(app);
        return new CheckSuite({
            id: number(found, 'id'),
            app: made === undefined ? undefined : maybeText(made, 'slug'),
            appName: made === undefined ? undefined : maybeText(made, 'name'),
            reference: maybeText(found, 'head_branch'),
            sha: text(found, 'head_sha'),
            state: Check.stateOfRun(status, conclusion),
            said: conclusion ?? status,
            created: momentOf(found, 'created_at'),
            updated: momentOf(found, 'updated_at'),
        });
    }

    /** Its id on GitHub. */
    id(): number {
        return this.#of.id;
    }

    /** The slug of the app it is of, where GitHub names it. */
    app(): string | undefined {
        return this.#of.app;
    }

    /** The name of the app it is of, where GitHub names it. */
    appName(): string | undefined {
        return this.#of.appName;
    }

    /** The branch it ran on, where GitHub names it. */
    reference(): string | undefined {
        return this.#of.reference;
    }

    /** The commit it ran on. */
    sha(): string {
        return this.#of.sha;
    }

    /** Where it stands: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /**
     * GitHub's own word for where it stands, which {@link CheckSuite.state} reads: its conclusion,
     * or its status before it has one, `queued` where it says neither.
     */
    said(): string {
        return this.#of.said;
    }

    /** When it was made, where GitHub says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, where GitHub says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }
}

/** The check suites one page of GitHub's lists, as it reads them. */
function suitesOf(_forge: Forge, body: string): readonly CheckSuite[] {
    const listed = needed(members(root(body)), 'check_suites');
    return items(listed).map((node) => CheckSuite.read(members(node)));
}

/**
 * The listing of the check suites of the commit, branch or tag `reference`, as GitHub lists them.
 * A poll reads them whole at every poll, as GitHub lists them in no order a poll can stop at.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have no check suites; `bad_name`
 *   where `reference` is empty, `.` or `..`, or longer than is read
 */
export function checkSuites(asked: Repository, reference: string): Listing<CheckSuite> {
    if (asked.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
    const named = segment(reference);
    const tail = `/commits/${named}/check-suites?per_page=${String(pageSize(asked.api()))}`;
    return weighing(asked, tail, suitesOf, { byMade: true });
}

/** What a commit status holds. */
interface StatusFields {
    readonly id: number;
    readonly context: string;
    readonly state: CheckState;
    readonly said: string;
    readonly description: string | undefined;
    readonly url: string | undefined;
    readonly sha: string | undefined;
    readonly creator: Account | undefined;
    readonly allowedToFail: boolean;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
}

/** One status set on a commit, of every one set on it: GitLab's of each job and of outside. */
export class CommitStatus {
    readonly #of: StatusFields;

    private constructor(fields: StatusFields) {
        this.#of = fields;
    }

    /**
     * The status `found` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, found: Members): CommitStatus {
        const id = number(found, 'id');
        if (forge === 'gitlab') {
            const said = text(found, 'status');
            const allowed = flag(found, 'allow_failure');
            const started = momentOf(found, 'started_at');
            const finished = momentOf(found, 'finished_at');
            return new CommitStatus({
                id,
                context: text(found, 'name'),
                state: ranState(forge, said, allowed),
                said,
                description: maybeText(found, 'description'),
                url: maybeText(found, 'target_url'),
                sha: maybeText(found, 'sha'),
                creator: Account.maybe(forge, maybe(found, 'author')),
                allowedToFail: allowed,
                created: momentOf(found, 'created_at'),
                updated: finished ?? started,
            });
        }
        // A status is written with its `state`, or Forgejo's `status`, and not with both.
        const state = found.get('state') !== undefined;
        if (state === (found.get('status') !== undefined)) {
            throw malformed();
        }
        const said = text(found, state ? 'state' : 'status');
        return new CommitStatus({
            id,
            context: text(found, 'context'),
            state: Check.stateOfStatus(forge, said, false),
            said,
            description: maybeText(found, 'description'),
            url: maybeText(found, 'target_url'),
            sha: undefined,
            creator: Account.maybe(forge, maybe(found, 'creator')),
            allowedToFail: false,
            created: momentOf(found, 'created_at'),
            updated: momentOf(found, 'updated_at'),
        });
    }

    /** Its id on the forge. */
    id(): number {
        return this.#of.id;
    }

    /** What it is of: GitHub's and Forgejo's context, GitLab's name of the job or status. */
    context(): string {
        return this.#of.context;
    }

    /** Where it stands: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /** The forge's own word for where it stands, which {@link CommitStatus.state} reads. */
    said(): string {
        return this.#of.said;
    }

    /** What it says of itself, where it says something. */
    description(): string | undefined {
        return this.#of.description;
    }

    /** The page it links to, where it links one. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** The commit it is set on, as GitLab names it. */
    sha(): string | undefined {
        return this.#of.sha;
    }

    /** Who set it, where the forge says. */
    creator(): Account | undefined {
        return this.#of.creator;
    }

    /** Whether it may fail and its pipeline pass, as GitLab says of a job. */
    allowedToFail(): boolean {
        return this.#of.allowedToFail;
    }

    /** When it was set, where the forge says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, where the forge says: GitLab's when it finished, or else started. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }
}

/** The statuses one page of `forge`'s lists, as it reads them. */
function statusesOf(forge: Forge, body: string): readonly CommitStatus[] {
    return items(root(body)).map((node) => CommitStatus.read(forge, members(node)));
}

/**
 * The listing of every status set on the commit, branch or tag `reference`, not only the latest of
 * each: GitLab's of every job of each of its pipelines. A poll asks Forgejo for them by when each
 * last changed, and reads GitLab's whole at every poll, as GitLab lists them by when each was
 * made.
 *
 * @throws {ForgeError} `bad_name` where `reference` is empty, `.` or `..`, or longer than is read
 */
export function statuses(asked: Repository, reference: string): Listing<CommitStatus> {
    const named = segment(reference);
    const size = String(pageSize(asked.api()));
    const forge = asked.forge();
    if (forge === 'gitlab') {
        const tail = `/repository/commits/${named}/statuses?all=true&per_page=${size}`;
        return weighing(asked, tail, statusesOf, { byMade: true });
    }
    if (forge === 'forgejo') {
        const tail = `/commits/${named}/statuses?limit=${size}`;
        return weighing(asked, tail, statusesOf, { byChange: 'sort=recentupdate' });
    }
    return weighing(asked, `/commits/${named}/statuses?per_page=${size}`, statusesOf);
}

/**
 * The flow that reads the checks of the commit `sha` that the GitLab pipeline `pipeline` ran: its
 * jobs and the statuses set on it from outside, the latest of each job, as `Repository.checks`
 * reads them of every pipeline on the commit. A caller tells a pipeline's own checks from those of
 * the commit's other pipelines so, as a merge request's pipeline and a branch's both run on its
 * head.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, which run no pipelines; `bad_name`
 *   where `sha` is empty, `.` or `..`, or longer than is read, or `pipeline` is larger than
 *   `MOST_NUMBER`
 */
export function pipelineChecks(asked: Repository, sha: string, pipeline: number): Checking {
    if (asked.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const named = segment(sha);
    const of = numbered(pipeline);
    const size = String(pageSize(asked.api()));
    const url = `${asked.url()}/repository/commits/${named}/statuses?pipeline_id=${of}&per_page=${size}`;
    return new Checking(
        undefined,
        new Listing(asked.api(), url, (forge, body) => Check.statuses(forge, body)),
    );
}
