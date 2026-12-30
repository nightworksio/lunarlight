// A repository's security alerts, and an organization's or a GitLab group's: GitHub's code
// scanning, Dependabot and secret scanning alerts, and GitLab's vulnerabilities, which GitLab lists
// through its GraphQL API alone and `vulnerabilities.ts` reads. Forgejo raises none.
//
// An alert is read for what it is, never for what it found: a secret scanning alert's secret is
// not read into it, so no value of one reaches the caller, its JSON or what Node's inspector
// prints, and GitHub is asked to leave it out of its answer, so it is not sent either.

import { lower } from '@nightworksio/lunarlight-shared';
import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Weighed } from './account.ts';
import type { Api } from './api.ts';
import { ForgeError } from './error.ts';
import type { Forge, Which } from './forge.ts';
import { Listing, type Weigher } from './listing.ts';
import type { Moment } from './moment.ts';
import {
    type Members,
    at,
    atAny,
    items,
    maybe,
    maybeText,
    members,
    number,
    root,
    text,
} from './read.ts';
import type { Repository } from './repository.ts';

/**
 * What raised an alert: code scanning (`code_scanning`: GitHub's, and GitLab's SAST); the
 * dependencies scanned (`dependency_scanning`: GitHub's Dependabot, and GitLab's dependency
 * scanning); secrets committed (`secret_scanning`: GitHub's secret scanning, and GitLab's secret
 * detection); container images scanned (`container_scanning`, on GitLab); a running application
 * tested (`dast`, GitLab's DAST); fuzzing (`fuzzing`, GitLab's coverage and API fuzzing); or any
 * other (`other`), such as GitLab's generic reports.
 */
export type AlertTool =
    | 'code_scanning'
    | 'dependency_scanning'
    | 'secret_scanning'
    | 'container_scanning'
    | 'dast'
    | 'fuzzing'
    | 'other';

/** Every tool, in the order Rust lists them. */
export const ALERT_TOOLS: readonly AlertTool[] = [
    'code_scanning',
    'dependency_scanning',
    'secret_scanning',
    'container_scanning',
    'dast',
    'fuzzing',
    'other',
];

/**
 * Where an alert stands, as every forge's states are read into one: open (`open`: GitHub's
 * `open`, and GitLab's detected or confirmed); fixed (`fixed`: GitHub's `fixed`, a secret scanning
 * alert resolved as revoked, and GitLab's resolved); closed without a fix (`dismissed`: dismissed,
 * by a person or by GitHub, or a secret scanning alert resolved otherwise than as revoked); or a
 * state not read here, which the forge's own word names (`other`).
 */
export type AlertState = 'open' | 'fixed' | 'dismissed' | 'other';

/** Every state, in the order Rust lists them. */
export const ALERT_STATES: readonly AlertState[] = ['open', 'fixed', 'dismissed', 'other'];

/**
 * How severe an alert is, as every forge's words are read into one: `critical`, `high`, `medium`
 * (and GitHub's `moderate` of a Dependabot alert), `low`, GitLab's informational (`info`) and
 * unknown (`unknown`), and a code scanning rule's `error`, where its alert has no security
 * severity, `warning` and `note`.
 */
export type Severity =
    'critical' | 'high' | 'medium' | 'low' | 'info' | 'unknown' | 'error' | 'warning' | 'note';

/** Every severity, in the order Rust lists them. */
export const SEVERITIES: readonly Severity[] = [
    'critical',
    'high',
    'medium',
    'low',
    'info',
    'unknown',
    'error',
    'warning',
    'note',
];

/**
 * The severity a forge names `said`, in any case, where it names one: GitHub's `moderate` is
 * medium.
 *
 * @internal
 */
export function severityNamed(said: string | undefined): Severity | undefined {
    if (said === undefined) {
        return undefined;
    }
    const named = lower(said);
    return named === 'moderate' ? 'medium' : SEVERITIES.find((severity) => severity === named);
}

/** What an alert holds. */
export interface AlertFields {
    readonly tool: AlertTool;
    readonly number: number;
    readonly state: AlertState;
    readonly said: string;
    readonly severity: Severity | undefined;
    readonly rule: string | undefined;
    readonly summary: string | undefined;
    readonly package: string | undefined;
    readonly ecosystem: string | undefined;
    readonly path: string | undefined;
    readonly resolution: string | undefined;
    readonly url: string;
    readonly repository: string | undefined;
    readonly created: Moment;
    readonly confirmed: Moment | undefined;
    readonly updated: Moment | undefined;
    readonly closed: Moment | undefined;
}

/** A security alert, as any of the forges describes it. */
export class Alert {
    readonly #of: AlertFields;

    private constructor(fields: AlertFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: AlertFields): Alert {
        return new Alert(fields);
    }

