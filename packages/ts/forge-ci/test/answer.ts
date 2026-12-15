// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/ci.rs`.

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import { answerWith } from '../../forge/test/answer.ts';
import { account, time } from '../../forge/test/item.ts';
import type { Answer } from '../../tools/vectors.ts';
import {
    type Check,
    type Commit,
    type Flow,
    type Listed,
    type Repository,
    type Required,
    Validators,
} from '@nightworksio/lunarlight-forge';
import {
    ChangedFile,
    CheckSuite,
    CheckValidators,
    CommitStatus,
    Compared,
    Job,
    JobQuery,
    Run,
    type Rechecked,
    RunQuery,
    changedFiles,
    checksRelisted,
    checkSuites,
    compare,
    job,
    jobs,
    pipelineChecks,
    rerun,
    rerunFailed,
    rerunJob,
    run,
    runs,
    statuses,
    tasks,
} from '../src/index.ts';
import { ci } from './family.ts';

/** The places a refusal names beside its kind, as the core's runner names them. */
export { places } from '../../forge/test/answer.ts';

/** What a flow of this package found, written as its case writes it. */
class Written {
    readonly json: unknown;

    constructor(json: unknown) {
        this.json = json;
    }
}

/** `flow`, what it finds written by `write` once it finds it. */
function writtenAs<F>(flow: Flow<F>, write: (found: F) => unknown): Flow<unknown> {
    return {
        start: () => flow.start(),
        answer: (response) => {
            const step = flow.answer(response);
            if (step.act === 'send') {
                return step;
            }
            return { act: 'done', found: new Written(write(step.found)) };
        },
    };
}

/** A check as `pipeline_checks` writes one: as `checks` writes it, with its id beside. */
function identified(check: Check): unknown {
    return {
        name: check.name(),
        kind: check.kind(),
        state: check.state(),
        said: check.said(),
        url: check.url() ?? null,
        description: check.description() ?? null,
        allowed_to_fail: check.allowedToFail(),
        id: check.id() ?? null,
    };
}

/** The checks a listing found, as a listing of checks with their ids is written. */
function checked(found: Listed<Check> | undefined): unknown {
    return found === undefined
        ? null
        : { found: found.items().map(identified), whole: found.whole() };
}

/** The validators of each page, as a case writes them. */
function validatorsOf(value: unknown): Validators[] {
    return list(value).map((page) => {
        const { etag, last_modified: modified } = fields(page, ['etag', 'last_modified']);
        return new Validators(
            etag === null ? undefined : text(etag),
            modified === null ? undefined : text(modified),
        );
    });
}

/** The validators of each page, as a case writes them. */
function pagesOf(pages: readonly Validators[]): unknown[] {
    return pages.map((page) => ({
        etag: page.etag ?? null,
        last_modified: page.lastModified ?? null,
    }));
}

/** What a commit's checks asked again found, as `checks_relisted` writes it. */
function rechecked(found: Rechecked | undefined): unknown {
    if (found === undefined || found === 'unchanged') {
        return found ?? null;
    }
    return {
        found: found.listed.items().map(identified),
        whole: found.listed.whole(),
        runs: pagesOf(found.validators.runs()),
        statuses: pagesOf(found.validators.statuses()),
    };
}

/** What a branch requires, as `required` writes it. */
function required(found: Required | undefined): unknown {
    return found === undefined
        ? null
        : {
              checks: found.checks(),
              pipeline: found.pipeline(),
              head: found.head() ?? null,
              protected: found.protected(),
              merge_queue: found.mergeQueue(),
              merge_queue_method: found.mergeQueueMethod() ?? null,
          };
}

/** Whether a commit was verified, as `verified` writes it. */
function verified(found: Commit | undefined): unknown {
    return found === undefined ? null : { sha: found.sha(), verified: found.verified() ?? null };
}

/** The runs `value` asks for. */
function runQuery(value: unknown): RunQuery {
    const asked = fields(value, ['status', 'event', 'branch', 'head_sha']);
    const named = (name: string) => (asked[name] === undefined ? undefined : text(asked[name]));
    let query = new RunQuery();
    const status = named('status');
    const event = named('event');
    const branch = named('branch');
    const sha = named('head_sha');
    query = status === undefined ? query : query.status(status);
    query = event === undefined ? query : query.event(event);
    query = branch === undefined ? query : query.branch(branch);
    return sha === undefined ? query : query.headSha(sha);
}

