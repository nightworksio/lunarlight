// What a server says of itself: the greeting that answers `initialize`, what it is discovered as,
// and its lists, a page at a time.

import { type Node, NewValue } from '@nightworksio/lunarlight-json';

import { member } from '../read.ts';
import { invalidParams } from '../refusal.ts';
import { JUNE_2025, REVISIONS, type Revision } from '../revision.ts';
import type { Argument, Hints, Offered, Resource, Server, Taking } from '../server.ts';
import { MOST_COUNTED, counted } from '../wire.ts';
import { type Members, said, titled } from '../written.ts';
import { completed, who } from './completed.ts';

/**
 * Whether the server has tools to speak of: it has one, or says its lists change, so one may come.
 */
export function offersTools(server: Server): boolean {
    return server.changes() || server.tools().length > 0;
}

/** Whether the server has resources to speak of, or templates of them. */
export function offersResources(server: Server): boolean {
    return server.changes() || server.resources().length > 0 || server.templates().length > 0;
}

/** Whether the server has prompts to speak of. */
export function offersPrompts(server: Server): boolean {
    return server.changes() || server.prompts().length > 0;
}

/**
 * A capability for each kind `server` has to speak of, each saying that its list changes where
 * `changes`.
 */
function capabilities(server: Server, changes: boolean): NewValue {
    const capability = NewValue.object(changes ? [['listChanged', NewValue.bool(true)]] : []);
    const members: Members = [];
    if (offersPrompts(server)) {
        members.push(['prompts', capability]);
    }
    if (offersResources(server)) {
        members.push(['resources', capability]);
    }
    if (offersTools(server)) {
        members.push(['tools', capability]);
    }
    return NewValue.object(members);
}

/**
 * The answer to `initialize` in `revision`: the revision, what the server can do, who it is, and
 * what it tells a client of its use. A title has a form from `2025-06-18` on.
 */
export function greeting(server: Server, revision: Revision): string {
    return NewValue.object([
        ['protocolVersion', NewValue.string(revision)],
        ['capabilities', capabilities(server, server.changes())],
        ['serverInfo', who(server, revision)],
        ...said('instructions', server.told()),
    ]).compact();
}

/**
 * The answer to `server/discover` in `revision`: every revision spoken, the newest first, what the
 * server can do, and what it tells a client of its use.
 *
 * No list is said to change: a client is told of a change on a stream of `subscriptions/listen`,
 * which this server does not open, and goes by how long it may keep a list.
 */
export function discovered(server: Server, revision: Revision): string {
    return completed(server, revision, 'listed', [
        ['supportedVersions', spoken()],
        ['capabilities', capabilities(server, false)],
        ...said('instructions', server.told()),
    ]);
}

/** Every revision spoken, the newest first. */
export function spoken(): NewValue {
    return NewValue.array(REVISIONS.map((revision) => NewValue.string(revision)).reverse());
}

/**
 * The page of `entries` a request with `params` asks for, as `revision` writes it, each written by
 * `written` under `name`, with the cursor of the next page where there is one.
 *
 * A cursor is the place of the page's first entry, in decimal, and a client hands back one it was
 * given: one that is no such number, or that names no entry after the first, is invalid
 * parameters.
 */
function listed<Entry>(
    server: Server,
    revision: Revision,
    name: string,
    entries: readonly Entry[],
    params: Node | undefined,
    written: (entry: Entry) => NewValue,
): string {
    const cursor = member(params, 'cursor');
    let start = 0;
    if (cursor !== undefined) {
        const at =
            cursor.kind === 'string' ? counted(String(cursor.said), MOST_COUNTED) : undefined;
        start = at !== undefined && at >= 1 && at < entries.length ? at : invalidParams();
    }
    const end = Math.min(start + server.limits().mostPage(), entries.length);
    return completed(server, revision, 'listed', [
        [name, NewValue.array(entries.slice(start, end).map(written))],
        ...said('nextCursor', end < entries.length ? String(end) : undefined),
    ]);
}

/**
 * A page of the tools, as the result of `tools/list` in `revision`. A title and an output schema
 * have a form from `2025-06-18` on.
 */
export function tools(server: Server, revision: Revision, params: Node | undefined): string {
    const written = (tool: Offered): NewValue => {
        const members: Members = [
            ['name', NewValue.string(tool.name)],
            ...titled(revision, tool.title),
            ...said('description', tool.description),
            ['inputSchema', NewValue.raw(tool.input.text)],
        ];
        if (tool.output !== undefined && revision >= JUNE_2025) {
            members.push(['outputSchema', NewValue.raw(tool.output.text)]);
        }
        const hints = hinted(tool.hints);
        if (hints.length > 0) {
            members.push(['annotations', NewValue.object(hints)]);
        }
        return NewValue.object(members);
    };
    return listed(server, revision, 'tools', server.tools(), params, written);
}

/**
 * The annotations of a tool, each that is said and no other: a client reads what is left out as the
 * protocol has it.
 */
function hinted(hints: Hints): Members {
    const each = [
        ['readOnlyHint', hints.readOnly],
        ['destructiveHint', hints.destructive],
        ['idempotentHint', hints.idempotent],
        ['openWorldHint', hints.openWorld],
    ] as const;
    return each.flatMap(([name, so]) =>
        so === undefined ? [] : [[name, NewValue.bool(so)] as const],
    );
}

/** A page of the resources, as the result of `resources/list`. */
export function resources(server: Server, revision: Revision, params: Node | undefined): string {
    const written = (resource: Resource): NewValue => resourceOf(revision, 'uri', resource);
    return listed(server, revision, 'resources', server.resources(), params, written);
}

/** A page of the templates, as the result of `resources/templates/list`. */
export function templates(server: Server, revision: Revision, params: Node | undefined): string {
    const written = (template: Resource): NewValue => resourceOf(revision, 'uriTemplate', template);
    return listed(server, revision, 'resourceTemplates', server.templates(), params, written);
}

/** One resource or template, as a list names it, its URI under `name`. */
function resourceOf(revision: Revision, name: string, resource: Resource): NewValue {
    return NewValue.object([
        [name, NewValue.string(resource.uri)],
        ['name', NewValue.string(resource.name)],
        ...titled(revision, resource.title),
        ...said('description', resource.description),
        ...said('mimeType', resource.mime),
    ]);
}

/**
 * A page of the prompts, as the result of `prompts/list`: each with its arguments where it takes
 * any.
 */
export function prompts(server: Server, revision: Revision, params: Node | undefined): string {
    const written = (prompt: Taking): NewValue => {
        const members: Members = [
            ['name', NewValue.string(prompt.name)],
            ...titled(revision, prompt.title),
            ...said('description', prompt.description),
        ];
        if (prompt.arguments.length > 0) {
            members.push(['arguments', NewValue.array(prompt.arguments.map(argumentOf))]);
        }
        return NewValue.object(members);
    };
    return listed(server, revision, 'prompts', server.prompts(), params, written);
}

/** One argument of a prompt, as a list names it. */
function argumentOf(argument: Argument): NewValue {
    const members: Members = [
        ['name', NewValue.string(argument.name)],
        ...said('description', argument.description),
    ];
    if (argument.required === true) {
        members.push(['required', NewValue.bool(true)]);
    }
    return NewValue.object(members);
}
