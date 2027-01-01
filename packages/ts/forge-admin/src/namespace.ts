// Whether a GitLab namespace is a user's or a group's, and a GitLab group by its path.
//
// GitLab names a user and a group from one set of paths, so a path a file names, such as an owner
// in a CODEOWNERS file, may be either; one request of its namespace says which. Its namespaces are
// those "available to the current user" (<https://docs.gitlab.com/api/namespaces/>), so whether
// there is a group at a path is asked of the groups themselves.

import {
    type Api,
    type Forge,
    ForgeError,
    Get,
    type Visibility,
} from '@nightworksio/lunarlight-forge';
import { escaped } from '@nightworksio/lunarlight-forge/family/ask';
import {
    malformed,
    maybeText,
    members,
    number,
    root,
    text,
    visibilityNamed,
} from '@nightworksio/lunarlight-forge/family/read';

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
 *   `bad_name` where `path` is longer than is read, or holds a name that is empty, `.` or `..` or has
 *   a character no GitLab name has, or more names than a group's path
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

/**
 * A GitLab group or subgroup, as GitLab describes one: its id, which stays the same where it is
 * renamed or moved; its full path as GitLab writes it, which may differ from the path it was asked
 * by; its name, which may hold spaces; its web page, where GitLab names it; and who may see it,
 * private where GitLab does not say, so it is never read as more open than it is.
 */
export interface Group {
    readonly id: number;
    readonly path: string;
    readonly name: string;
    readonly url: string | undefined;
    readonly visibility: Visibility;
}

/** The group `body` holds. */
function groupOf(_: Forge, body: string): Group {
    const found = members(root(body));
    const visibility = maybeText(found, 'visibility');
    return {
        id: number(found, 'id'),
        path: text(found, 'full_path'),
        name: text(found, 'name'),
        url: maybeText(found, 'web_url'),
        visibility: visibility === undefined ? 'private' : visibilityNamed(visibility),
    };
}

/**
 * The flow that reads the GitLab group at `path`, a group's full path such as `group/subgroup`: it,
 * or nothing where there is no such group, or the token may not see it, which GitLab does not tell
 * apart. A public group is found without a token.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, whose organizations are no groups; and
 *   `bad_name` where `path` is longer than is read, or holds a name that is empty, `.` or `..` or has
 *   a character no GitLab name has, or more names than a group's path
 */
export function group(api: Api, path: string): Get<Group> {
    if (api.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    // Held to what an organization's path is, and refused alike.
    api.organization(path);
    // GitLab lists a group's projects with it unless it is told not to.
    const url = `${api.base()}/groups/${escaped(path)}?with_projects=false`;
    return new Get('gitlab', api.request('GET', url), groupOf);
}
