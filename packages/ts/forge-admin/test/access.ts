// The calls of the access an account has to a repository, an account's id and a GitLab token's
// scopes.

import type { Flow, Repository } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { number, text } from '../../tools/vectors.ts';
import {
    type Permission,
    type TokenInfo,
    memberAccess,
    ownAccess,
    permission,
    tokenSelf,
    userId,
} from '../src/index.ts';
import { got, written } from './shown.ts';

/** A permission, as a vector writes one. */
function permissionWritten(found: Permission): unknown {
    return { level: found.level(), said: found.said() };
}

/** A token, as a vector writes one. */
function token(found: TokenInfo): unknown {
    return { name: found.name(), scopes: found.scopes(), expires: found.expires() ?? null };
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'own_access':
            return got(ownAccess(asked), (level) => level);
        case 'permission':
            return got(permission(asked, text(value)), permissionWritten);
        case 'member_access':
            return got(memberAccess(asked, number(value)), permissionWritten);
        case 'user_id':
            return got(userId(asked.api(), text(value)), (id) => id);
        default:
            return got(tokenSelf(asked.api()), token);
    }
}

/** The calls of access levels, an account's id and a token's scopes. */
export const access: Calls = {
    calls: ['own_access', 'permission', 'member_access', 'user_id', 'token_self'],
    flow,
    written,
};
