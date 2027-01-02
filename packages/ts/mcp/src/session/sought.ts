// What a request asks a server for: a page of a list, or a question to the application.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import {
    type Document,
    JsonError,
    type Node,
    RPC_FAILURES,
    type RpcFailure,
    type RpcRequest,
    parseUnique,
} from '@nightworksio/lunarlight-json';

import {
    PROMPTS_GET,
    PROMPTS_LIST,
    RESOURCES_LIST,
    RESOURCES_READ,
    TEMPLATES_LIST,
    TOOLS_CALL,
    TOOLS_LIST,
} from '../method.ts';
import { Refusal } from '../refusal.ts';
import type { Revision } from '../revision.ts';
import type { Server } from '../server.ts';
import { type Called, paramsOf, prompt, resource, tool } from './calls.ts';
import {
    offersPrompts,
    offersResources,
    offersTools,
    prompts,
    resources,
    templates,
    tools,
} from './lists.ts';

/** A list a client asks for a page of: whether the server offers it, and how a page is written. */
interface Listed {
    readonly offers: (server: Server) => boolean;
    readonly written: (server: Server, revision: Revision, params: Node | undefined) => string;
}

/** Each method that lists, with the kind of thing a server offers for it to be one of its own. */
const LISTED: ReadonlyMap<string, Listed> = new Map([
    [TOOLS_LIST, { offers: offersTools, written: tools }],
    [RESOURCES_LIST, { offers: offersResources, written: resources }],
    [TEMPLATES_LIST, { offers: offersResources, written: templates }],
    [PROMPTS_LIST, { offers: offersPrompts, written: prompts }],
]);

/** The refusals of `json` that say a text is JSON, and too much of it or said twice. */
const NO_REQUEST: ReadonlySet<string> = new Set(['too_large', 'too_deep', 'repeated']);

/**
 * `message` read as JSON within the limits of `server`, each member once, or the failure it is
 * refused with. JSON that is too long, too deep or names a member twice is JSON, and is refused as
 * no request; anything else is no JSON at all.
 */
export function readBy(server: Server, message: string): Document | RpcFailure {
    try {
        return parseUnique(message, server.limits().json());
    } catch (error) {
        // Nothing else is thrown.
        const refused = NO_REQUEST.has(thrownAs(error, JsonError).kind);
        return refused ? RPC_FAILURES.invalidRequest : RPC_FAILURES.parseError;
    }
}

/**
 * What `request`, written in `message`, comes to in `revision` where it asks for something `server`
 * offers: a result, as compact JSON, or a question to the application.
 *
 * @throws {Refusal} where the server has no such method, or its parameters are not what it takes
 */
export function sought(
    server: Server,
    revision: Revision,
    request: RpcRequest,
    message: string,
): Called | string {
    const name = request.method;
    const list = LISTED.get(name);
    if (list?.offers(server) === true) {
        return list.written(server, revision, paramsOf(request));
    }
    if (offersTools(server) && name === TOOLS_CALL) {
        return tool(server, revision, paramsOf(request), message);
    }
    if (offersResources(server) && name === RESOURCES_READ) {
        return resource(server.limits(), paramsOf(request));
    }
    if (offersPrompts(server) && name === PROMPTS_GET) {
        return prompt(server, paramsOf(request));
    }
    throw new Refusal(RPC_FAILURES.methodNotFound);
}
