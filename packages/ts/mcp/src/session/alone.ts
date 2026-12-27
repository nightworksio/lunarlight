// A request that states its own revision, answered by itself, whatever came before it.

import { type Node, NewValue, type RpcRequest } from '@nightworksio/lunarlight-json';

import type { Mirrored } from '../http/mirrored.ts';
import {
    CLIENT_CAPABILITIES,
    DISCOVER,
    HEADER_MISMATCH,
    PROMPTS_GET,
    PROTOCOL_VERSION,
    RESOURCES_READ,
    TOOLS_CALL,
    UNSUPPORTED_VERSION,
} from '../method.ts';
import { member, objectOf, saidOf } from '../read.ts';
import { Refusal, invalidParams } from '../refusal.ts';
import { type Revision, revisionNamed, stateless } from '../revision.ts';
import type { Server } from '../server.ts';
import { type Called, paramsOf } from './calls.ts';
import { discovered, spoken } from './lists.ts';
import { sought } from './sought.ts';

/** Each method whose request names what it is of, and the parameter that names it. */
const NAMING: ReadonlyMap<string, string> = new Map([
    [TOOLS_CALL, 'name'],
    [PROMPTS_GET, 'name'],
    [RESOURCES_READ, 'uri'],
]);

/** Whether a request with `params` states its own revision, in its `_meta`. */
export function states(params: Node | undefined): boolean {
    return member(objectOf(params, '_meta'), PROTOCOL_VERSION) !== undefined;
}

/**
 * What `request`, written in `message`, comes to by itself, after the revision it states. Its
 * headers say `mirrored`, where its transport has headers.
 *
 * @throws {Refusal} where it is not one that is answered so, or as `sought` has it
 */
export function alone(
    server: Server,
    mirrored: Mirrored | undefined,
    request: RpcRequest,
    message: string,
): readonly [Revision, Called | string] {
    const revision = stated(mirrored, request);
    const called =
        request.method === DISCOVER
            ? discovered(server, revision)
            : sought(server, revision, request, message);
    return [revision, called];
}

/**
 * The revision `request` states, where this server answers it by itself, the request says what its
 * client can do, and its headers, where it has any, say what it says.
 *
 * @throws {Refusal} where one of these does not hold
 */
function stated(mirrored: Mirrored | undefined, request: RpcRequest): Revision {
    const params = paramsOf(request);
    const meta = objectOf(params, '_meta');
    const version = saidOf(meta, PROTOCOL_VERSION) ?? invalidParams();
    if (objectOf(meta, CLIENT_CAPABILITIES) === undefined) {
        invalidParams();
    }
    if (mirrored !== undefined && mirrored.version() !== version) {
        mismatched();
    }
    const revision = revisionNamed(version);
    if (revision === undefined || !stateless(revision)) {
        throw new Refusal({
            code: UNSUPPORTED_VERSION,
            message: 'Unsupported protocol version',
            data: NewValue.object([
                ['supported', spoken()],
                ['requested', NewValue.string(version)],
            ]),
        });
    }
    const naming = NAMING.get(request.method);
    const name = naming === undefined ? undefined : saidOf(params, naming);
    if (mirrored !== undefined && !names(mirrored, request.method, name)) {
        mismatched();
    }
    return revision;
}

/** Refuses a request whose headers do not say what its body says. */
function mismatched(): never {
    throw new Refusal({ code: HEADER_MISMATCH, message: 'Header mismatch' });
}

/** Whether headers that say `mirrored` name `method`, and `name` where the body names one. */
function names(mirrored: Mirrored, method: string, name: string | undefined): boolean {
    return mirrored.method() === method && (name === undefined || mirrored.name() === name);
}
