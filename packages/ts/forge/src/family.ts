/**
 * Every building block of the forge's calls at once, for the packages of the forge's families of
 * calls: what its entries `./family/read`, `./family/answer`, `./family/ask`, `./family/listing`,
 * `./family/graphql`, `./family/files` and `./family/alerts` hold, each of which a family imports
 * alone for what it needs, and the flows a family makes of them. It is no entry for an
 * application: what it holds may change with the core.
 */

import { type Alert, type AlertTool, GITHUB_BY_CHANGE, githubAlertsAt } from './alert.ts';
import type { Api } from './api.ts';
import { ReadFile } from './files.ts';
import { Acting } from './flow.ts';
import type { Which } from './forge.ts';
import { Listing } from './listing.ts';
import type { Owner } from './owner.ts';
import type { Repository } from './repository.ts';
import { Entry } from './tree.ts';
import { groupVulnerabilityGraph } from './vulnerabilities.ts';

export * from './family/alerts.ts';
export * from './family/answer.ts';
export * from './family/ask.ts';
export * from './family/files.ts';
export * from './family/graphql.ts';
export * from './family/listing.ts';
export * from './family/read.ts';

/** The flow that posts to `tail` below `below`, with no body, as a rerun is asked for. */
export function act(below: Repository | Owner, tail: string): Acting {
    return new Acting(below.forge(), below.api().request('POST', below.url() + tail));
}

/** The flow that reads the file at `path` of `repository` at `reference`, as `ReadFile.at` does. */
export function fileAt(repository: Repository, path: string, reference?: string): ReadFile {
    return ReadFile.at(repository, path, reference);
}

/** The listing of the entries below `path` of `repository`, as `Entry.listing` lists them. */
export function entries(
    repository: Repository,
    reference: string,
    path: string | undefined,
    deep: boolean,
): Listing<Entry> {
    return Entry.listing(repository, reference, path, deep);
}

/** The listing of the alerts raised by `tool` below `below`, as `githubAlertsAt` asks for them. */
export function githubAlertsBelow(
    api: Api,
    below: string,
    tool: AlertTool | undefined,
    which: Which,
): Listing<Alert> {
    const [first, weigh] = githubAlertsAt(api, below, tool, which);
    return Listing.weighing(api, first, weigh, undefined, GITHUB_BY_CHANGE);
}

/** The listing of the vulnerabilities in every project of the GitLab group `group`. */
export function groupVulnerabilities(
    group: Owner,
    tool: AlertTool | undefined,
    which: Which,
): Listing<Alert> {
    return Listing.graphed(group.api(), groupVulnerabilityGraph(group, tool, which));
}
