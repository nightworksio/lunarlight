// The commits a pull request adds to its base, as each forge lists them.

import { Commit, Listing, type Repository } from '@nightworksio/lunarlight-forge';
import { numbered } from '@nightworksio/lunarlight-forge/family/ask';
import { pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import { items, root } from '@nightworksio/lunarlight-forge/family/read';

/**
 * The most commits GitHub lists of a pull request, however many it has: of one with as many, a
 * caller is not told whether there are more.
 * (<https://docs.github.com/en/rest/pulls/pulls#list-commits-on-a-pull-request>)
 */
export const GITHUB_MOST_PULL_COMMITS = 250;

/**
 * The flow that lists the commits of `repository`'s pull request `number`, in the order the forge
 * lists them: those its head holds past its base, or on GitLab those of the merge request's latest
 * version. Nothing where there is no such pull request.
 *
 * `Listed.whole` tells a whole list from one that is not, and a caller that judges a pull request by
 * who added a commit to it takes no other. GitHub lists {@link GITHUB_MOST_PULL_COMMITS} and says
 * nothing of the rest, so a list of as many is not whole. GitLab and Forgejo say how many there are,
 * and a list of fewer is not whole. Nor is one cut at the limits it is read within.
 *
 * A list is of the pull request as it stands while it is read. A caller that acts on the list holds
 * its act to a head: it looks for that head among the commits, and names it where it approves or
 * merges. GitLab makes a merge request's version after the request is made, so a list of no commits
 * says nothing of it yet.
 *
 * The name and the address of each commit's author and committer are what its maker typed, and an
 * account is the one that address is of: a commit in somebody else's name is made by writing
 * theirs. So who wrote a commit is a reason to refuse an approval and never to take one, and
 * `Commit.verified`, which Forgejo is not asked for here, is what ties a commit to a key.
 *
 * @throws {ForgeError} `bad_name` where `number` is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function pullCommits(repository: Repository, number: number): Listing<Commit> {
    const named = numbered(number);
    const size = String(pageSize(repository.api()));
    const tail = {
        github: `/pulls/${named}/commits?per_page=${size}`,
        gitlab: `/merge_requests/${named}/commits?per_page=${size}`,
        forgejo: `/pulls/${named}/commits?limit=${size}&verification=false&files=false`,
    }[repository.forge()];
    const listing = new Listing(repository.api(), repository.url() + tail, (forge, body) => {
        const commits = items(root(body)).map((node) => Commit.read(forge, node));
        return [commits, commits.length];
    });
    return repository.forge() === 'github'
        ? listing.endingAt(GITHUB_MOST_PULL_COMMITS)
        : listing;
}
