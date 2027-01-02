// The requests that ask the application: what each must hold before it is asked, and how what it
// answers is written.

import { byteLength, longerThan, thrownAs } from '@nightworksio/lunarlight-shared';
import {
    type Node,
    NewValue,
    RPC_FAILURES,
    RPC_INVALID_PARAMS,
    type RpcRequest,
    parseUnique,
} from '@nightworksio/lunarlight-json';
import {
    type Every,
    type Failure,
    type Schema,
    SchemaError,
} from '@nightworksio/lunarlight-schema';

import {
    Content,
    type Contents,
    type Outcome,
    type Prompted,
    type ToolResult,
    roleOf,
} from '../content.ts';
import { McpError } from '../error.ts';
import type { Limits } from '../limits.ts';
import { RESOURCE_NOT_FOUND } from '../method.ts';
import { isObject, member, saidOf, writtenAt } from '../read.ts';
import { Refusal, invalidParams } from '../refusal.ts';
import { JUNE_2025, NOVEMBER_2025, type Revision, stateless } from '../revision.ts';
import type { Server } from '../server.ts';
import { squeezed } from '../wire.ts';
import { type Members, said } from '../written.ts';
import { completed } from './completed.ts';
import { type Mark, markOf, usable } from './mark.ts';

/**
 * What the application is asked: to call the tool `name` with `arguments`, a JSON object as the
 * client wrote it, which meets the tool's input schema; to read the resource at `uri`, which is
 * within the limits and may be one the server lists, one of a template, or none at all; or to give
 * the messages of the prompt `name`, with `arguments`: each a name the prompt takes and its value,
 * in the prompt's own order, and every one it requires among them.
 */
export type Ask =
    | { readonly kind: 'tool'; readonly name: string; readonly arguments: string }
    | { readonly kind: 'resource'; readonly uri: string }
    | {
          readonly kind: 'prompt';
          readonly name: string;
          readonly arguments: readonly (readonly [string, string])[];
      };

/**
 * A question to the application, and the mark its progress is reported by where the client gave
 * one.
 */
export interface Called {
    readonly ask: Ask;
    readonly tag: Mark | undefined;
}

/**
 * The most places of a call's arguments that its failure names. One past them is not named, and the
 * failure says that there is more.
 */
export const MOST_PLACES = 16;

/** What a request the application was asked for is, and the name of what it asks for. */
export interface Wanted {
    readonly kind: Ask['kind'];
    /** The tool's name, the resource's URI, or the prompt's name. */
    readonly name: string;
}

/**
 * What `ask` asks for by the server's name for it, and how long the client's words are, never what
 * they say: arguments may hold a credential.
 */
export function shownOf(ask: Ask): Readonly<Record<string, string | number>> {
    switch (ask.kind) {
        case 'tool':
            return { tool: ask.name, argumentsBytes: byteLength(ask.arguments) };
        case 'resource':
            return { uriBytes: byteLength(ask.uri) };
        default:
            return { prompt: ask.name, arguments: ask.arguments.length };
    }
}

/** What `ask` is a request for. */
export function wantedOf(ask: Ask): Wanted {
    return { kind: ask.kind, name: ask.kind === 'resource' ? ask.uri : ask.name };
}

/**
 * The parameters of `request`, where it has them. The protocol's are an object by name, so an array
 * is refused.
 */
export function paramsOf(request: RpcRequest): Node | undefined {
    return request.params?.kind === 'array' ? invalidParams() : request.params;
}

/**
 * The mark a request asks its progress to be reported by: the `progressToken` of its `_meta`, a
 * string or an integer, where it has one.
 */
function tagOf(params: Node): Mark | undefined {
    const meta = member(params, '_meta');
    if (meta === undefined) {
        return undefined;
    }
    const given = member(meta, 'progressToken');
    if (meta.kind !== 'object' || (given !== undefined && !usable(markOf(given)))) {
        invalidParams();
    }
    return markOf(given);
}