/** The jobs `asked` asks for, of its run. */
function jobsOf(repository: Repository, asked: Fields): Flow<unknown> {
    let query = new JobQuery();
    query = asked['failed'] === true ? query.failed() : query;
    query = asked['retried'] === true ? query.retried() : query;
    return jobs(repository, number(asked['run']), query);
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'runs':
            return runs(asked, runQuery(value));
        case 'tasks':
            fields(value, []);
            return tasks(asked);
        case 'run':
            return run(asked, number(value));
        case 'jobs':
            return jobsOf(asked, fields(value, ['run', 'failed', 'retried']));
        case 'job':
            return job(asked, number(value));
        case 'check_suites':
            return checkSuites(asked, text(value));
        case 'statuses':
            return statuses(asked, text(value));
        case 'pipeline_checks': {
            const { sha, pipeline } = fields(value, ['sha', 'pipeline']);
            return writtenAs(pipelineChecks(asked, text(sha), number(pipeline)), checked);
        }
        case 'checks_relisted': {
            const held = fields(value, ['sha', 'runs', 'statuses']);
            const validators = new CheckValidators(
                validatorsOf(held['runs']),
                validatorsOf(held['statuses']),
            );
            return writtenAs(
                checksRelisted(asked.checks(text(held['sha'])), validators),
                rechecked,
            );
        }
        case 'verified':
            return writtenAs(asked.commit(text(value)), verified);
        case 'required':
            return writtenAs(asked.requiredChecks(text(value)), required);
        case 'compare': {
            const { base, head } = fields(value, ['base', 'head']);
            return compare(asked, text(base), text(head));
        }
        case 'changed_files':
            return changedFiles(asked, number(value));
        case 'rerun':
            return rerun(asked, number(value));
        case 'rerun_failed':
            return rerunFailed(asked, number(value));
        case 'rerun_job':
            return rerunJob(asked, number(value));
        default:
            throw new TypeError(`no call of this family is named ${name}`);
    }
}

/** What this package found, as its case writes it, or nothing where it is none of its own. */
function written(found: unknown): unknown {
    if (found instanceof Written) {
        return found.json;
    }
    if (found instanceof Run) {
        return {
            id: found.id(),
            number: found.number() ?? null,
            attempt: found.attempt() ?? null,
            workflow: found.workflow() ?? null,
            title: found.title() ?? null,
            event: found.event() ?? null,
            reference: found.reference() ?? null,
            sha: found.sha() ?? null,
            state: found.state(),
            said: found.said(),
            actor: account(found.actor()),
            url: found.url() ?? null,
            created: time(found.created()),
            updated: time(found.updated()),
            stopped: time(found.stopped()),
        };
    }
    if (found instanceof Job) {
        return {
            id: found.id(),
            name: found.name(),
            state: found.state(),
            said: found.said(),
            run: found.run() ?? null,
            sha: found.sha() ?? null,
            attempt: found.attempt() ?? null,
            allowed_to_fail: found.allowedToFail(),
            retried: found.retried(),
            url: found.url() ?? null,
        };
    }
    if (found instanceof CheckSuite) {
        return {
            id: found.id(),
            app: found.app() ?? null,
            app_name: found.appName() ?? null,
            reference: found.reference() ?? null,
            sha: found.sha(),
            state: found.state(),
            said: found.said(),
            created: time(found.created()),
            updated: time(found.updated()),
        };
    }
    if (found instanceof CommitStatus) {
        return {
            id: found.id(),
            context: found.context(),
            state: found.state(),
            said: found.said(),
            description: found.description() ?? null,
            url: found.url() ?? null,
            sha: found.sha() ?? null,
            creator: account(found.creator()),
            allowed_to_fail: found.allowedToFail(),
            created: time(found.created()),
            updated: time(found.updated()),
        };
    }
    if (found instanceof Compared) {
        return {
            ahead: found.ahead(),
            behind: found.behind() ?? null,
            status: found.status() ?? null,
        };
    }
    if (found instanceof ChangedFile) {
        return {
            path: found.path(),
            previous: found.previous() ?? null,
            status: found.status(),
            said: found.said(),
        };
    }
    return undefined;
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({ calls: ci.calls, flow, written });
