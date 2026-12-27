// What was said, an id with its arguments in no language, and a message with its English, as the
// Rust crate `lunarlight-said` holds them.

import type { Argument } from './argument.ts';

/** An argument by its name, and whether whoever reads the message may see it. */
export interface Given {
    readonly name: string;
    readonly marking: 'public' | 'private';
    readonly argument: Argument;
}

/** The argument `name`, which whoever reads the message may see. */
export function publicly(name: string, argument: Argument): Given {
    return { name, marking: 'public', argument };
}

/**
 * The argument `name`, which leaves in no JSON: a text a stranger sent, or a path on the machine the
 * program runs on.
 */
export function privately(name: string, argument: Argument): Given {
    return { name, marking: 'private', argument };
}

/**
 * What was said: a message's id in its catalog, which is the same in every language and stays the
 * same where the message is reworded, with its arguments.
 *
 * An argument is no property of it, so an inspector that lists what an error holds lists none.
 */
export class Said {
    /** The message's id. */
    readonly id: string;
    readonly #given: readonly Given[];

    constructor(id: string, given: readonly Given[] = []) {
        this.id = id;
        this.#given = given;
    }

    /** Its arguments, in the order they were given, the private ones too. */
    get given(): readonly Given[] {
        return this.#given;
    }

    /** The same as whoever reads the message may see it, each private argument withheld. */
    shown(): Said {
        return new Said(
            this.id,
            this.#given.map(({ name, marking, argument }) => ({
                name,
                marking,
                argument: marking === 'private' ? { kind: 'withheld' } : shownArgument(argument),
            })),
        );
    }

    /**
     * What was said as JSON, for whoever reads the message:
     * `{"id":"locale.tag.too_long","arguments":{"most":128}}`. A private argument is `null`, a whole
     * number past what every reader of JSON holds exactly its digits as a string, and a length of
     * time is written as ISO 8601 writes it in seconds.
     */
    toJSON(): { readonly id: string; readonly arguments: Readonly<Record<string, unknown>> } {
        const written = this.#given.map(({ name, marking, argument }): [string, unknown] => [
            name,
            marking === 'private' ? null : valueOf(argument),
        ]);
        return { id: this.id, arguments: Object.fromEntries(written) };
    }
}

/** `argument`, a message in it as its reader may see it. */
function shownArgument(argument: Argument): Argument {
    return argument.kind === 'said' ? { kind: 'said', value: argument.value.shown() } : argument;
}

/** `argument` as the value JSON writes. */
function valueOf(argument: Argument): unknown {
    switch (argument.kind) {
        case 'whole':
        case 'bytes': {
            const near = Number(argument.value);
            return Number.isSafeInteger(near) ? near : String(argument.value);
        }
        case 'lasting':
            return `PT${argument.value / 1000}S`;
        case 'withheld':
            return null;
        default:
            return argument.value;
    }
}

/**
 * Something a person is told: what was said, and its English with every argument in it, as whoever
 * holds the value may read them all. What leaves for somebody else is {@link Message.said}.
 *
 * The English is no property of it, as it holds the private arguments too: neither JSON nor an
 * inspector shows it.
 */
export class Message {
    /** What was said. */
    readonly said: Said;
    readonly #english: string;

    constructor(id: string, english: string, given: readonly Given[] = []) {
        this.said = new Said(id, given);
        this.#english = english;
    }

    /** The English. */
    get english(): string {
        return this.#english;
    }

    /** The English. */
    toString(): string {
        return this.english;
    }
}

/** What a person is told of: its message, or its text, is the English of what it said. */
export interface Says {
    /** What it says, in no language. */
    readonly said: Said;
}
