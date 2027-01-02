import { byteLength } from '@nightworksio/lunarlight-shared';

import type { Bound, Carried } from './bound.ts';
import { REDACTED, Secret, inspectedAsRedacted } from './secret.ts';
import { urlWithoutCredentials } from './withheld.ts';

/** One piece of a {@link SecretText}: plain text, or a secret. */
export type Segment = string | Secret;

/**
 * What a text that may carry secrets is handed over as: plain, a secret, or a text with secrets in
 * it. A package that takes a URL, a header value or an address takes this and holds it as
 * {@link SecretText.of} holds it, so a caller passes a credential as the secret it already is and
 * every package names the one union the same way.
 */
export type SecretTextLike = string | Secret | SecretText;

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
    static of(value: SecretTextLike): SecretText {
        return value instanceof SecretText ? value : new SecretText([value]);
    }

    /**
     * The text followed by the plain `text`.
     *
     * It is not named `then`: an object with a `then` method is taken for a promise, and an `await`
     * of one waits for an answer it never gives.
     */
    and(text: string): SecretText {
        return new SecretText([...this.segments, text]);
    }

    /** The text followed by `secret`. */
    andSecret(secret: Secret): SecretText {
        return new SecretText([...this.segments, secret]);
    }

    /**
     * The text with every secret's value, for the code that sends it and nothing else.
     *
     * What it answers is plain text, held to no host: a bound secret in the text has left its
     * binding where the text is exposed by hand, as {@link Secret.expose} says.
     */
    expose(): string {
        return this.segments
            .map((segment) => (segment instanceof Secret ? segment.expose() : segment))
            .join('');
    }

    /** The text with every secret redacted. */
    redacted(): string {
        return this.redactedWith((secret) => secret.redacted());
    }

    /**
     * The text with what `standIn` answers for each secret written in its place, and every plain
     * piece as it is.
     *
     * {@link SecretText.redacted} writes each secret as it redacts itself, by its name where it has
     * one. A text shown where a name would mislead, or where nothing of a secret may stand, writes
     * its own stand-in: the bare marker, or nothing at all. Whatever `standIn` answers is written,
     * so one that hands back a secret's value writes it, and says so with the `expose` it calls.
     */
    redactedWith(standIn: (secret: Secret) => string): string {
        return this.segments
            .map((segment) => (segment instanceof Secret ? standIn(segment) : segment))
            .join('');
    }

    /**
     * The text of a URL as a log or an error shows it: each secret as the bare marker, and then
     * every place a URL can carry a credential in withheld, as {@link withoutCredentials} withholds
     * them. The whole query goes, the login in front of the host, a fragment of parameters and a
     * path segment that is a key.
     *
     * A piece is plain because the caller called it so, and a URL is where a credential is called
     * so by mistake. So a type that holds a URL shows it by this, and {@link SecretText.redacted},
     * which writes every plain piece as it is, is for a text that is no URL. No secret is written
     * by its name: `API_TOKEN` in a path would read as announcing the segment after it. The text is
     * read as a URL whatever it looks like, so one without its scheme loses the same places.
     */
    withoutCredentials(): string {
        return urlWithoutCredentials(this.redactedWith(() => REDACTED));
    }

    /** The secrets of the text, in their order. */
    secrets(): Secret[] {
        return this.segments.filter((segment) => segment instanceof Secret);
    }

    /**
     * The bound secrets of the text, each by its name and its hosts alone, in their order: what a
     * request keeps of a text it writes out as a body, so that the body is held to where its
     * secrets may go.
     */
    carried(): Carried[] {
        return this.secrets().flatMap((secret) => secret.carried() ?? []);
    }

    /**
     * Where the whole text may be sent: what every bound secret in it lets through, narrowed
     * ({@link Bound.narrowed}) to what all of them do. Nothing where none of its secrets is bound,
     * and the text may go anywhere.
     *
     * It is the binding of a secret made from the whole text, as {@link SecretText.whole} and
     * {@link SecretText.derived} make one.
     */
    bound(): Bound | undefined {
        const [first, ...rest] = this.carried().map((carried) => carried.bound);
        return rest.reduce((held, next) => held?.narrowed(next), first);
    }

    /**
     * The whole text as one secret: its plain pieces and the values of its secrets, under the name
     * and held to the hosts that {@link SecretText.derived} gives what is made from it.
     *
     * It is for a text no part of which may be shown, such as an address whose path is a credential
     * too.
     */
    whole(): Secret {
        return this.derived(this.expose());
    }

    /**
     * A secret whose value is `value`, made from the whole text, such as a URL spelled again. It is
     * held to the hosts every bound secret of the text may go to, so what is made from the text
     * goes where the text may ({@link SecretText.bound}) and nowhere else.
     *
     * It keeps the name of the one bound secret of the text, so that a refusal still says which
     * secret it is, and where none is bound the name of the one secret. Of several, no one name is
     * the right one, and it has none. When a secret of the text expires is not kept, as
     * {@link Secret.derived} does not keep it.
     */
    derived(value: string): Secret {
        const bound = this.bound();
        const naming = bound === undefined ? this.secrets() : this.carried();
        const made = new Secret(value, naming.length === 1 ? naming[0]?.name : undefined);
        return bound === undefined ? made : made.boundTo(bound);
    }

    /**
     * Whether any piece of the text is a secret, whatever its value.
     *
     * It is what a guard asks before a text leaves in clear, and what decides whether a text made
     * from this one is held as a secret too. An empty secret is a secret all the same: what it is
     * was the caller's to say.
     */
    holdsSecret(): boolean {
        return this.segments.some((segment) => segment instanceof Secret);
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

/**
 * `text` with the value of each of `secrets` replaced by what `standIn` answers for it, wherever it
 * stands, as the Rust crate's `without_secrets` takes them out.
 *
 * It is for a text that was never held in pieces, such as a client's account of a failure that
 * quotes the URL it failed on, or a recording of what was sent: the secrets known to be in it are
 * found again by their values. A secret whose value is empty stands everywhere and in nothing, and
 * is passed over.
 *
 * Where values overlap in the text, two secrets or one secret twice, the run they cover together is
 * taken out whole as one stand-in, so no end of either is left in clear. It is the stand-in of the
 * longest of them, counted in bytes of UTF-8 as Rust counts it, so a secret that holds another is
 * named as itself; of two as long, the one handed over first. Values that only touch are each taken
 * out on their own.
 *
 * The text is read once, a code point at a time as Rust reads it, and what `standIn` answers is
 * written as it is, with no `$` in it read as a pattern, and never read again: a value that stands
 * in a stand-in, such as `E` in `[REDACTED]`, is not taken out of it.
 */
export function withoutSecrets(
    text: string,
    secrets: Iterable<Secret>,
    standIn: (secret: Secret) => string,
): string {
    const sorted = [...secrets]
        .filter((secret) => secret.expose() !== '')
        .map((secret) => ({ secret, bytes: byteLength(secret.expose()) }))
        .sort((one, other) => other.bytes - one.bytes)
        .map(({ secret }) => secret);
    // The stand-in of the secret at `rank` in `sorted`, which is always one of them.
    const standing = (rank: number): string =>
        sorted
            .slice(rank, rank + 1)
            .map((secret) => standIn(secret))
            .join('');
    let said = '';
    // The run being taken out: where it ends, and the place in `sorted` of the one it stands in
    // for.
    let open: { end: number; rank: number } | undefined;
    let at = 0;
    for (const character of text) {
        if (open !== undefined && at >= open.end) {
            said += standing(open.rank);
            open = undefined;
        }
        // Sorted longest first, the first value that starts here reaches furthest and is the one
        // to name.
        const rank = sorted.findIndex((secret) => text.startsWith(secret.expose(), at));
        const secret = sorted[rank];
        if (secret === undefined) {
            said += open === undefined ? character : '';
        } else {
            const end = Math.max(open?.end ?? 0, at + secret.expose().length);
            open = { end, rank: Math.min(open?.rank ?? rank, rank) };
        }
        at += character.length;
    }
    return open === undefined ? said : said + standing(open.rank);
}
