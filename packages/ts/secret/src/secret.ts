import { utf8 } from '@nightworksio/lunarlight-bytes';

/**
 * What is shown in place of a secret's value.
 *
 * One spelling for the whole of Lunarlight, so a reader of a log, a recorded exchange or an error's
 * detail learns one marker, and a scan for it finds every place a value was taken out.
 */
export const REDACTED = '[REDACTED]';

/**
 * What a named secret is shown opening with, its name and a `]` following. It is {@link REDACTED}
 * without its closing bracket, so a search for `[REDACTED` finds both.
 */
const NAMED = '[REDACTED:';

/**
 * A secret's value, with the name its configuration gives it where it has one.
 *
 * Its string, its JSON and what Node's inspector prints are its redaction, `[REDACTED]`, or
 * `[REDACTED:NAME]` where it has a name. The value is held in a private field, so nothing that
 * walks an object's properties reaches it: not `Object.entries`, not `structuredClone`, and not the
 * inspector told to show what is hidden or to pass over what a class says of itself. The value
 * leaves through {@link Secret.expose} and nothing else.
 */
export class Secret {
    readonly #value: string;
    /**
     * The name the configuration gives it, where it has one. It is shown wherever the value would
     * be, so it is never a part of the secret itself.
     */
    readonly name: string | undefined;

    /**
     * The secret `name` where there is a name, and one with no name where there is none, whose
     * value is `value`, as the Rust crate's `Secret::named_if` makes one. A value made from another
     * secret keeps that secret's name this way, so whatever shows it names the secret it came from.
     */
    constructor(value: string, name?: string) {
        this.#value = value;
        this.name = name;
    }

    /** A secret with no name: a key made in this process, or one whose name would say nothing. */
    static of(value: string): Secret {
        return new Secret(value);
    }

    /** The secret `name`, whose value is `value`. */
    static named(name: string, value: string): Secret {
        return new Secret(value, name);
    }

    /**
     * The value, for the code that sends it and nothing else.
     *
     * This is the only way out. Whatever is done with what it answers, writing it to a log
     * included, is done by a caller that wrote `expose`.
     */
    expose(): string {
        return this.#value;
    }

    /** How it is shown wherever a value would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
    redacted(): string {
        return redaction(this.name);
    }

    /**
     * Whether `other` has the same name and the same value. Every byte of the values is compared
     * whatever the first difference, so the time taken says nothing of where they differ.
     */
    sameAs(other: Secret): boolean {
        return this.name === other.name && same(utf8(this.#value), utf8(other.#value));
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

/** How a secret named `name` is shown: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
export function redaction(name: string | undefined): string {
    return name === undefined ? REDACTED : `${NAMED}${name}]`;
}

/** Whether `one` and `other` are the same, comparing every byte whatever the first difference. */
export function same(one: Uint8Array, other: Uint8Array): boolean {
    let differs = one.length ^ other.length;
    one.forEach((byte, at) => {
        differs |= byte ^ Number(other[at]);
    });
    return differs === 0;
}

/**
 * Makes what Node's inspector prints for an instance of `type` its redaction. It is set on the
 * prototype rather than written in the class, since a declaration file cannot name a member whose
 * name is a symbol made at run time. A package's own type that shows itself as `redacted()` is
 * inspected through it too.
 */
export function inspectedAsRedacted(type: { readonly prototype: { redacted(): string } }): void {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(this: { redacted(): string }): string {
            return this.redacted();
        },
    });
}

/** What Node's inspector is handed to inspect what a hook answers. */
type Inspect = (value: unknown, options: object) => string;

/**
 * Makes what Node's inspector prints for an instance of `type` its `name` and what `view` makes of
 * it, in place of what it holds: its JSON, most often, in which every credential is a redaction.
 * A type that holds a credential, or what may be one, keeps it in a private field, which nothing
 * that walks an object's properties reaches, so this hook is what decides what a log of one shows,
 * and every package that shows a type of its own sets it through here.
 *
 * It is set on the prototype rather than written in the class, since a declaration file cannot
 * name a member whose name is a symbol made at run time.
 */
export function inspectedAs<T>(
    type: { readonly prototype: T },
    name: string,
    view: (value: T) => object,
): void {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(this: T, _depth: number, options: object, inspect: Inspect): string {
            return `${name} ${inspect(view(this), options)}`;
        },
    });
}

inspectedAsRedacted(Secret);
