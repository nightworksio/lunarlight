// A milestone read by its id, and a GitLab group's own milestones, which its projects share.

import {
    type Forge,
    Get,
    Listing,
    Milestone,
    type Owner,
    type Repository,
    type Which,
} from '@nightworksio/lunarlight-forge';
import { get, numbered } from '@nightworksio/lunarlight-forge/family/ask';
import { type Page, pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import { items, root } from '@nightworksio/lunarlight-forge/family/read';

import { groupUrl } from './group.ts';

/** The milestone `forge` answered with by itself, as each forge answers one asked for by its id. */
function byId(forge: Forge, body: string): Milestone {
    return Milestone.read(forge, root(body));
}

/** The milestones one page of `forge`'s lists, and how many. */
function page(forge: Forge, body: string): Page<Milestone> {
    const listed = items(root(body));
    return [listed.map((node) => Milestone.read(forge, node)), listed.length];
}

/**
 * The flow that reads `repository`'s milestone whose `Milestone.id` is `id`: on GitLab the
 * instance's id of it, and elsewhere its number, as `Repository.milestone` reads it. It, or
 * nothing where there is none.
 *
 * @throws {ForgeError} `bad_name` where `id` is not a whole number of none or more
 */
export function milestoneById(repository: Repository, id: number): Get<Milestone> {
    return new Get(repository.forge(), get(repository, `/milestones/${numbered(id)}`), byId);
}

/**
 * The flow that lists the milestones `which` names of the GitLab group `group`, its own and not
 * its projects', the first made first, as GitLab lists them.
 *
 * @throws {ForgeError} `unsupported` where it is no GitLab group: GitHub and Forgejo keep
 *   milestones in repositories alone
 */
export function groupMilestones(group: Owner, which: Which): Listing<Milestone> {
    const size = String(pageSize(group.api()));
    const tail =
        which === 'open'
            ? `/milestones?state=active&per_page=${size}`
            : `/milestones?per_page=${size}`;
    return new Listing(group.api(), groupUrl(group, tail), page);
}

/**
 * The flow that reads the GitLab group `group`'s milestone whose `Milestone.id` is `id`: it, or
 * nothing where there is none.
 *
 * @throws {ForgeError} `bad_name` where `id` is not a whole number of none or more, and
 *   `unsupported` where it is no GitLab group
 */
export function groupMilestone(group: Owner, id: number): Get<Milestone> {
    const url = groupUrl(group, `/milestones/${numbered(id)}`);
    return new Get('gitlab', group.api().request('GET', url), byId);
}
