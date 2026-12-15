// Issues past a repository's own listing: those in one milestone, and those of every project of a
// GitLab group, each with the project it is in.

import {
    Issue,
    Listing,
    type Milestone,
    type Owner,
    type Which,
} from '@nightworksio/lunarlight-forge';
import { percentForm } from '@nightworksio/lunarlight-forge/family/files';
import { pageSize, stateOf } from '@nightworksio/lunarlight-forge/family/listing';

import { groupUrl } from './group.ts';

/**
 * The same listing of issues as `listing`, of the issues in `milestone` alone: GitHub's
 * `milestone` by its number, GitLab's by its title, which GitLab names a milestone by in a query,
 * and Forgejo's `milestones` by its id.
 */
export function inMilestone(listing: Listing<Issue>, milestone: Milestone): Listing<Issue> {
    switch (listing.forge()) {
        case 'github':
            return listing.asking('milestone', String(milestone.number()));
        case 'gitlab':
            return listing.asking('milestone', percentForm(milestone.title()));
        default:
            return listing.asking('milestones', String(milestone.id()));
    }
}

/**
 * The flow that lists the issues `which` names of every project of the GitLab group `group`,
 * however deep, the most recently changed first, each with the `Issue.project` it is in. A poll
 * reads them back as it does a repository's, by when each last changed.
 *
 * @throws {ForgeError} `unsupported` where it is no GitLab group: a GitHub and a Forgejo
 *   organization list no issues of their own
 */
export function groupIssues(group: Owner, which: Which): Listing<Issue> {
    const size = String(pageSize(group.api()));
    const state = stateOf(which, 'gitlab');
    const tail = `/issues?state=${state}&order_by=updated_at&sort=desc&per_page=${size}`;
    return Listing.weighing(
        group.api(),
        groupUrl(group, tail),
        (on, body) => Issue.weighed(on, body),
        'updated_after',
    );
}