/**
 * A call of a tool, read from the parameters of `tools/call` in `message`: the question to the
 * application, or the result that answers the call at once.
 *
 * A call that names no tool the server has, or whose arguments are no object, is invalid parameters
 * in every revision. Arguments off the tool's schema are invalid parameters before `2025-11-25`,
 * and from it on the tool's own failure, which a model reads and corrects itself by: the result
 * names each place that is off, by its JSON Pointer in the arguments and the keyword it does not
 * meet. A pointer is made of the client's own keys and is answered to that client alone; no value
 * is said.
 */
export function tool(
    server: Server,
    revision: Revision,
    params: Node | undefined,
    message: string,
): Called | string {
    const read = params ?? invalidParams();
    const name = saidOf(read, 'name') ?? invalidParams();
    const found = server.tools().find((held) => held.name === name) ?? invalidParams();
    const given = member(read, 'arguments');
    if (given !== undefined && given.kind !== 'object') {
        invalidParams();
    }
    const written = given === undefined ? '{}' : writtenAt(message, given);
    const tag = tagOf(read);
    const every = everyOff(found.input.schema, written);
    if (every.holds) {
        return { ask: { kind: 'tool', name, arguments: written }, tag };
    }
    if (revision < NOVEMBER_2025) {
        invalidParams();
    }
    const places = every.places
        .map(({ pointer, failure }) => `"${pointer}" (${failure.keyword})`)
        .join(', ');
    const more = every.cut ? ' and elsewhere' : '';
    const block = Content.text(
        `The arguments do not meet the tool's input schema at ${places}${more}.`,
    );
    return completed(server, revision, 'unsaid', [
        ['content', NewValue.array([block.value()])],
        ['isError', NewValue.bool(true)],
    ]);
}

/** Each place the arguments `written` are off `schema`, where it can read them. */
function everyOff(schema: Schema, written: string): Every {
    try {
        return schema.checkEvery(written, MOST_PLACES);
    } catch {
        return invalidParams();
    }
}

/**
 * What a tool gave, as the result of `tools/call` in `revision`.
 *
 * What it gave as an object is read as JSON with each member once, written on one line, and held to
 * the output schema of the tool named `name`, where the server still has it and it promises one: a
 * tool that did not fail gives an object that meets it. `2025-03-26` has no form for the object, so
 * there it is checked and not written.
 */
function toolResult(server: Server, revision: Revision, name: string, given: ToolResult): string {
    const { content, structured, failed } = given.parts();
    const blocks = content.map((block) => blockOf(revision, block));
    if (structured !== undefined && !isObject(structured, server.limits().json(), parseUnique)) {
        throw new McpError('bad_structured');
    }
    const object = structured === undefined ? undefined : squeezed(structured);
    const promised = server.tools().find((held) => held.name === name)?.output;
    if (promised !== undefined && !failed) {
        if (object === undefined) {
            throw new McpError('off_schema');
        }
        let off: Failure | undefined;
        try {
            off = promised.schema.check(object);
        } catch (error) {
            // A check throws nothing but why it was not finished.
            throw new McpError('off_schema', thrownAs(error, SchemaError).kind);
        }
        if (off !== undefined) {
            throw new McpError('off_schema', off.keyword);
        }
    }
    const members: Members = [['content', NewValue.array(blocks)]];
    if (object !== undefined && revision >= JUNE_2025) {
        members.push(['structuredContent', NewValue.raw(object)]);
    }
    if (failed) {
        members.push(['isError', NewValue.bool(true)]);
    }
    return completed(server, revision, 'unsaid', members);
}

/** `block` as the protocol writes it, where `revision` has a form for it. */
function blockOf(revision: Revision, block: Content): NewValue {
    if (!block.fits(revision)) {
        throw new McpError('unsupported');
    }
    return block.value();
}

/**
 * A reading of a resource, from the parameters of `resources/read`: its URI, which is not empty and
 * within the limits, and the mark its progress is reported by.
 */
