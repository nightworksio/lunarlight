// The secrets a client keeps while a browser is away: the PKCE verifier and the state.

import { sha256, utf8 } from '@nightworksio/lunarlight-bytes';
import { base64url } from '@nightworksio/lunarlight-crypto';
import { inspectedAs, Secret } from '@nightworksio/lunarlight-secret';

import { Failure } from './failure.ts';

/**
 * The bytes a verifier and a state are drawn from: 32, as RFC 7636 asks of a verifier in section
 * 4.1, which base64url writes as 43 characters.
 */
export const DRAWN_BYTES = 32;

/** The most characters of a verifier (RFC 7636, section 4.1). */
export const MOST_VERIFIER_CHARS = 128;

/**
 * The most characters of a state. RFC 6749 sets none; one longer than this is no nonce but
 * something carried through the browser, which belongs in the client's own session.
 */
export const MOST_STATE_CHARS = 512;

/** Fills its bytes with random ones, or throws where it has none to give. */
export type Random = (bytes: Uint8Array<ArrayBuffer>) => void;

/** The host's source of random bytes. */
const HOST: Random = (bytes) => {
    crypto.getRandomValues(bytes);
};

/** {@link DRAWN_BYTES} drawn from `random`, or `unrandom` where it has none to give. */
function drawn(random: Random): Uint8Array {
    const bytes = new Uint8Array(DRAWN_BYTES);
    try {
        random(bytes);
    } catch {
        throw new Failure('unrandom');
    }
    return bytes;
}

/** `bytes` in base64url, where there are {@link DRAWN_BYTES} of them: `bad_setting` otherwise. */
function written(bytes: Uint8Array): Secret {
    if (bytes.length !== DRAWN_BYTES) {
        throw new Failure('bad_setting');
    }
    return Secret.of(base64url(bytes));
}

/**
 * The proof key a client keeps for one authorization code (RFC 7636): it sends the
 * {@link Verifier.challenge} with the browser, and the verifier itself with the code, so a code
 * that was intercepted cannot be exchanged by whoever intercepted it. It is a secret until the code
 * is exchanged, and is shown as one.
 */
export class Verifier {
    /** The verifier, for the token request that exchanges the code. */
    readonly secret: Secret;

    private constructor(secret: Secret) {
        this.secret = secret;
    }

    /** A verifier of {@link DRAWN_BYTES} drawn from `random`, the host's source where none is given. */
    static drawn(random: Random = HOST): Verifier {
        return Verifier.fromBytes(drawn(random));
    }

    /** The verifier that writes `bytes`, {@link DRAWN_BYTES} of them, in base64url, as RFC 7636 asks in section 4.1. */
    static fromBytes(bytes: Uint8Array): Verifier {
        return new Verifier(written(bytes));
    }

    /**
     * `text`, as a verifier: `bad_setting` where it is shorter than 43 or longer than
     * {@link MOST_VERIFIER_CHARS} characters, or holds a character other than an ASCII letter, a
     * digit, `-`, `.`, `_` or `~`.
     */
    static of(text: Secret): Verifier {
        if (!/^[A-Za-z0-9._~-]{43,128}$/.test(text.expose())) {
            throw new Failure('bad_setting');
        }
        return new Verifier(text);
    }

    /**
     * The challenge sent with the browser: the SHA-256 of the verifier in base64url, for the method
     * `S256`. The method `plain`, which sends the verifier itself, is not made here: it protects
     * nothing a challenge does not.
     */
    challenge(): string {
        return base64url(sha256(utf8(this.secret.expose())));
    }

    /** Its redaction: its JSON, and what Node's inspector prints. */
    toJSON(): object {
        return { secret: this.secret };
    }
}

inspectedAs(Verifier, 'Verifier', (one) => one.toJSON());

/**
 * The value a client sends with a browser and expects it back with, so that an answer it did not
 * ask for is refused (RFC 6749, section 10.12). It is compared in time that does not depend on
 * where two differ, and is shown as a secret.
 */
export class State {
    /** The state, for the URL it is sent in. */
    readonly secret: Secret;

    private constructor(secret: Secret) {
        this.secret = secret;
    }

    /** A state of {@link DRAWN_BYTES} drawn from `random`, the host's source where none is given, in base64url. */
    static drawn(random: Random = HOST): State {
        return State.fromBytes(drawn(random));
    }

    /** The state that writes `bytes`, {@link DRAWN_BYTES} of them, in base64url. */
    static fromBytes(bytes: Uint8Array): State {
        return new State(written(bytes));
    }

    /**
     * `text`, as a state the client keeps for itself: `bad_setting` where it is empty, longer than
     * {@link MOST_STATE_CHARS}, or holds a character outside printable ASCII and the space (RFC
     * 6749, appendix A.5).
     */
    static of(text: Secret): State {
        if (!/^[\x20-\x7e]{1,512}$/.test(text.expose())) {
            throw new Failure('bad_setting');
        }
        return new State(text);
    }

    /** Whether `returned` is this state. */
    is(returned: string): boolean {
        return this.secret.sameAs(Secret.of(returned));
    }

    /** Its redaction: its JSON, and what Node's inspector prints. */
    toJSON(): object {
        return { secret: this.secret };
    }
}

inspectedAs(State, 'State', (one) => one.toJSON());
