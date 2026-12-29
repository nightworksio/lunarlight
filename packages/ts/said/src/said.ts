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

    /**
     * Keeps `given` frozen, so that what a caller changes afterwards, such as an argument's
     * marking, changes nothing a sentence was checked for. A list that is frozen to its arguments,
     * as another `Said`'s is, is kept as it is; any other is copied.
     */
    constructor(id: string, given: readonly Given[] = []) {
        this.id = id;
        this.#given =
            Object.isFrozen(given) && given.every((one) => Object.isFrozen(one))
                ? given
                : Object.freeze(given.map((one) => Object.freeze({ ...one })));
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
     * The same, with each text, and each of a list, as `held` answers it, whoever may see it, and
     * those of a nested message: for whoever keeps what was said and has to withhold from it what
     * was in a text.
     */
    withTexts(held: (text: string) => string): Said {
        return this.#each((argument) => {
            switch (argument.kind) {
                case 'text':
                case 'phrase':
                    return { kind: argument.kind, value: held(argument.value) };
                case 'list':
                    return { kind: 'list', value: argument.value.map((one) => held(one)) };
                case 'said':
                    return { kind: 'said', value: argument.value.withTexts(held) };
                default:
                    return argument;
            }
        });
    }

    /**
     * The same with every value withheld, a nested message's too, but a name, which is one of the
     * program's own words and no value.
     */
    withoutValues(): Said {
        return this.#each((argument) => {
            switch (argument.kind) {
                case 'name':
                    return argument;
                case 'said':
                    return { kind: 'said', value: argument.value.withoutValues() };
                default:
                    return { kind: 'withheld' };
            }
        });
    }

    /** The same with each argument as `made` answers it. */
    #each(made: (argument: Argument) => Argument): Said {
        const given = this.#given.map((one) => ({ ...one, argument: made(one.argument) }));
        return new Said(this.id, given);
    }

    /**
     * Whether whoever reads the message may see all of it: no argument is private or withheld, a
     * nested message's neither.
     */
    isOpen(): boolean {
        return this.#given.every(
            ({ marking, argument }) =>
                marking === 'public' &&
                argument.kind !== 'withheld' &&
                (argument.kind !== 'said' || argument.value.isOpen()),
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

    /**
     * What was said as the fields of a line of a log, or the attributes of a span, for whoever
     * reads the message: `message.id`, and each public argument as `message.arguments.` and its
     * name, in the order they were given. A message within it is written the same way under its own
     * name, as `message.arguments.fault.id`. A private argument is left out, and so is one that is
     * withheld, so that a field never stands for a value a reader may not see.
     */
    fields(): [string, Field][] {
        const fields: [string, Field][] = [];
        gather(this, ROOT, fields);
        return fields;
    }
}

/**
 * The value of a field of a line of a log, or of an attribute of a span, written as the JSON of what
 * was said writes the argument it is of: a text, a whole number every reader holds exactly, or a
 * list of texts.
 */
export type Field = string | number | readonly string[];

/** Where every field of what was said stands, under the name a problem's document gives the same. */
const ROOT = 'message.';

/** Each field of `said` under `under`, into `into`: its id, then each public argument. */
function gather(said: Said, under: string, into: [string, Field][]): void {
    into.push([`${under}id`, said.id]);
    for (const { name, marking, argument } of said.given) {
        if (marking === 'private' || argument.kind === 'withheld') {
            continue;
        }
        const key = `${under}arguments.${name}`;
        if (argument.kind === 'said') {
            gather(argument.value, `${key}.`, into);
        } else {
            into.push([key, fieldOf(argument)]);
        }
    }
}

/** `argument`, a message in it as its reader may see it. */
function shownArgument(argument: Argument): Argument {
    return argument.kind === 'said' ? { kind: 'said', value: argument.value.shown() } : argument;
}

/** `argument` as the value JSON writes. */
function valueOf(argument: Argument): unknown {
    switch (argument.kind) {
        case 'withheld':
            return null;
        case 'said':
            return argument.value;
        default:
            return fieldOf(argument);
    }
}

/**
 * `argument`, which is no message and is not withheld, as the value JSON writes and a field holds: a
 * whole number past what every reader holds exactly as its digits, and a length of time as ISO 8601
 * writes it in seconds.
 */
function fieldOf(argument: Exclude<Argument, { kind: 'said' } | { kind: 'withheld' }>): Field {
    switch (argument.kind) {
        case 'whole':
        case 'bytes': {
            const near = Number(argument.value);
            return Number.isSafeInteger(near) ? near : String(argument.value);
        }
        case 'lasting':
            return `PT${argument.value / 1000}S`;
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

/**
 * A message with no private argument, however deep: one that leaves the program in English as it
 * is, such as what a problem's document says to whoever called.
 *
 * The English of a {@link Message} holds its private arguments too, and a text cannot be told from
 * the values in it afterwards. So what writes the English for a stranger takes a sentence, which a
 * message is not.
 */
export class Sentence extends Message {
    /** What was said. That it is kept here too makes a message none, to the checker as well. */
    readonly #open: Said;

    /** @throws TypeError where an argument is private or withheld, a nested message's too */
    constructor(id: string, english: string, given: readonly Given[] = []) {
        super(id, english, given);
        if (!this.said.isOpen()) {
            throw new TypeError(
                `${id} has a private argument, so it is no sentence for a stranger`,
            );
        }
        this.#open = this.said;
    }

    /** What was said, all of which its reader may see. */
    open(): Said {
        return this.#open;
    }
}

/** What a person is told of: its message, or its text, is the English of what it said. */
export interface Says {
    /** What it says, in no language. */
    readonly said: Said;
}

/**
 * What `error` says, as a message, for an error that says it within one of its own: under the id it
 * has, so that a language says both.
 */
export function messageOf(error: Error & Says): Message {
    return new Message(error.said.id, error.message, error.said.given);
}
