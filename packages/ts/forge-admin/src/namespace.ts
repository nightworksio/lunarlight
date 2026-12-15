// Whether a GitLab namespace is a user's or a group's.
//
// GitLab names a user and a group from one set of paths, so a path a file names, such as an owner
// in a CODEOWNERS file, may be either; one request of its namespace says which.

import { type Api, type Forge, ForgeError, Get } from '@nightworksio/lunarlight-forge';
import { escaped } from '@nightworksio/lunarlight-forge/family/ask';
import { malformed, members, root, text } from '@nightworksio/lunarlight-forge/family/read';

/** Which kind of account a GitLab namespace is: a user's, or a group's or a subgroup's. */
export type NamespaceKind = 'user' | 'group';

/** Every kind, in the order Rust lists them, each as GitLab writes its `kind`. */
export const NAMESPACE_KINDS: readonly NamespaceKind[] = ['user', 'group'];

/**
 * The kind of namespace `body` holds.
 *
 * @throws {ForgeError} `malformed` where it is no namespace, or one of a kind not known
 */
function kind(_: Forge, body: string): NamespaceKind {
    const said = text(members(root(body)), 'kind');
    const known = NAMESPACE_KINDS.find((one) => one === said);
    if (known === undefined) {
        throw malformed();
    }
    return known;
}

/**
 * The flow that reads which kind of GitLab namespace `path` is, a username or a group's full path
 * such as `group/subgroup`: its kind, or nothing where there is no such namespace, or the token may
 * not see it.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, whose owners have no namespaces; and
 *   `bad_name` where `path` is longer than is read, or holds a name that is empty, `.` or `..`, or
 *   more names than a group's path
 */
export function namespace(api: Api, path: string): Get<NamespaceKind> {
    if (api.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    // Read as a group's path is, which a username is too, so a path is refused alike.
    api.organization(path);
    const url = `${api.base()}/namespaces/${escaped(path)}`;
    return new Get('gitlab', api.request('GET', url), kind);
}