export function resource(limits: Limits, params: Node | undefined): Called {
    const read = params ?? invalidParams();
    const uri = saidOf(read, 'uri') ?? invalidParams();
    if (uri === '' || longerThan(uri, limits.mostUri())) {
        invalidParams();
    }
    return { ask: { kind: 'resource', uri }, tag: tagOf(read) };
}

/**
 * A request for a prompt, from the parameters of `prompts/get`: the question to the application,
 * and the mark its progress is reported by.
 *
 * A name no prompt of the server has is invalid parameters, and so are an argument that is no
 * string, one the prompt does not take, and one it requires that is missing. The arguments are
 * handed on in the order the prompt lists them.
 */
export function prompt(server: Server, params: Node | undefined): Called {
    const read = params ?? invalidParams();
    const name = saidOf(read, 'name') ?? invalidParams();
    const found = server.prompts().find((held) => held.name === name) ?? invalidParams();
    const given = member(read, 'arguments');
    const taken = (named: string): boolean =>
        found.arguments.some((argument) => argument.name === named);
    const known = given?.kind === 'object' && given.children.every((one) => taken(one.name()));
    if (given !== undefined && !known) {
        invalidParams();
    }
    const handed: (readonly [string, string])[] = [];
    for (const argument of found.arguments) {
        const one = member(given, argument.name);
        if (one?.kind === 'string') {
            handed.push([argument.name, String(one.said)]);
        } else if (one !== undefined || argument.required === true) {
            invalidParams();
        }
    }
    return { ask: { kind: 'prompt', name, arguments: handed }, tag: tagOf(read) };
}

/** A prompt's messages, as the result of `prompts/get` in `revision`. */
function promptResult(server: Server, revision: Revision, prompted: Prompted): string {
    const { description, messages } = prompted.parts();
    return completed(server, revision, 'unsaid', [
        ...said('description', description),
        [
            'messages',
            NewValue.array(
                messages.map(([assistant, content]) =>
                    NewValue.object([
                        ['role', NewValue.string(roleOf(assistant))],
                        ['content', blockOf(revision, content)],
                    ]),
                ),
            ),
        ],
    ]);
}

/** What a resource holds, as the result of `resources/read` in `revision`. */
function readResult(server: Server, revision: Revision, contents: readonly Contents[]): string {
    return completed(server, revision, 'once', [
        ['contents', NewValue.array(contents.map((one) => one.value()))],
    ]);
}

/**
 * The result `outcome` answers the question `wanted` with in `revision`, as compact JSON. A
 * resource that is not there has a code of its own in a session, and is invalid parameters from
 * `2026-07-28` on.
 *
 * @throws {Refusal} where the application failed, or there is no resource at the URI that was read
 * @throws {McpError} `mismatched` where the outcome is of another kind than the question, and as
 * the writing of a tool's result and of a prompt's messages says
 */
export function resulted(
    server: Server,
    revision: Revision,
    wanted: Wanted,
    outcome: Outcome,
): string {
    if (outcome === 'failed') {
        throw new Refusal(RPC_FAILURES.internalError);
    }
    if (outcome === 'not_found' && wanted.kind === 'resource') {
        throw new Refusal({
            code: stateless(revision) ? RPC_INVALID_PARAMS : RESOURCE_NOT_FOUND,
            message: 'Resource not found',
            data: NewValue.object([['uri', NewValue.string(wanted.name)]]),
        });
    }
    if (typeof outcome === 'string') {
        throw new McpError('mismatched');
    }
    if ('tool' in outcome && wanted.kind === 'tool') {
        return toolResult(server, revision, wanted.name, outcome.tool);
    }
    if ('resource' in outcome && wanted.kind === 'resource') {
        return readResult(server, revision, outcome.resource);
    }
    if ('prompt' in outcome && wanted.kind === 'prompt') {
        return promptResult(server, revision, outcome.prompt);
    }
    throw new McpError('mismatched');
}
