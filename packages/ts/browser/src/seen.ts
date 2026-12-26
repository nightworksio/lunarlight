// What a page is to a person who does not see it: the elements the browser hands to a screen reader,
// each with its role, its name and its states.
//
// The browser works these out from the page, its style and ARIA together, so they say what an
// attribute came to and not only that it is there. What a screen reader makes of them is its own.

import { command } from './cdp.ts';
import { BrowserError } from './error.ts';
import { type Node, asString, member, objectOf, stringOf, written } from './frame.ts';

/**
 * The command that asks for every element of the page in the tab attached as `session`, as the
 * browser exposes it. {@link exposed} reads the reply.
 */
export function tree(id: number, session: string | undefined): string {
    return command(id, session, 'Accessibility.getFullAXTree', '{}');
}

/** An element as it is exposed. A text that it has not is empty. */
export interface Exposed {
    /** What it is, by ARIA's word for it, or by the browser's own for what ARIA has none for. */
    readonly role: string;
    /** What it is called. */
    readonly name: string;
    /** What is said of it beside its name. */
    readonly description: string;
    /** What it holds, as a field does. */
    readonly value: string;
    /**
     * Its states and properties in the browser's order: `selected` is `true`, `orientation` is
     * `vertical`. One that only points at other elements is left out, and so is one that is named
     * again.
     */
    readonly states: ReadonlyMap<string, string>;
}

/** What `node` is, where it is true or false. */
function truth(node: Node | undefined): string | undefined {
    return typeof node?.said === 'boolean' ? String(node.said) : undefined;
}

/**
 * What the member `key` of `node` is, a value the browser wrapped in an object that says its type,
 * where it is a text, a number or a truth.
 */
function said(node: Node, key: string): string | undefined {
    const value = member(objectOf(node, key), 'value');
    return asString(value) ?? written(value) ?? truth(value);
}

/** The items of the array that is the member `key` of `node`. */
function items(node: Node, key: string): readonly Node[] | undefined {
    const array = member(node, key);
    return array?.kind === 'array' ? array.children : undefined;
}

function stateOf(node: Node): readonly (readonly [string, string])[] {
    const [name, value] = [stringOf(node, 'name'), said(node, 'value')];
    return name === undefined || value === undefined ? [] : [[name, value]];
}

function read(node: Node): readonly Exposed[] {
    const ignored = truth(member(node, 'ignored'));
    if (ignored === undefined) {
        throw new BrowserError('malformed', node.span[0]);
    }
    const text = (key: string): string => said(node, key) ?? '';
    const states = new Map<string, string>();
    for (const [name, value] of (items(node, 'properties') ?? []).flatMap(stateOf)) {
        states.set(name, states.get(name) ?? value);
    }
    const element: Exposed = {
        role: text('role'),
        name: text('name'),
        description: text('description'),
        value: text('value'),
        states,
    };
    return ignored === 'true' ? [] : [element];
}

/**
 * The elements in `result`, the result of the reply to the command of {@link tree}, in the browser's
 * order, but for those it hands to nobody.
 *
 * @throws {BrowserError} `malformed` where the result has no `nodes` that are an array, or one of
 * them does not say whether it is ignored.
 */
export function exposed(result: Node): readonly Exposed[] {
    const nodes = items(result, 'nodes');
    if (nodes === undefined) {
        throw new BrowserError('malformed', result.span[0]);
    }
    return nodes.flatMap(read);
}
