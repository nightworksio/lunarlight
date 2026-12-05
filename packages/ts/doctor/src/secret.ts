/** What stands in place of a secret wherever one would be shown. */
export const REDACTED = '[REDACTED]';

/**
 * A value that is never shown: its string, its JSON and what Node's inspector prints are its
 * redaction, `[REDACTED]`, or `[REDACTED:NAME]` for a secret that has a name.
 *
 * The value is held in a private field, so nothing that walks an object's properties reaches it.
 * The name is the one the configuration gives the secret, and never a part of the secret itself.
 */
export class Secret {
    readonly #value: string;
    /** The name the configuration gives it, where it has one. */
    readonly name: string | undefined;

    constructor(value: string, name?: string) {
        this.#value = value;
        this.name = name;
    }

    /** The value, for the code that sends it and for nothing that shows it. */
    expose(): string {
        return this.#value;
    }

    /** The redaction. */
    toString(): string {
        return this.name === undefined ? REDACTED : `[REDACTED:${this.name}]`;
    }

    /** The redaction. */
    toJSON(): string {
        return this.toString();
    }
}

/** One piece of a {@link SecretText}: plain text, or a secret. */
export type Segment = string | Secret;

/**
 * A text that may carry secrets, such as a URL or a header value, kept as its pieces so that showing
 * it never has to find the secret in it again: `Bot ` stays readable and the token after it is
 * redacted, with nothing guessed.
 */
export class SecretText {
    /** The pieces of the text, in their order. */
    readonly segments: readonly Segment[];

    constructor(segments: readonly Segment[] = []) {
        this.segments = Object.freeze([...segments]);
    }

    /** The text followed by the plain `text`. */
    then(text: string): SecretText {
        return new SecretText([...this.segments, text]);
    }

    /** The text followed by `secret`. */
    thenSecret(secret: Secret): SecretText {
        return new SecretText([...this.segments, secret]);
    }

    /** The text with every secret redacted. */
    redacted(): string {
        return this.segments.map(String).join('');
    }

    /** The redacted text. */
    toString(): string {
        return this.redacted();
    }

    /** The redacted text. */
    toJSON(): string {
        return this.redacted();
    }
}

// What Node's inspector prints for either is its redaction. It is set here rather than in the
// classes, since a declaration file cannot name a member whose name is a symbol made at run time.
for (const type of [Secret, SecretText]) {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(this: Secret | SecretText): string {
            return this.toString();
        },
    });
}
