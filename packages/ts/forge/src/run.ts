// A forge's CI run read from a webhook delivery's body into one model, whichever forge sent it: a
// GitHub Actions workflow run, a GitLab pipeline or a Forgejo Actions run, as the Rust crate's
// `event::run` module reads them.

import type { Node } from '@nightworksio/lunarlight-json';

import { type CheckState, runState, statusState } from './check.ts';
import type { Forge } from './forge.ts';
import {
    hubRepository,
    labProject,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    text,
} from './read.ts';

/** The event GitHub and Gitea name a workflow run's by, whose payload is GitHub's shape. */
export const WORKFLOW_RUN = 'workflow_run';

/** What a run holds. */
interface RunFields {
    readonly repository: string;
    readonly id: number;
    readonly number: number | undefined;
    readonly attempt: number | undefined;
    readonly workflow: string | undefined;
    readonly event: string | undefined;
    readonly reference: string | undefined;
    readonly sha: string | undefined;
    readonly state: CheckState;
    readonly said: string;
    readonly url: string | undefined;
    readonly title: string | undefined;
}

/** What GitHub and Gitea write of a workflow run that is read. */
const HUB_RUN = [
    'id',
    'name',
    'run_number',
    'run_attempt',
    'event',
    'status',
    'conclusion',
    'head_branch',
    'head_sha',
    'html_url',
    'display_title',
];

/** What GitLab's hook writes of a pipeline that is read. */
const PIPELINE = ['id', 'iid', 'name', 'ref', 'sha', 'status', 'source', 'url'];

/** What Forgejo writes of a run that is read. */
const FORGEJO_RUN = [
    'id',
    'index_in_repo',
    'workflow_id',
    'title',
    'status',
    'event',
    'prettyref',
    'commit_sha',
    'html_url',
    'repository',
];

/** Where a Forgejo run whose status is `status` stands. */
function forgejoState(status: string): CheckState {
    if (status === 'success' || status === 'skipped') {
        return 'passed';
    }
    return status === 'failure' || status === 'cancelled' ? 'failed' : 'pending';
}

/** A CI run, as any of the forges describes it: a GitHub Actions workflow run, a GitLab pipeline, a Forgejo Actions run. */
export class WorkflowRun {
    readonly #of: RunFields;

    private constructor(fields: RunFields) {
        this.#of = fields;
    }

    /**
     * The run event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    static read(forge: Forge, name: string, node: Node): WorkflowRun {
        if (forge === 'gitlab') {
            const found = members(node, ['object_attributes', 'project']);
            const pipeline = members(needed(found, 'object_attributes'), PIPELINE);
            const status = text(pipeline, 'status');
            const fields = {
                id: number(pipeline, 'id'),
                number: maybeNumber(pipeline, 'iid'),
                workflow: maybeText(pipeline, 'name'),
                reference: maybeText(pipeline, 'ref'),
                sha: maybeText(pipeline, 'sha'),
                event: maybeText(pipeline, 'source'),
                url: maybeText(pipeline, 'url'),
            };
            return new WorkflowRun({
                ...fields,
                repository: labProject(found),
                attempt: undefined,
                state: statusState('gitlab', status, false),
                said: status,
                title: undefined,
            });
        }
        if (forge === 'forgejo' && name !== WORKFLOW_RUN) {
            const run = members(needed(members(node, ['run']), 'run'), FORGEJO_RUN);
            const fields = {
                id: number(run, 'id'),
                number: maybeNumber(run, 'index_in_repo'),
                workflow: maybeText(run, 'workflow_id'),
                title: maybeText(run, 'title'),
                said: text(run, 'status'),
                event: maybeText(run, 'event'),
                reference: maybeText(run, 'prettyref'),
                sha: maybeText(run, 'commit_sha'),
                url: maybeText(run, 'html_url'),
            };
            return new WorkflowRun({
                ...fields,
                repository: hubRepository(run),
                attempt: undefined,
                state: forgejoState(fields.said),
            });
        }
        const found = members(node, ['workflow_run', 'workflow', 'repository']);
        const run = members(needed(found, 'workflow_run'), HUB_RUN);
        const fields = {
            id: number(run, 'id'),
            name: maybeText(run, 'name'),
            number: maybeNumber(run, 'run_number'),
            attempt: maybeNumber(run, 'run_attempt'),
            event: maybeText(run, 'event'),
            status: text(run, 'status'),
            conclusion: maybeText(run, 'conclusion'),
            reference: maybeText(run, 'head_branch'),
            sha: maybeText(run, 'head_sha'),
            url: maybeText(run, 'html_url'),
            title: maybeText(run, 'display_title'),
        };
        const workflow = maybe(found, 'workflow');
        const named =
            workflow === undefined ? undefined : maybeText(members(workflow, ['name']), 'name');
        const repository = hubRepository(found);
        return new WorkflowRun({
            repository,
            id: fields.id,
            number: fields.number,
            attempt: fields.attempt,
            workflow: fields.name ?? named,
            event: fields.event,
            reference: fields.reference,
            sha: fields.sha,
            state: runState(fields.status, fields.conclusion),
            said: fields.conclusion ?? fields.status,
            url: fields.url,
            title: fields.title,
        });
    }

    /** The full path of the repository it ran in. */
    repository(): string {
        return this.#of.repository;
    }

    /** Its id on the forge. */
    id(): number {
        return this.#of.id;
    }

    /** Its number in the repository, where the forge counts them: GitHub's `run_number`, GitLab's `iid`, Forgejo's `index_in_repo`. */
    number(): number | undefined {
        return this.#of.number;
    }

    /** Which attempt it is, on GitHub, which runs one again under the same id. */
    attempt(): number | undefined {
        return this.#of.attempt;
    }

    /** The workflow it ran, where the forge names it: GitHub's name of it, a GitLab pipeline's name, Forgejo's file of it. */
    workflow(): string | undefined {
        return this.#of.workflow;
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

    /** Where it stands, read as a check's state is: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /**
     * The forge's own word for where it stands, which {@link WorkflowRun.state} reads: GitHub's
     * conclusion, or its status before it has one; a pipeline's or a Forgejo run's status.
     */
    said(): string {
        return this.#of.said;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** Its title, where the forge gives one: GitHub's `display_title`, Forgejo's `title`. */
    title(): string | undefined {
        return this.#of.title;
    }
}
