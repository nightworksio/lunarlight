// A security alert raised, closed or raised again, as a webhook delivers it.

import {
    Alert,
    type AlertTool,
    type Forge,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import { vulnerabilityHooked } from '@nightworksio/lunarlight-forge/family/alerts';
import { maybeNumber, members, needed } from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { Happened, type Told, hookAt, hubRepository, hubTold } from './delivered.ts';

/**
 * What an alert event did, as GitHub's actions are read into one: raised it (`raised`: `created`);
 * closed it (`closed`: `fixed`, `dismissed`, `auto_dismissed`, `closed_by_user` and `resolved`),
 * which its {@link Alert.state} says how; raised it again (`reopened`: `reopened`,
 * `reopened_by_user`, `auto_reopened` and `reintroduced`); or anything else (`other`), such as one
 * assigned or a secret leaked in public, which the event's {@link AlertEvent.said} names, and every
 * event of GitLab's, whose hook says no more than what the alert is.
 */
export type AlertAction = 'raised' | 'closed' | 'reopened' | 'other';

/** Every alert action, in the order Rust lists them. */
export const ALERT_ACTIONS: readonly AlertAction[] = ['raised', 'closed', 'reopened', 'other'];

/** GitHub's words for the actions, each with the action it names. */
const ACTIONS: ReadonlyMap<string, AlertAction> = new Map<string, AlertAction>([
    ['created', 'raised'],
    ['fixed', 'closed'],
    ['dismissed', 'closed'],
    ['auto_dismissed', 'closed'],
    ['closed_by_user', 'closed'],
    ['resolved', 'closed'],
    ['reopened', 'reopened'],
    ['reopened_by_user', 'reopened'],
    ['auto_reopened', 'reopened'],
    ['reintroduced', 'reopened'],
]);

/** The event GitHub names a code scanning alert's by. */
const CODE = 'code_scanning_alert';

/** The event GitHub names a Dependabot alert's by. */
const DEPENDENCY = 'dependabot_alert';

/** Every event GitHub names an alert's by. */
export const ALERTS: ReadonlySet<string> = new Set([CODE, DEPENDENCY, 'secret_scanning_alert']);

/** The tool that raised the alert of the event GitHub names `name`, one of {@link ALERTS}. */
function toolOf(name: string): AlertTool {
    if (name === CODE) {
        return 'code_scanning';
    }
    return name === DEPENDENCY ? 'dependency_scanning' : 'secret_scanning';
}

/**
 * A security alert's event: GitHub's `code_scanning_alert`, `dependabot_alert` and
 * `secret_scanning_alert`, which the alert's {@link Alert.tool} tells apart, and GitLab's
 * `Vulnerability Hook`.
 *
 * What a secret scanning alert found is never read of it, whatever GitHub sends.
 */
export class AlertEvent extends Happened {
    readonly #source: RepositoryInfo | undefined;
    readonly #project: number | undefined;
    readonly #alert: Alert;

    private constructor(
        source: RepositoryInfo | undefined,
        project: number | undefined,
        told: Told,
        alert: Alert,
    ) {
        super(told);
        this.#source = source;
        this.#project = project;
        this.#alert = alert;
    }

    /**
     * The alert event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    static read(forge: Forge, name: string, node: Node): AlertEvent {
        const found = members(node);
        if (forge === 'gitlab') {
            const attributes = needed(found, 'object_attributes');
            const project = maybeNumber(members(attributes), 'project_id');
            const told = { said: '', actor: undefined };
            const alert = vulnerabilityHooked(attributes, hookAt);
            return new AlertEvent(undefined, project, told, alert);
        }
        const alert = Alert.hooked(toolOf(name), needed(found, 'alert'));
        return new AlertEvent(hubRepository(forge, found), undefined, hubTold(forge, found), alert);
    }

    /**
     * The repository it was raised in, as GitHub describes it. GitLab's hook names the project by
     * its number alone, as {@link AlertEvent.project} answers.
     */
    source(): RepositoryInfo | undefined {
        return this.#source;
    }

    /** The number of the GitLab project it was raised in, which `Api.project` names it by. */
    project(): number | undefined {
        return this.#project;
    }

    /** What it did to the alert. */
    action(): AlertAction {
        return ACTIONS.get(this.said()) ?? 'other';
    }

    /** The alert, as it is after the event. */
    alert(): Alert {
        return this.#alert;
    }
}
