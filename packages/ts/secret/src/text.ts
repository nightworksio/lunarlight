import { Secret, inspectedAsRedacted } from './secret.ts';

/** One piece of a {@link SecretText}: plain text, or a secret. */
export type Segment = string | Secret;

/**
 * A text that may carry secrets, such as a URL or a header value.
 *
 * It is kept as its pieces rather than as one string, so showing it never has to find the secret
 * in it again: `Bot ` stays readable and the token after it is redacted, with nothing guessed. Its
 * string, its JSON and what Node's inspector prints are the plain pieces with each secret's
 * redaction between them, and the text with its values leaves only through
 * {@link SecretText.expose}.
 */
export class SecretText {
    /** The pieces of the text, in their order. */
    readonly segments: readonly Segment[];

    constructor(segments: readonly Segment[] = []) {
        this.segments = Object.freeze([...segments]);
    }

    /** The text with nothing in it, to be added to. */
    static empty(): SecretText {
        return new SecretText();
    }

    /** The text `value` is: plain where it is a text, a secret where it is a secret. */
    static of(value: string | Secret | SecretText): SecretText {
        return value instanceof SecretText ? value : new SecretText([value]);
    }

    /** The text followed by the plain `text`. */
    then(text: string): SecretText {
        return new SecretText([...this.segments, text]);
    }

    /** The text followed by `secret`. */
    thenSecret(secret: Secret): SecretText {
        return new SecretText([...this.segments, secret]);
    }

    /** The text with every secret's value, for the code that sends it and nothing else. */
    expose(): string {
        return this.segments
            .map((segment) => (segment instanceof Secret ? segment.expose() : segment))
            .join('');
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

inspectedAsRedacted(SecretText);