    /**
     * The alert `tool` raised, as GitHub's webhook describes it in `node`.
     *
     * @internal
     */
    static hooked(tool: AlertTool, node: Node): Alert {
        return hubAlert(tool, node, true);
    }

    /** What raised it. */
    tool(): AlertTool {
        return this.#of.tool;
    }

    /** Its number: GitHub's in the repository for its tool, and GitLab's vulnerability's id. */
    number(): number {
        return this.#of.number;
    }

    /** Where it stands. */
    state(): AlertState {
        return this.#of.state;
    }

    /** The forge's own word for where it stands, which {@link Alert.state} reads. */
    said(): string {
        return this.#of.said;
    }

    /**
     * How severe it is, where the forge says: a code scanning rule's security severity, or else its
     * severity; a Dependabot advisory's.
     */
    severity(): Severity | undefined {
        return this.#of.severity;
    }

    /**
     * What found it: a code scanning rule's id, a Dependabot advisory's GHSA id, the type of secret
     * found, or GitLab's first identifier.
     */
    rule(): string | undefined {
        return this.#of.rule;
    }

    /**
     * What it is, in a line: a code scanning rule's description, an advisory's summary, the name of
     * the type of secret, or GitLab's title.
     */
    summary(): string | undefined {
        return this.#of.summary;
    }

    /** The package it is in, where a dependency's alert names one. */
    package(): string | undefined {
        return this.#of.package;
    }

    /** The ecosystem of that package, on GitHub, such as `npm`. */
    ecosystem(): string | undefined {
        return this.#of.ecosystem;
    }

    /** Where it was found: a manifest's path, a file's, or a container's image. */
    path(): string | undefined {
        return this.#of.path;
    }

    /** Why a secret scanning alert was resolved, as GitHub writes it. */
    resolution(): string | undefined {
        return this.#of.resolution;
    }

    /** Its web page. */
    url(): string {
        return this.#of.url;
    }

    /**
     * The full path of the repository it was raised in, where the forge names it, as a listing of
     * an organization's or a GitLab group's alerts does.
     */
    repository(): string | undefined {
        return this.#of.repository;
    }

    /** When it was raised. */
    created(): Moment {
        return this.#of.created;
    }

    /** When a person confirmed it, on GitLab, where one did. */
    confirmed(): Moment | undefined {
        return this.#of.confirmed;
    }

    /** When it last changed, where the forge says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }

    /** When it was fixed, dismissed or resolved, where it was. */
    closed(): Moment | undefined {
        return this.#of.closed;
    }
}

/** The resolution of a secret scanning alert whose secret was revoked. */
const REVOKED = 'revoked';

/** The state GitHub names `said`, of an alert resolved as `resolution`. */
function githubState(said: string, resolution: string | undefined): AlertState {
    if (said === 'open') {
        return 'open';
    }
    if (said === 'fixed' || (said === 'resolved' && resolution === REVOKED)) {
        return 'fixed';
    }
    return ['dismissed', 'auto_dismissed', 'resolved'].includes(said) ? 'dismissed' : 'other';
}

/** The members of `node`, where it is written and is not `null`. */
function within(node: Node | undefined): Members | undefined {
    return node === undefined ? undefined : members(node);
}

/** The text `name` of `found`, where `found` is read and holds it. */
function textOf(found: Members | undefined, name: string): string | undefined {
    return found === undefined ? undefined : maybeText(found, name);
}

/**
 * The alert `tool` raised, as GitHub describes it for any tool: only what is read of it, so a
 * secret's value is never read. Where a webhook sent it, `hooked`, GitHub says no state of a secret
 * scanning alert, and none of a code scanning alert of another branch than the default until it is
 * closed: it is open, or `resolved` where it names when it was closed.
 */
