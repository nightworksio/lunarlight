// A forge's CI run read from a webhook delivery's body into one model, whichever forge sent it: a
// GitHub Actions workflow run, a GitLab pipeline or a Forgejo Actions run, as the Rust crate's
// `event::run` module reads them.

import {
    Account,
    Check,
    type CheckState,
    type Forge,
    type Moment,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import {
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { hubRepository, labProject, latest } from './delivered.ts';

/** The event GitHub and Gitea name a workflow run's by, whose payload is GitHub's shape. */
export const WORKFLOW_RUN = 'workflow_run';

/** What a run holds. */
interface RunFields {
    readonly source: RepositoryInfo;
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
    readonly changed: Moment | undefined;
    readonly stopped: Moment | undefined;
    readonly actor: Account | undefined;
}

/**
 * The time `said` names, of a run that stands as `state`: nothing while it is pending, as it has
 * not stopped.
 */
function stoppedAt(state: CheckState, said: string | undefined): Moment | undefined {
    const at = latest(said);
    return state === 'pending' ? undefined : at;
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
            const found = members(node);
            const pipeline = members(needed(found, 'object_attributes'));
            const status = text(pipeline, 'status');
            const fields = {
                id: number(pipeline, 'id'),
                number: maybeNumber(pipeline, 'iid'),
                workflow: maybeText(pipeline, 'name'),
                reference: maybeText(pipeline, 'ref'),
                sha: maybeText(pipeline, 'sha'),
                event: maybeText(pipeline, 'source'),
                url: maybeText(pipeline, 'url'),
                actor: Account.maybe('gitlab', maybe(found, 'user')),
            };
            const times = [maybeText(pipeline, 'finished_at'), maybeText(pipeline, 'created_at')];
            const state = Check.stateOfStatus('gitlab', status);
            return new WorkflowRun({
                ...fields,
                source: labProject(found),
                attempt: undefined,
                state,
                said: status,
                title: undefined,
                changed: latest(...times),
                stopped: stoppedAt(state, times[0]),
            });
        }
        // Forgejo names its own run's event by the run's status; GitHub's and Gitea's are named
        // `workflow_run`, and written as GitHub writes one.
        if (name !== WORKFLOW_RUN) {
            const run = members(needed(members(node), 'run'));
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
                actor: Account.maybe('forgejo', maybe(run, 'trigger_user')),
            };
            const updated = maybeText(run, 'updated');
            const stopped = maybeText(run, 'stopped');
            const state = Check.stateOfRan('forgejo', fields.said);
            return new WorkflowRun({
                ...fields,
                source: hubRepository('forgejo', run),
                attempt: undefined,
                state,
                changed: latest(updated),
                stopped: stoppedAt(state, stopped),
            });
        }
        const found = members(node);
        const run = members(needed(found, 'workflow_run'));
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
        const times = ['updated_at', 'completed_at', 'started_at', 'created_at'].map((name) =>
            maybeText(run, name),
        );
        // Who started the attempt, as GitHub names them, and Gitea; or who started the run.
        const [attempt, trigger, actor] = ['triggering_actor', 'trigger_actor', 'actor'].map(
            (name) => Account.maybe(forge, maybe(run, name)),
        );
        const workflow = maybe(found, 'workflow');
        const named = workflow === undefined ? undefined : maybeText(members(workflow), 'name');
        const source = hubRepository(forge, found);
        const state = Check.stateOfRun(fields.status, fields.conclusion);
        return new WorkflowRun({
            source,
            id: fields.id,
            number: fields.number,
            attempt: fields.attempt,
            workflow: fields.name ?? named,
            event: fields.event,
            reference: fields.reference,
            sha: fields.sha,
            state,
            said: fields.conclusion ?? fields.status,
            url: fields.url,
            title: fields.title,
            changed: latest(...times),
            stopped: stoppedAt(state, times[1]),
            actor: attempt ?? trigger ?? actor,
        });
    }

    /** The full path of the repository it ran in. */
    repository(): string {
        return this.#of.source.path;
    }

    /**
     * The repository it ran in, as the delivery describes it: its id, its page, who may see it and
     * the rest a caller routes or filters by, each where the forge says.
     */
    source(): RepositoryInfo {
        return this.#of.source;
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

    /**
     * When it came to stand where it does, where the forge says: when GitHub and Forgejo last
     * changed it, and when GitLab's pipeline and Gitea's run ended, or before that began or was made.
     */
    changed(): Moment | undefined {
        return this.#of.changed;
    }

    /**
     * When it stopped, once it is not pending, where the forge says: a GitLab pipeline's
     * `finished_at`, a Forgejo run's `stopped` and a Gitea run's `completed_at`. GitHub names no
     * such time. A time written of a run that has not stopped is not read.
     */
    stopped(): Moment | undefined {
        return this.#of.stopped;
    }

    /**
     * Who started it, where the forge names them: on GitHub who started this attempt, who may not be
     * who started the first.
     */
    actor(): Account | undefined {
        return this.#of.actor;
    }
}
