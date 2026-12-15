// The security alerts of every repository of a GitHub organization or a GitLab group, each with
// the repository it was raised in.

import {
    type Alert,
    type AlertTool,
    ForgeError,
    Listing,
    type Owner,
    type Which,
} from '@nightworksio/lunarlight-forge';
import {
    GITHUB_BY_CHANGE,
    githubAlertsAt,
    groupVulnerabilityGraph,
} from '@nightworksio/lunarlight-forge/family/alerts';

/**
 * The flow that lists the security alerts raised by `tool` in every repository of the GitHub
 * organization or GitLab group `owner`, or by any tool on GitLab where it names none, the open
 * ones alone where `which` says, the newest raised first, each with the `Alert.repository` it was
 * raised in; a poll reads them back as it does a repository's.
 *
 * @throws {ForgeError} `unsupported` for a user, whose alerts no forge lists together; on Forgejo,
 *   which raises none; and on GitHub for every tool, as it lists one at a time, and for a tool it
 *   has not
 */
export function ownerAlerts(
    owner: Owner,
    tool: AlertTool | undefined,
    which: Which,
): Listing<Alert> {
    if (owner.kind() !== 'organization' || owner.forge() === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    const api = owner.api();
    if (owner.forge() === 'gitlab') {
        return Listing.graphed(api, groupVulnerabilityGraph(owner, tool, which));
    }
    const [first, weigh] = githubAlertsAt(api, owner.url(), tool, which);
    return Listing.weighing(api, first, weigh, undefined, GITHUB_BY_CHANGE);
}
