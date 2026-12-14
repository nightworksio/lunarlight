// GitLab's vulnerabilities, which GitLab lists through its GraphQL API alone, a page at a time by
// the cursor each page ends at.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { ALERT_TOOLS, Alert, type AlertState, type AlertTool, severityNamed } from './alert.ts';
import type { Sent } from './body.ts';
import { ForgeError } from './error.ts';
import type { Which } from './forge.ts';
import { data, graphqlRequest } from './graphql.ts';
import { Listed } from './listing.ts';
import {
    at,
    atAny,
    digits,
    items,
    malformed,
    maybe,
    maybeText,
    members,
    needFlag,
    needed,
    text,
} from './read.ts';
import type { Repository } from './repository.ts';

/**
 * The query of one page of a project's vulnerabilities, the newest detected first, with where each
 * was found as its scan names it.
 */
export const QUERY =
    'query($path: ID!, $first: Int!, $after: String, $state: [VulnerabilityState!], $reportType: [VulnerabilityReportType!]) { project(fullPath: $path) { vulnerabilities(first: $first, after: $after, state: $state, reportType: $reportType, sort: detected_desc) { nodes { id title state severity reportType detectedAt resolvedAt dismissedAt updatedAt webUrl primaryIdentifier { name } location { ... on VulnerabilityLocationDependencyScanning { file dependency { package { name } } } ... on VulnerabilityLocationContainerScanning { image dependency { package { name } } } ... on VulnerabilityLocationClusterImageScanning { image dependency { package { name } } } ... on VulnerabilityLocationSast { file } ... on VulnerabilityLocationSecretDetection { file } ... on VulnerabilityLocationCoverageFuzzing { file } ... on VulnerabilityLocationDast { path } } } pageInfo { hasNextPage endCursor } } } }';

/** The states of an open vulnerability: detected, and confirmed. */
const OPEN = ['DETECTED', 'CONFIRMED'];

/** What a vulnerability's global id is written after. */
const GLOBAL_ID = 'gid://gitlab/Vulnerability/';

/** The report types GitLab's vulnerabilities of each tool are of. */
const REPORT_TYPES: Readonly<Record<AlertTool, readonly string[]>> = {
    code_scanning: ['SAST', 'SARIF'],
    dependency_scanning: ['DEPENDENCY_SCANNING'],
    secret_scanning: ['SECRET_DETECTION'],
    container_scanning: [
        'CONTAINER_SCANNING',
        'CLUSTER_IMAGE_SCANNING',
        'CONTAINER_SCANNING_FOR_REGISTRY',
    ],
    dast: ['DAST'],
    fuzzing: ['COVERAGE_FUZZING', 'API_FUZZING'],
    other: ['GENERIC'],
};

/** The tool GitLab's report type `said` is of: any it does not name is another. */
function reported(said: string | undefined): AlertTool {
    if (said === undefined) {
        return 'other';
    }
    return ALERT_TOOLS.find((tool) => REPORT_TYPES[tool].includes(said)) ?? 'other';
}

/** The state GitLab names `said`. */
function stateOf(said: string): AlertState {
    if (OPEN.includes(said)) {
        return 'open';
    }
    if (said === 'RESOLVED') {
        return 'fixed';
    }
    return said === 'DISMISSED' ? 'dismissed' : 'other';
}

/**
 * The number a vulnerability's global id ends in.
 *
 * @throws {ForgeError} `malformed` where it is no vulnerability's global id
 */
function numberOf(id: string): number {
    if (!id.startsWith(GLOBAL_ID)) {
        throw malformed();
    }
    return digits(id.slice(GLOBAL_ID.length));
}

/** The text `name` of the object `node` is, where it is one and holds it. */
function inner(node: Node | undefined, name: string): string | undefined {
    return node === undefined ? undefined : maybeText(members(node, [name]), name);
}

/** What GitLab's GraphQL API writes of a vulnerability, each member read as what it should be. */
interface Written {
    readonly id: string;
    readonly title: string | undefined;
    readonly state: string;
    readonly severity: string | undefined;
    readonly reportType: string | undefined;
    readonly detected: string;
    readonly resolved: string | undefined;
    readonly dismissed: string | undefined;
    readonly updated: string | undefined;
    readonly url: string | undefined;
    readonly rule: string | undefined;
    readonly places: readonly (string | undefined)[];
    readonly package: string | undefined;
}

/** A vulnerability, as GitLab's GraphQL API describes it. */
function written(node: Node): Written {
    const found = members(node, [
        'id',
        'title',
        'state',
        'severity',
        'reportType',
        'detectedAt',
        'resolvedAt',
        'dismissedAt',
        'updatedAt',
        'webUrl',
        'primaryIdentifier',
        'location',
    ]);
    const location = maybe(found, 'location');
    const where =
        location === undefined
            ? undefined
            : members(location, ['file', 'image', 'path', 'dependency']);
    const dependency = where === undefined ? undefined : maybe(where, 'dependency');
    const held =
        dependency === undefined ? undefined : maybe(members(dependency, ['package']), 'package');
    return {
        id: text(found, 'id'),
        title: maybeText(found, 'title'),
        state: text(found, 'state'),
        severity: maybeText(found, 'severity'),
        reportType: maybeText(found, 'reportType'),
        detected: text(found, 'detectedAt'),
        resolved: maybeText(found, 'resolvedAt'),
        dismissed: maybeText(found, 'dismissedAt'),
        updated: maybeText(found, 'updatedAt'),
        url: maybeText(found, 'webUrl'),
        rule: inner(maybe(found, 'primaryIdentifier'), 'name'),
        // Where it was found, each read whether or not it is the one kept.
        places:
            where === undefined
                ? []
                : ['file', 'image', 'path'].map((name) => maybeText(where, name)),
        package: inner(held, 'name'),
    };
}

