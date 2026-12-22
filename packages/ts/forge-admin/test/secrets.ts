// The calls of CI secrets, and of variables counted and dated.

import { base64, fromBase64 } from '../../encoding/src/index.ts';
import type { Flow, Repository, Variable } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { counted, dated } from '../../forge/test/extra/core.ts';
import { time } from '../../forge/test/item.ts';
import { Secret } from '../../secret/src/index.ts';
import { fields, text } from '../../tools/vectors.ts';
import {
    type ActionsSecret,
    putSealedSecret,
    putSecret,
    secret,
    secretKey,
    secrets,
} from '../src/index.ts';
import { got, listed, written } from './shown.ts';

/** A secret, as a vector writes one. */
function secretWritten(found: ActionsSecret): unknown {
    return { name: found.name(), created: time(found.created()), updated: time(found.updated()) };
}

/** A variable, as a vector writes one: by its name. */
function variableName(found: Variable): unknown {
    return found.name();
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'secret_key':
            return got(secretKey(asked), (found) => ({
                key_id: found.keyId(),
                key: base64(found.key()),
            }));
        case 'secret':
            return got(secret(asked, text(value)), secretWritten);
        case 'secrets':
            return listed(secrets(asked), secretWritten);
        case 'put_sealed_secret': {
            const read = fields(value, ['name', 'key_id', 'sealed']);
            const bytes = fromBase64(text(read['sealed'])) ?? new Uint8Array();
            return putSealedSecret(asked, text(read['name']), text(read['key_id']), bytes);
        }
        case 'put_secret': {
            const read = fields(value, ['name', 'value']);
            return putSecret(asked, text(read['name']), Secret.of(text(read['value'])));
        }
        case 'counted_variables':
            return counted(asked.variables(), variableName);
        default:
            return dated(asked.variable(text(value)).dated(), variableName);
    }
}

/** The calls of secrets and of variables. */
export const secretCalls: Calls = {
    calls: [
        'secret_key',
        'secret',
        'secrets',
        'put_sealed_secret',
        'put_secret',
        'counted_variables',
        'dated_variable',
    ],
    flow,
    written,
};
