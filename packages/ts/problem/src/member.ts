// The members a problem's document holds beside its own: extension members, as RFC 9457 names them,
// held to what the Rust crate holds them to and refused by the same reasons in the same order.

import { trimmed, utf8 } from '@nightworksio/lunarlight-shared';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** How many extension members a problem holds at most. */
export const MOST_MEMBERS = 16;

/** How many bytes the name of an extension member is at most. */
export const MOST_MEMBER_NAME = 64;

/** How many bytes the value of an extension member is at most, as the JSON text it is written as. */
export const MOST_MEMBER_BYTES = 65_536;

/** How deep the arrays and objects of an extension member's value nest at most. */
export const MOST_MEMBER_DEPTH = 32;

/**
 * The members a document writes itself, which no extension member is named as: those RFC 9457
 * defines, and those every problem here has.
 */
const RESERVED: ReadonlySet<string> = new Set([
    'type',
    'title',
    'status',
    'detail',
    'instance',
    'code',
    'means',
    'todo',
    'severity',
    'retry_after',
    'cause',
    'message',
    'state',
    'remedies',
    'steps',
    'detail_withheld',
]);

/** The whitespace JSON lets stand around a value. */
const WHITESPACE = ' \t\n\r';

/** A name every language writes: an ASCII letter, then ASCII letters, digits and `_`. */
const NAME = /^[A-Za-z]\w*$/;

/** Why a problem did not take an extension member, as one word, the same in every language. */
export type MemberRefused =
    'name' | 'reserved' | 'repeated' | 'too_many' | 'too_long' | 'too_deep' | 'json';

const SAID: Readonly<Record<MemberRefused, () => Message>> = {
    name: messages.memberName,
    reserved: messages.memberReserved,
    repeated: messages.memberRepeated,
    too_many: messages.memberTooMany,
    too_long: messages.memberTooLong,
    too_deep: messages.memberTooDeep,
    json: messages.memberJson,
};

/**
 * A problem did not take an extension member. It names the reason alone, and holds nothing of the
 * member's value.
 */
export class MemberError extends Error implements Says {
    override readonly name = 'MemberError';
    /** The reason, as one word. */
    readonly kind: MemberRefused;
    /** What it says in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: MemberRefused) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}

/** An extension member: its name, and the JSON text of its value. */
export type Member = readonly [name: string, value: string];

/**
 * `held` with the member `name` of `value` after them, the whitespace around the value left out.
 *
 * @throws {MemberError} by the first of its reasons that holds, in the order {@link MemberRefused}
 * lists them
 */
export function withMember(held: readonly Member[], name: string, value: string): Member[] {
    if (!NAME.test(name) || name.length > MOST_MEMBER_NAME) {
        throw new MemberError('name');
    }
    if (RESERVED.has(name)) {
        throw new MemberError('reserved');
    }
    if (held.some(([taken]) => taken === name)) {
        throw new MemberError('repeated');
    }
    if (held.length >= MOST_MEMBERS) {
        throw new MemberError('too_many');
    }
    const written = trimmed(value, WHITESPACE);
    if (utf8(written).length > MOST_MEMBER_BYTES) {
        throw new MemberError('too_long');
    }
    if (deepest(written) > MOST_MEMBER_DEPTH) {
        throw new MemberError('too_deep');
    }
    try {
        JSON.parse(written);
    } catch {
        throw new MemberError('json');
    }
    return [...held, [name, written]];
}

/**
 * How deep the arrays and objects of `text` nest at their deepest, each `[` and `{` outside a
 * string one deeper and each `]` and `}` one back. It reads any text, so that a value is held to
 * its depth before it is read as JSON.
 *
 * @internal
 */
export function deepest(text: string): number {
    let depth = 0;
    let most = 0;
    let quoted = false;
    let escaped = false;
    for (const unit of text) {
        if (quoted) {
            if (escaped) {
                escaped = false;
            } else if (unit === '\\') {
                escaped = true;
            } else if (unit === '"') {
                quoted = false;
            }
        } else if (unit === '"') {
            quoted = true;
        } else if (unit === '[' || unit === '{') {
            depth += 1;
            most = Math.max(most, depth);
        } else if (unit === ']' || unit === '}') {
            depth = Math.max(depth - 1, 0);
        }
    }
    return most;
}
