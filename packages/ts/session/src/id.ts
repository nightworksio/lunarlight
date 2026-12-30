// A session's id, which the browser holds, and the key it is kept under, which the store holds; and
// the token its forms carry.

import { isLowerHex } from '@nightworksio/lunarlight-bytes';
import { HOST_RANDOM, type Random, sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { fromHex, hex } from '@nightworksio/lunarlight-encoding';
import { base64url } from '@nightworksio/lunarlight-crypto';
import { Secret, type SecretTextLike, inspectedAs, same } from '@nightworksio/lunarlight-secret';

import { SessionError } from './error.ts';
import { Form } from './site.ts';
import { drawn, handed, keyed } from './wasm.ts';

/**
 * The random bytes of a session's id: 256 bits, written in 43 characters of base64url, so an id is
 * guessed by no one and its key cannot be worked back to it.
 */
export const ID_BYTES = 32;

/** How a kept key is written before its hex digits. */
export const KEY_PREFIX = 'sha256:';

/** The bytes of a SHA-256 digest, which a key is. */
const DIGEST_BYTES = 32;

/**
 * A session's id, as the cookie carries it: {@link ID_BYTES} random bytes in base64url, and nothing
 * else, so there is nothing in it to read or to forge, and a session is ended by removing its key
 * from the store.
 *
 * It is a `Secret`: printing, inspecting and encoding it write the redaction and never the id. It
 * leaves only through `expose`, where the caller writes it into the cookie.
 */
export class SessionId extends Secret {
    private constructor(id: string) {
        super(id);
    }

    /**
     * A new id, its bytes drawn from `random`, the host's own where none is given: one is drawn at
     * every sign-in and at every change of the session's rights, and nothing a browser presents is
     * ever taken as one. Refused as `unrandom` where `random` had no bytes to give.
     */
    static draw(random: Random = HOST_RANDOM): SessionId {
        const asked = handed();
        if (asked !== undefined) {
            return new SessionId(drawn(asked, ID_BYTES, random));
        }
        return new SessionId(drawn64(random));
    }

    /** The key the store keeps the session under. */
    key(): SessionKey {
        return SessionKey.of(this.expose());
    }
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
export class FormToken extends Secret {
    private constructor(token: string) {
        super(token);
    }

    /**
     * A new token, its bytes drawn from `random`, the host's own where none is given, at the
     * session's beginning and wherever its id is drawn anew. Refused as `unrandom` where `random`
     * had no bytes to give.
     */
    static draw(random: Random = HOST_RANDOM): FormToken {
        return new FormToken(drawn64(random));
    }

    /**
     * The token a session's record keeps, as the store gave it back. An empty one is none, and no
     * request carries it back.
     */
    static kept(token: string): FormToken {
        return new FormToken(token);
    }

    /** The token, and the one a request carried back, where it carried one, for `CrossSite.check`. */
    form(presented?: SecretTextLike | null): Form {
        return new Form(this, presented);
    }
}

/** {@link ID_BYTES} bytes drawn from `random`, in base64url; refused as `unrandom` where none are. */
function drawn64(random: Random): string {
    const bytes = new Uint8Array(ID_BYTES);
    try {
        random(bytes);
    } catch (error) {
        throw new SessionError('unrandom', String(error));
    }
    const written = base64url(bytes);
    bytes.fill(0);
    return written;
}

/**
 * The key a session is kept under: the SHA-256 of its id, written {@link KEY_PREFIX} and 64
 * lowercase hex digits.
 *
 * A copy of the store, or a log of its keys, names no session a browser could present. It prints
 * as it is written: it is no credential. Two are compared in constant time.
 */
export class SessionKey {
    readonly #digest: Uint8Array;

    private constructor(digest: Uint8Array) {
        this.#digest = digest;
    }

    /**
     * The key of the id `presented`, as a cookie carried it: the SHA-256 of its UTF-8, whatever it
     * is, so an id the store does not hold is looked up and found missing, and never begun.
     */
    static of(presented: string): SessionKey {
        const asked = handed();
        if (asked !== undefined) {
            return SessionKey.#written(keyed(asked, { presented }));
        }
        return new SessionKey(sha256(utf8(presented)));
    }

    /** The key `written` names, as `toString` writes one; refused as `bad_key` where it is not so. */
    static read(written: string): SessionKey {
        const asked = handed();
        if (asked !== undefined) {
            return SessionKey.#written(keyed(asked, { written }));
        }
        return SessionKey.#written(written);
    }

    /** The key `written` names; refused as `bad_key` where it is not so. */
    static #written(written: string): SessionKey {
        const digits = written.slice(KEY_PREFIX.length);
        const digest =
            written.startsWith(KEY_PREFIX) && isLowerHex(digits) ? fromHex(digits) : undefined;
        if (digest?.length !== DIGEST_BYTES) {
            throw new SessionError('bad_key');
        }
        return new SessionKey(digest);
    }

    /** Its 64 lowercase hex digits, without the prefix. */
    hex(): string {
        return hex(this.#digest);
    }

    /** Whether the two are the same key, compared in constant time. */
    equals(other: SessionKey): boolean {
        return same(this.#digest, other.#digest);
    }

    /** `sha256:` and the hex digits. */
    toString(): string {
        return KEY_PREFIX + this.hex();
    }

    /** As `toString` writes it: a key is no secret. */
    toJSON(): string {
        return this.toString();
    }
}

// Node's inspector shows a key as the crate's `Debug` does: a key is no secret, and a private field
// shows nothing.
inspectedAs(SessionKey, 'SessionKey', (key) => ({ key: key.toString() }));