function hubAlert(tool: AlertTool, node: Node, hooked = false): Alert {
    const found = members(node);
    const rule = within(maybe(found, 'rule'));
    const instance = within(maybe(found, 'most_recent_instance'));
    const location = within(instance === undefined ? undefined : maybe(instance, 'location'));
    const dependency = within(maybe(found, 'dependency'));
    const held = within(dependency === undefined ? undefined : maybe(dependency, 'package'));
    const advisory = within(maybe(found, 'security_advisory'));
    const linked = within(maybe(found, 'repository'));
    const read = {
        number: number(found, 'number'),
        state: hooked ? maybeText(found, 'state') : text(found, 'state'),
        url: text(found, 'html_url'),
        created: text(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        // Each time an alert was closed at, each read whether or not it is the one kept.
        closings: ['fixed_at', 'dismissed_at', 'auto_dismissed_at', 'resolved_at'].map((name) =>
            maybeText(found, name),
        ),
        resolution: maybeText(found, 'resolution'),
        ruleId: textOf(rule, 'id'),
        ruleSeverities: [textOf(rule, 'security_severity_level'), textOf(rule, 'severity')],
        ruleDescription: textOf(rule, 'description'),
        located: textOf(location, 'path'),
        manifest: textOf(dependency, 'manifest_path'),
        package: textOf(held, 'name'),
        ecosystem: textOf(held, 'ecosystem'),
        ghsa: textOf(advisory, 'ghsa_id'),
        advised: textOf(advisory, 'summary'),
        advisedSeverity: textOf(advisory, 'severity'),
        secretType: maybeText(found, 'secret_type'),
        secretName: maybeText(found, 'secret_type_display_name'),
        repository: textOf(linked, 'full_name'),
    };
    // The first of the times it was closed at that it is written with.
    const closed = read.closings.find((one) => one !== undefined);
    const said = read.state ?? (closed === undefined ? 'open' : 'resolved');
    let named: readonly [string | undefined, string | undefined, string | undefined];
    if (tool === 'code_scanning') {
        const severity = read.ruleSeverities.find((one) => one !== undefined);
        named = [read.ruleId, severity, read.ruleDescription];
    } else if (tool === 'dependency_scanning') {
        named = [read.ghsa, read.advisedSeverity, read.advised];
    } else {
        named = [read.secretType, undefined, read.secretName];
    }
    const [ruled, severity, summary] = named;
    return Alert.of({
        tool,
        number: read.number,
        state: githubState(said, read.resolution),
        said,
        severity: severityNamed(severity),
        rule: ruled,
        summary,
        package: read.package,
        ecosystem: read.ecosystem,
        path: read.manifest ?? read.located,
        resolution: read.resolution,
        url: read.url,
        repository: read.repository,
        created: at(read.created),
        confirmed: undefined,
        updated: atAny(read.updated),
        closed: atAny(closed),
    });
}

/** Where GitHub lists the alerts of each tool it raises them with, below a repository or an organization. */
const GITHUB_ALERTS: ReadonlyMap<AlertTool, string> = new Map<AlertTool, string>([
    ['code_scanning', '/code-scanning/alerts'],
    ['dependency_scanning', '/dependabot/alerts'],
    ['secret_scanning', '/secret-scanning/alerts'],
]);

/**
 * An alert as a poll weighs it: by its number, and by when it last changed, or else when it was
 * raised.
 *
 * @internal
 */
export function alertWeighed(alert: Alert): Weighed<Alert> {
    const at = alert.updated() ?? alert.created();
    return [new Stamped(String(alert.number()), at.epochNanoseconds), alert];
}

/**
 * How GitHub lists the alerts raised by `tool` below `below`, a repository's or an organization's
 * URL on GitHub's API `api`, the open ones alone where `which` says: the first page asked, and the
 * weigher of each page, which `Listing.weighing` lists them by, with {@link GITHUB_BY_CHANGE}. A
 * secret scanning alert's secret is asked to be left out of the answer, as `hide_secret` asks.
 *
 * @internal
 * @throws {ForgeError} `unsupported` for every tool, as GitHub lists one at a time, or a tool
 *   GitHub has not
 */
export function githubAlertsAt(
    api: Api,
    below: string,
    tool: AlertTool | undefined,
    which: Which,
): readonly [string, Weigher<Alert>] {
    const listed = tool === undefined ? undefined : GITHUB_ALERTS.get(tool);
    if (tool === undefined || listed === undefined) {
        throw new ForgeError('unsupported');
    }
    const size = String(api.readWithin().pageOn('github'));
    const open = which === 'open' ? '&state=open' : '';
    const hidden = tool === 'secret_scanning' ? '&hide_secret=true' : '';
    const weigh = (_: Forge, body: string): readonly Weighed<Alert>[] =>
        items(root(body)).map((node) => alertWeighed(hubAlert(tool, node)));
    return [`${below}${listed}?per_page=${size}${open}${hidden}`, weigh];
}

/**
 * What a poll asks GitHub's alerts by: when each last changed, newest first, as GitHub lists them
 * by when each was raised unless it is asked so.
 *
 * @internal
 */
export const GITHUB_BY_CHANGE = 'sort=updated&direction=desc';

/**
 * The flow that lists `repository`'s alerts raised by `tool`, the open ones alone where `which`
 * says, where GitHub raises them, as {@link githubAlertsAt} asks for them: GitLab's are its
 * vulnerabilities.
 *
 * @internal
 * @throws {ForgeError} `unsupported` on Forgejo, which raises none, and for every tool or a tool
 *   GitHub has not
 */
export function githubAlerts(
    repository: Repository,
    tool: AlertTool | undefined,
    which: Which,
): Listing<Alert> {
    if (repository.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
    const api = repository.api();
    const [first, weigh] = githubAlertsAt(api, repository.url(), tool, which);
    return Listing.weighing(api, first, weigh, undefined, GITHUB_BY_CHANGE);
}
