// GitLab's vulnerabilities, of a project or of every project of a group, which GitLab lists through
// its GraphQL API alone, a page at a time by the cursor each page ends at.

import { upper } from '@nightworksio/lunarlight-shared';
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import {
    ALERT_TOOLS,
    Alert,
    type AlertState,
    type AlertTool,
    alertWeighed,
    severityNamed,
} from './alert.ts';
import { ForgeError } from './error.ts';
import type { Forge, Which } from './forge.ts';
import { type Connection, connectionIn, found, globalNumber, graphedOf } from './graphql.ts';
import { type Graph, type Graphed, Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import {
    type Members,
    at,
    atAny,
    digits,
    listed,
    malformed,
    maybe,
    maybeText,
    members,
    text,
} from './read.ts';
import type { Api } from './api.ts';
import type { Owner } from './owner.ts';
import type { Repository } from './repository.ts';

/**
 * The query of one page of the vulnerabilities of what `holder` is, GitLab's `project` or `group`,
 * the newest detected first, with where each was found as its scan names it, and the fields `named`
 * adds.
 */
function query(holder: string, named: string): string {
    return `query($path: ID!, $first: Int!, $after: String, $state: [VulnerabilityState!], $reportType: [VulnerabilityReportType!]) { ${holder}(fullPath: $path) { vulnerabilities(first: $first, after: $after, state: $state, reportType: $reportType, sort: detected_desc) { nodes { id title state severity reportType detectedAt confirmedAt resolvedAt dismissedAt updatedAt webUrl ${named}primaryIdentifier { name } location { ... on VulnerabilityLocationDependencyScanning { file dependency { package { name } } } ... on VulnerabilityLocationContainerScanning { image dependency { package { name } } } ... on VulnerabilityLocationClusterImageScanning { image dependency { package { name } } } ... on VulnerabilityLocationSast { file } ... on VulnerabilityLocationSecretDetection { file } ... on VulnerabilityLocationCoverageFuzzing { file } ... on VulnerabilityLocationDast { path } } } pageInfo { hasNextPage endCursor } } } }`;
}

/** The query of one page of a project's vulnerabilities. */
export const QUERY: string = query('project', '');

/**
 * The query of one page of the vulnerabilities of every project of a group, each with the full path
 * of its project.
 */
export const GROUP_QUERY: string = query('group', 'project { fullPath } ');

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

/** The state GitLab names `said`, as its GraphQL API writes one, in capitals. */
function stateOf(said: string): AlertState {
    if (OPEN.includes(said)) {
        return 'open';
    }
    if (said === 'RESOLVED') {
        return 'fixed';
    }
    return said === 'DISMISSED' ? 'dismissed' : 'other';
}

/** The text `name` of the object `node` is, where it is one and holds it. */
function inner(node: Node | undefined, name: string): string | undefined {
    return node === undefined ? undefined : maybeText(members(node), name);
}

/** Where a vulnerability was found, each place read whether or not it is kept, and the package it is in. */
function placeOf(found: Members): readonly [string | undefined, string | undefined] {
    const location = maybe(found, 'location');
    if (location === undefined) {
        return [undefined, undefined];
    }
    const where = members(location);
    const dependency = maybe(where, 'dependency');
    const held = dependency === undefined ? undefined : maybe(members(dependency), 'package');
    const places = ['file', 'image', 'path'].map((name) => maybeText(where, name));
    return [places.find((one) => one !== undefined), inner(held, 'name')];
}

/**
 * The alert GitLab's webhook describes in `node`, each time it names read by `time`, and its id at
 * the end of its page's URL, where alone the webhook says it.
 *
 * @internal
 * @throws {ForgeError} `malformed` where it is none, or its URL ends with no id
 */
export function vulnerabilityHooked(node: Node, time: (written: string) => Moment): Alert {
    const found = members(node);
    const state = text(found, 'state');
    const [path, held] = placeOf(found);
    const [first] = listed(found, 'identifiers').map((one) => maybeText(members(one), 'name'));
    const read = {
        url: text(found, 'url'),
        title: maybeText(found, 'title'),
        severity: maybeText(found, 'severity'),
        reportType: maybeText(found, 'report_type'),
        created: text(found, 'created_at'),
        confirmed: maybeText(found, 'confirmed_at'),
        resolved: maybeText(found, 'resolved_at'),
        dismissed: maybeText(found, 'dismissed_at'),
        updated: maybeText(found, 'updated_at'),
    };
    const any = (written: string | undefined): Moment | undefined =>
        written === undefined ? undefined : time(written);
    return Alert.of({
        // The webhook writes a type and a state in lower case.
        tool: reported(read.reportType === undefined ? undefined : upper(read.reportType)),
        number: digits(read.url.slice(read.url.lastIndexOf('/') + 1)),
        state: stateOf(upper(state)),
        said: state,
        severity: severityNamed(read.severity),
        rule: first,
        summary: read.title,
        package: held,
        ecosystem: undefined,
        path,
        resolution: undefined,
        url: read.url,
        repository: undefined,
        created: time(read.created),
        confirmed: any(read.confirmed),
        updated: any(read.updated),
        closed: any(read.resolved ?? read.dismissed),
    });
}

/** What GitLab's GraphQL API writes of a vulnerability, each member read as what it should be. */
interface Written {
    readonly id: string;
    readonly title: string | undefined;
    readonly state: string;
    readonly severity: string | undefined;
    readonly reportType: string | undefined;
    readonly detected: string;
    readonly confirmed: string | undefined;
    readonly resolved: string | undefined;
    readonly dismissed: string | undefined;
    readonly updated: string | undefined;
    readonly url: string | undefined;
    readonly rule: string | undefined;
    readonly path: string | undefined;
    readonly package: string | undefined;
    readonly project: string | undefined;
}

/** A vulnerability, as GitLab's GraphQL API describes it. */
function written(node: Node): Written {
    const found = members(node);
    const [path, held] = placeOf(found);
    return {
        id: text(found, 'id'),
        title: maybeText(found, 'title'),
        state: text(found, 'state'),
        severity: maybeText(found, 'severity'),
        reportType: maybeText(found, 'reportType'),
        detected: text(found, 'detectedAt'),
        confirmed: maybeText(found, 'confirmedAt'),
        resolved: maybeText(found, 'resolvedAt'),
        dismissed: maybeText(found, 'dismissedAt'),
        updated: maybeText(found, 'updatedAt'),
        url: maybeText(found, 'webUrl'),
        rule: inner(maybe(found, 'primaryIdentifier'), 'name'),
        path,
        package: held,
        project: inner(maybe(found, 'project'), 'fullPath'),
    };
}

/**
 * The alert GitLab's vulnerability `read` is.
 *
 * @throws {ForgeError} `malformed` where its id is no vulnerability's, it names no web page, or a
 *   time it names is not one
 */
function vulnerability(read: Written): Alert {
    const number = globalNumber(read.id, GLOBAL_ID);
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
        path: read.path,
        resolution: undefined,
        url: read.url,
        repository: read.project,
        created: at(read.detected),
        confirmed: atAny(read.confirmed),
        updated: atAny(read.updated),
        closed: atAny(read.resolved ?? read.dismissed),
    });
}

