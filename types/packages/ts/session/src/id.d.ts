import { type Random } from '../../bytes/src/index.ts';
import { Secret, type SecretTextLike } from '../../secret/src/index.ts';
import { Form } from './site.ts';
/**
 * The random bytes of a session's id: 256 bits, written in 43 characters of base64url, so an id is
 * guessed by no one and its key cannot be worked back to it.
 */
export declare const ID_BYTES = 32;
/** How a kept key is written before its hex digits. */
export declare const KEY_PREFIX = "sha256:";
/**
 * A session's id, as the cookie carries it: {@link ID_BYTES} random bytes in base64url, and nothing
 * else, so there is nothing in it to read or to forge, and a session is ended by removing its key
 * from the store.
 *
 * It is a `Secret`: printing, inspecting and encoding it write the redaction and never the id. It
 * leaves only through `expose`, where the caller writes it into the cookie.
 */
export declare class SessionId extends Secret {
    private constructor();
    /**
     * A new id, its bytes drawn from `random`, the host's own where none is given: one is drawn at
     * every sign-in and at every change of the session's rights, and nothing a browser presents is
     * ever taken as one. Refused as `unrandom` where `random` had no bytes to give.
     */
    static draw(random?: Random): SessionId;
    /** The key the store keeps the session under. */
    key(): SessionKey;
}
/**
 * The token a session's forms carry: {@link ID_BYTES} random bytes in base64url, drawn as an id is
 * and apart from it, which a request that says nothing of where it was sent from carries back, in a
 * form's hidden field or a header a page's script sends.
 *
 * It is no id, and names no session. It is a `Secret`: printing, inspecting and encoding it write
 * the redaction and never the token. It leaves only through `expose`, where the caller writes it
 * into the session's record or a page.
 */
export declare class FormToken extends Secret {
    private constructor();
    /**
     * A new token, its bytes drawn from `random`, the host's own where none is given, at the
     * session's beginning and wherever its id is drawn anew. Refused as `unrandom` where `random`
     * had no bytes to give.
     */
    static draw(random?: Random): FormToken;
    /**
     * The token a session's record keeps, as the store gave it back. An empty one is none, and no
     * request carries it back.
     */
    static kept(token: string): FormToken;
    /** The token, and the one a request carried back, where it carried one, for `CrossSite.check`. */
    form(presented?: SecretTextLike | null): Form;
}
/**
 * The key a session is kept under: the SHA-256 of its id, written {@link KEY_PREFIX} and 64
 * lowercase hex digits.
 *
 * A copy of the store, or a log of its keys, names no session a browser could present. It prints
 * as it is written: it is no credential. Two are compared in constant time.
 */
export declare class SessionKey {
    #private;
    private constructor();
    /**
     * The key of the id `presented`, as a cookie carried it: the SHA-256 of its UTF-8, whatever it
     * is, so an id the store does not hold is looked up and found missing, and never begun.
     */
    static of(presented: string): SessionKey;
    /** The key `written` names, as `toString` writes one; refused as `bad_key` where it is not so. */
    static read(written: string): SessionKey;
    /** Its 64 lowercase hex digits, without the prefix. */
    hex(): string;
    /** Whether the two are the same key, compared in constant time. */
    equals(other: SessionKey): boolean;
    /** `sha256:` and the hex digits. */
    toString(): string;
    /** As `toString` writes it: a key is no secret. */
    toJSON(): string;
}
