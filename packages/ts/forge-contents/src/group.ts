// What a GitLab group holds of its own: GitHub and Forgejo keep milestones and issues in
// repositories alone, and a GitLab user holds none.

import { ForgeError, type Owner } from '@nightworksio/lunarlight-forge';

/**
 * The URL of `tail` below `owner`, where it is a GitLab group.
 *
 * @throws {ForgeError} `unsupported` where it is no GitLab group
 */
export function groupUrl(owner: Owner, tail: string): string {
    if (owner.forge() !== 'gitlab' || owner.kind() !== 'organization') {
        throw new ForgeError('unsupported');
    }
    return owner.url() + tail;
}
