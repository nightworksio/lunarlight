// The calls of the access an account has to a repository, an account's id, a GitLab token's scopes
// and whose account a token is.

import type { Flow, Repository } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { number, text } from '../../tools/vectors.ts';
import {
    type Identity,
    type Login,
    type Permission,
    type TokenInfo,
    identity,
    login,
    memberAccess,
    ownAccess,
    permission,
    tokenSelf,
    userId,
} from '../src/index.ts';
import { got, shown, written } from './shown.ts';

/** A permission, as a vector writes one. */
function permissionWritten(found: Permission): unknown {
    return { level: found.level(), said: found.said() };
}

/** A token, as a vector writes one. */
function token(found: TokenInfo): unknown {
    return {
        name: found.name(),
        user_id: found.userId() ?? null,
        active: found.active() ?? null,
        scopes: found.scopes(),
        granular_scopes: found.granularScopes().map((scope) => ({
            access: scope.access,
            permissions: scope.permissions,
            project: scope.project ?? null,
            group: scope.group ?? null,
        })),
        expires: found.expires() ?? null,
    };
}

/** An account a token is, as a vector writes one. */
function identityWritten(found: Identity): unknown {
    return {
        id: found.id(),
        login: found.login(),
        name: found.name() ?? null,
        email: found.email() ?? null,
    };
}

/** An account a token is by its login, as a vector writes one. */
function loginWritten(found: Login): unknown {
    return { id: found.id(), login: found.login(), name: found.name() ?? null };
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
        case 'identity':
            return shown(identity(asked.api()), identityWritten);
        case 'login':
            return shown(login(asked.api()), loginWritten);
        default:
            return got(tokenSelf(asked.api()), token);
    }
}

/** The calls of access levels, an account's id, a token's scopes and whose account a token is. */
export const access: Calls = {
    calls: [
        'own_access',
        'permission',
        'member_access',
        'user_id',
        'token_self',
        'identity',
        'login',
    ],
    flow,
    written,
};
