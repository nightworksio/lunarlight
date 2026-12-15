// The calls of CI secrets, and of variables kept as GitLab is asked, counted and dated.

import { base64, fromBase64 } from '../../bytes/src/index.ts';
import type { Flow, Repository, Variable } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { counted, dated } from '../../forge/test/extra/core.ts';
import { time } from '../../forge/test/item.ts';
import { Secret } from '../../secret/src/index.ts';
import { fields, text } from '../../tools/vectors.ts';
import {
    type ActionsSecret,
    VariableOptions,
    createVariableWith,
    putSealedSecret,
    putSecret,
    secret,
    secretKey,
    secrets,
    updateVariableWith,
} from '../src/index.ts';
import { got, listed, written } from './shown.ts';

/** A secret, as a vector writes one. */
function secretWritten(found: ActionsSecret): unknown {
    return { name: found.name(), created: time(found.created()), updated: time(found.updated()) };
}

/** The name, value and options `value` writes of a variable. */
function kept(value: unknown): readonly [string, string, VariableOptions] {
    const read = fields(value, ['name', 'value', 'masked', 'raw', 'protected']);
    let options = new VariableOptions();
    if (read['masked'] === true) {
        options = options.masked();
    }
    if (read['raw'] === true) {
        options = options.raw();
    }
    if (read['protected'] === true) {
        options = options.protected();
    }
    return [text(read['name']), text(read['value']), options];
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
        case 'create_variable_with':
            return createVariableWith(asked, ...kept(value));
        case 'update_variable_with':
            return updateVariableWith(asked, ...kept(value));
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
        'create_variable_with',
        'update_variable_with',
        'counted_variables',
        'dated_variable',
    ],
    flow,
    written,
};