/**
 * The alert GitLab's vulnerability `read` is.
 *
 * @throws {ForgeError} `malformed` where its id is no vulnerability's, it names no web page, or a
 *   time it names is not one
 */
function vulnerability(read: Written): Alert {
    const number = numberOf(read.id);
    if (read.url === undefined) {
        throw malformed();
    }
    return Alert.of({
        tool: reported(read.reportType),
        number,
        state: stateOf(read.state),
        said: read.state,
        severity: severityNamed(read.severity),
        rule: read.rule,
        summary: read.title,
        package: read.package,
        ecosystem: undefined,
        path: read.places.find((one) => one !== undefined),
        resolution: undefined,
        url: read.url,
        created: at(read.detected),
        updated: atAny(read.updated),
        closed: atAny(read.resolved ?? read.dismissed),
    });
}

/**
 * One page of vulnerabilities as GitLab writes them, whether it says there is a next, and the
 * cursor the next begins after.
 */
interface Connection {
    readonly nodes: readonly Written[];
    readonly next: boolean;
    readonly cursor: string | undefined;
}

/**
 * The page of vulnerabilities `node`, a GraphQL answer's data, holds, where it names one. Each is
 * read as GitLab writes it, and made an alert once GitLab is known to list no error.
 */
function connection(node: Node): Connection | undefined {
    const project = maybe(members(node, ['project']), 'project');
    const listed =
        project === undefined
            ? undefined
            : maybe(members(project, ['vulnerabilities']), 'vulnerabilities');
    if (listed === undefined) {
        return undefined;
    }
    const found = members(listed, ['nodes', 'pageInfo']);
    const nodes = items(needed(found, 'nodes')).map(written);
    const info = members(needed(found, 'pageInfo'), ['hasNextPage', 'endCursor']);
    const next = needFlag(info, 'hasNextPage');
    return { nodes, next, cursor: maybeText(info, 'endCursor') };
}

/**
 * The flow that lists a GitLab project's vulnerabilities, the newest detected first, page by page
 * by the cursor each ends at, within the limits of its API: every one, or nothing where GitLab has
 * no such project, or lists no vulnerabilities of it to the token, as it does on a tier without
 * them.
 */
export class Vulnerabilities implements Flow<Listed<Alert> | undefined> {
    readonly #repository: Repository;
    readonly #path: string;
    readonly #state: Sent;
    readonly #reportType: Sent;
    #pages = 0;
    #found: Alert[] = [];

    /**
     * The listing of `repository`'s vulnerabilities `tool` raised, or any tool where it names none,
     * the open ones alone where `which` says.
     *
     * @internal
     * @throws {ForgeError} `unsupported` where `repository` is a project named by its number, as
     *   GitLab's GraphQL API names a project by its path alone
     */
    constructor(repository: Repository, tool: AlertTool | undefined, which: Which) {
        if (!repository.path().includes('/')) {
            throw new ForgeError('unsupported');
        }
        this.#repository = repository;
        this.#path = repository.path();
        this.#state = which === 'open' ? OPEN : null;
        this.#reportType = tool === undefined ? null : REPORT_TYPES[tool];
    }

    start(): HttpRequest {
        this.#pages = 0;
        this.#found = [];
        return this.#page(null);
    }

    /**
     * @throws {ForgeError} where GitLab refuses a page, answers one that is too long or not a page
     *   of vulnerabilities, or lists errors, which `declined` says; and `malformed` where it says
     *   there is a next page but names no cursor for it
     */
    answer(response: HttpResponse): Step<Listed<Alert> | undefined> {
        const page = data('gitlab', response, connection);
        if (page === undefined) {
            return { act: 'done', found: undefined };
        }
        for (const node of page.nodes) {
            this.#found.push(vulnerability(node));
        }
        if (!page.next) {
            return { act: 'done', found: this.#done(true) };
        }
        if (page.cursor === undefined) {
            throw malformed();
        }
        const limits = this.#repository.api().readWithin();
        if (this.#found.length >= limits.mostItems() || this.#pages >= limits.mostPages()) {
            return { act: 'done', found: this.#done(false) };
        }
        return { act: 'send', request: this.#page(page.cursor) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Listed<Alert> | undefined> {
        return run(this, send);
    }

    /** The request for the page after `cursor`, or the first. */
    #page(cursor: string | null): HttpRequest {
        this.#pages++;
        const api = this.#repository.api();
        return graphqlRequest(api, QUERY, {
            path: this.#path,
            first: api.readWithin().pageOn('gitlab'),
            after: cursor,
            state: this.#state,
            reportType: this.#reportType,
        });
    }

    /** What was found, whole where it is every vulnerability GitLab lists. */
    #done(whole: boolean): Listed<Alert> {
        const most = this.#repository.api().readWithin().mostItems();
        const found = this.#found;
        this.#found = [];
        return new Listed(found.slice(0, most), whole && found.length <= most);
    }
}