/**
 * The page of vulnerabilities `node`, a GraphQL answer's data, holds, where it names one. Each is
 * read as GitLab writes it, and made an alert once GitLab is known to list no error.
 */
function connection(node: Node): Connection<Written> | undefined {
    const data = members(node);
    const holder = maybe(data, 'project') ?? maybe(data, 'group');
    const listed = holder === undefined ? undefined : maybe(members(holder), 'vulnerabilities');
    return listed === undefined ? undefined : connectionIn(listed, written);
}

/**
 * One page of a project's or a group's vulnerabilities, each weighed as a poll does, and the cursor the next
 * begins after: nothing where GitLab has no such project, or lists no vulnerabilities of it to the
 * token, as it does on a tier without them.
 *
 * @throws {ForgeError} where GitLab refuses the page, answers one that is too long or not a page of
 *   vulnerabilities, or lists errors other than that the project is not there, which `declined`
 *   says, or `rate_limited` where they are the rate limit's; and `malformed` where it says there is a next page but names no cursor for it
 */
function page(forge: Forge, response: HttpResponse): Graphed<Alert> | undefined {
    const read = found(forge, response, connection);
    return read === undefined
        ? undefined
        : graphedOf(read, (node) => alertWeighed(vulnerability(node)));
}

/**
 * What GitLab's GraphQL API is asked by `asking` of what is at the full path `path` on `api`, and
 * how each page is read: the vulnerabilities `tool` raised, or any tool where it names none, the
 * open ones alone where `which` says, the newest detected first, page by page by the cursor each
 * ends at.
 */
function graphOf(
    api: Api,
    asking: string,
    path: string,
    tool: AlertTool | undefined,
    which: Which,
): Graph<Alert> {
    return {
        query: asking,
        variables: {
            path,
            first: api.readWithin().pageOn('gitlab'),
            after: null,
            state: which === 'open' ? OPEN : null,
            reportType: tool === undefined ? null : REPORT_TYPES[tool],
        },
        read: page,
        polled: true,
    };
}

/**
 * The listing of `repository`'s vulnerabilities `tool` raised, or any tool where it names none, the
 * open ones alone where `which` says, the newest detected first, page by page by the cursor each
 * ends at.
 *
 * @internal
 * @throws {ForgeError} `unsupported` where `repository` is a project named by its number, as
 *   GitLab's GraphQL API names a project by its path alone
 */
export function vulnerabilities(
    repository: Repository,
    tool: AlertTool | undefined,
    which: Which,
): Listing<Alert> {
    if (!repository.path().includes('/')) {
        throw new ForgeError('unsupported');
    }
    const api = repository.api();
    return Listing.graphed(api, graphOf(api, QUERY, repository.path(), tool, which));
}

/**
 * What GitLab's GraphQL API is asked of the vulnerabilities `tool` raised, or any tool where it
 * names none, in every project of the GitLab group `group`, however deep, each with the project it
 * is in, and how each page is read: the graph `Listing.graphed` lists them by.
 *
 * @internal
 */
export function groupVulnerabilityGraph(
    group: Owner,
    tool: AlertTool | undefined,
    which: Which,
): Graph<Alert> {
    return graphOf(group.api(), GROUP_QUERY, group.login(), tool, which);
}
