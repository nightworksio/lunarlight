// What every component's error holds: its kind, by the name it has in every language, and what it
// says.

import type { Message, Said, Says } from './said.ts';

/**
 * An error of a component: what went wrong, by the name it has in every language, and what it
 * says. Each component's error extends it with its own name, what it holds beside its kind, and
 * how it explains itself, so that what every error holds is written once.
 *
 * It is a class to extend, not a class a function makes: a declaration file names the type of a
 * class, and the type of a class a function returns only from the function's body. Its constructor
 * is one frame more in a stack trace, just above the component's own.
 */
export class KindedError<K extends string> extends Error implements Says {
    /** What went wrong, by the name it has in every language. */
    readonly kind: K;
    /** What it says, in no language. */
    readonly said: Said;
    readonly #told: Message;

    /** An error of `kind` that says `message`, `options` naming what caused it. */
    constructor(kind: K, message: Message, options?: ErrorOptions) {
        super(message.english, options);
        this.kind = kind;
        this.said = message.said;
        this.#told = message;
    }

    /**
     * What it says with its private arguments in it, which a problem's detail is written from. It
     * is no property, so neither JSON nor an inspector shows it.
     */
    protected get told(): Message {
        return this.#told;
    }
}

/** Every kind `said` has a message for, in the order it lists them: the order its crate declares. */
export function kindsOf<K extends string>(said: Readonly<Record<K, unknown>>): readonly K[] {
    return Object.keys(said) as K[];
}

/** What each kind `said` has a message for says, as a sentence without its full stop. */
export function saysOf<K extends string>(
    said: Readonly<Record<K, () => Message>>,
): (kind: K) => string {
    return (kind) => said[kind]().english;
}
