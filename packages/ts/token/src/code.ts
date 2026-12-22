// One-time codes: a few digits a person types from a mail, kept as a keyed hash of what they are
// for, whose they are and the digits.

import {
    type Bytes,
    type Random,
    isLowerHex,
    longerThan,
    utf8,
    wellFormed,
} from '@nightworksio/lunarlight-bytes';
import { fromHex, hex } from '@nightworksio/lunarlight-encoding';
import type { SharedKey } from '@nightworksio/lunarlight-crypto';
import { hmac, hmacHolds } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret, inspectedAs, inspectedAsRedacted, same } from '@nightworksio/lunarlight-secret';

import { FEWEST_DIGITS, MOST_DIGITS, MOST_SUBJECT_BYTES } from './bounds.ts';
import { TokenError } from './error.ts';
import { name } from './format.ts';
import { strong } from './signing.ts';
import { drawn } from './token.ts';
import { codeHolds, codeKept, codeMinted, handed } from './wasm.ts';

/**
 * What a code's HMAC is made over before its purpose: a tag made with the same key for a token, or
 * for another protocol, does not pass for a code's.
 */
export const CODE_LABEL = 'lunarlight-token-code\n';

/** The digits of a code unless the caller asks for more: one in a million is guessed. */
export const DIGITS = 6;

/** How a kept code is written before its hex digits. */
export const KEPT_PREFIX = 'hmac-sha256:';

/** The random bytes drawn for each try at a code: a 64-bit number, of which codes are remainders. */
export const DRAWN_BYTES = 8;

/**
 * How many draws a code is tried from before none is made. A draw is put back only where it falls
 * in the last, partial run of the remainders, so a source that gives four such in a row repeats
 * itself.
 */
export const MOST_DRAWS = 4;

/** How many numbers eight bytes write. */
const DRAWABLE = 2n ** 64n;

/** The bytes of an HMAC-SHA-256: as many as a SHA-256 digest has. */
const TAG_BYTES = 32;

/**
 * A code, which lets whoever types it in for as long as the caller keeps it. It never prints, and
 * leaves only through `expose`, where the caller writes it into the mail it is sent in.
 */
export class Code {
    readonly #secret: Secret;

    /** @internal */
    constructor(code: string) {
        this.#secret = new Secret(code);
    }

    /** The code's digits, to write into the mail it is sent in. */
    expose(): string {
        return this.#secret.expose();
    }

    /** The redaction. */
    redacted(): string {
        return this.#secret.redacted();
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

inspectedAsRedacted(Code);

/** The tag a kept code holds, for `Codes.holds`; set by `KeptCode` itself. */
let tagOf: (kept: KeptCode) => Uint8Array<ArrayBuffer>;

/**
 * What an application keeps of a code: the HMAC-SHA-256 of it, its purpose and its subject, written
 * `hmac-sha256:` and 64 lowercase hex digits. Without the key it opens nothing, so it prints as it
 * is written; two are compared in constant time.
 */
export class KeptCode {
    /** The HMAC's 32 bytes, decoded once where it is made or read. */
    readonly #tag: Uint8Array<ArrayBuffer>;

    static {
        tagOf = (kept) => kept.#tag;
    }

    /** @internal */
    constructor(tag: Uint8Array<ArrayBuffer>) {
        this.#tag = tag;
    }

    /**
     * The kept code `written` names, as `toString` writes one; refused as `bad_kept` where it is
     * not `hmac-sha256:` and 64 lowercase hex digits.
     */
    static read(written: string): KeptCode {
        const digits = written.slice(KEPT_PREFIX.length);
        const tag =
            written.startsWith(KEPT_PREFIX) && isLowerHex(digits) ? fromHex(digits) : undefined;
        if (tag?.length !== TAG_BYTES) {
            throw new TokenError('bad_kept');
        }
        return new KeptCode(tag);
    }

    /** Whether the two are the same kept code, compared in constant time. */
    equals(other: KeptCode): boolean {
        return same(this.#tag, other.#tag);
    }

    /** `hmac-sha256:` and the hex digits. */
    toString(): string {
        return KEPT_PREFIX + hex(this.#tag);
    }

    /** As `toString` writes it. */
    toJSON(): string {
        return this.toString();
    }
}

inspectedAs(KeptCode, 'KeptCode', (kept) => ({ kept: kept.toString() }));

/** A code that was minted, with what the application keeps of it. */
export interface MintedCode {
    /** The code, which goes to its holder and is kept by no one else. */
    readonly code: Code;
    /** What the application keeps in its place. */
    readonly kept: KeptCode;
}

/**
 * The codes an application mints and checks under one shared key, of `DIGITS` digits unless it
 * asks for more. The key is the one secret of a code: whoever holds it can work out the kept form
 * of every code, so it is at least `FEWEST_KEY_BYTES` long, as a token's is.
 *
 * A guess of six digits comes right once in a million. A code carries no time and no count, as
 * nothing here keeps a store: the caller keeps the kept code minutes, takes it out at its first
 * hold, and counts the tries per purpose and subject across every code it mints for them.
 */
export class Codes {
    readonly #key: SharedKey;
    readonly #digits: number;

    private constructor(key: SharedKey, digits: number) {
        this.#key = key;
        this.#digits = digits;
    }

    /** Codes of `DIGITS` digits under `key`; refused as `weak_key` where it is too short. */
    static of(key: SharedKey): Codes {
        return new Codes(strong(key), DIGITS);
    }

    /** The same codes, of `digits` digits; refused as `bad_digits` outside 6 to 10. */
    digits(digits: number): Codes {
        if (!(Number.isInteger(digits) && digits >= FEWEST_DIGITS && digits <= MOST_DIGITS)) {
            throw new TokenError('bad_digits');
        }
        return new Codes(this.#key, digits);
    }

    /** How many digits a code has. */
    length(): number {
        return this.#digits;
    }

    /**
     * A code for `purpose` and `subject`, its digits drawn from `random`, the host's own where none
     * is given, and what the application keeps of it.
     *
     * Each draw is `DRAWN_BYTES` bytes read as a big-endian number, and the code its remainder by
     * ten to the power of the digits, with its leading zeros. A draw in the last, shorter run of
     * the remainders is put back, so every code is as likely as any other. Refused as
     * `bad_purpose` and `bad_subject` as `kept` says, and as `unrandom` where `random` had no bytes
     * to give, or gave `MOST_DRAWS` that were put back.
     */
    async mint(purpose: string, subject: string, random?: Random): Promise<MintedCode> {
        const module = handed();
        if (module !== undefined) {
            const minted = await codeMinted(
                module,
                this.#key,
                this.#digits,
                purpose,
                subject,
                random,
            );
            return { code: new Code(minted.code), kept: KeptCode.read(minted.kept) };
        }
        asked(purpose, subject);
        const code = new Code(this.#drawn(random));
        const kept = await this.kept(purpose, subject, code.expose());
        return { code, kept };
    }

    /**
     * What is kept of `code` for `purpose` and `subject`: the HMAC-SHA-256 under the key of
     * `CODE_LABEL`, the purpose, a line feed, the code, a line feed and the subject's UTF-8.
     * Refused as `bad_purpose` where the purpose is not a name, `bad_subject` where the subject is
     * empty or longer than `MOST_SUBJECT_BYTES`, `bad_code` where `code` is not as many ASCII
     * digits as these codes have, and `crypto` where the HMAC came back of another length than a
     * SHA-256 digest: no tag is made up in its place.
     */
    async kept(purpose: string, subject: string, code: string): Promise<KeptCode> {
        const module = handed();
        if (module !== undefined) {
            return KeptCode.read(
                await codeKept(module, this.#key, this.#digits, purpose, subject, code),
            );
        }
        asked(purpose, subject);
        if (!this.#fits(code)) {
            throw new TokenError('bad_code');
        }
        const tag = await hmac(this.#key, 'SHA-256', message(purpose, subject, code));
        if (tag.length !== TAG_BYTES) {
            throw new TokenError('crypto');
        }
        return new KeptCode(tag);
    }

    /**
     * Whether `presented` is the code `kept` keeps for `purpose` and `subject`, checked by the HMAC
     * itself in constant time, so a fault in working it out holds nothing. A presented code that is not as many ASCII digits as these codes have holds
     * nothing and is no error: it is what a person typed. Refused as `bad_purpose` and
     * `bad_subject` as `kept` says.
     */
    async holds(
        kept: KeptCode,
        purpose: string,
        subject: string,
        presented: string,
    ): Promise<boolean> {
        const module = handed();
        if (module !== undefined) {
            const written = kept.toString();
            return codeHolds(module, this.#key, this.#digits, written, purpose, subject, presented);
        }
        asked(purpose, subject);
        if (!this.#fits(presented)) {
            return false;
        }
        const tag = tagOf(kept);
        return await hmacHolds(this.#key, 'SHA-256', message(purpose, subject, presented), tag);
    }

    /** How many digits, never the key. */
    toJSON(): { digits: number } {
        return { digits: this.#digits };
    }

    #fits(code: string): boolean {
        return code.length === this.#digits && /^\d*$/.test(code);
    }

    #drawn(random: Random | undefined): string {
        const codes = 10n ** BigInt(this.#digits);
        // Every whole run of the remainders is below this, and none past it.
        const whole = DRAWABLE - (DRAWABLE % codes);
        for (let draw = 0; draw < MOST_DRAWS; draw++) {
            const bytes = drawn(random, DRAWN_BYTES);
            const number = new DataView(bytes.buffer).getBigUint64(0);
            bytes.fill(0);
            if (number < whole) {
                return (number % codes).toString().padStart(this.#digits, '0');
            }
        }
        throw new TokenError('unrandom');
    }
}

inspectedAs(Codes, 'Codes', (codes) => codes.toJSON());

/** What the tag of `code` for `purpose` and `subject` is made over. */
function message(purpose: string, subject: string, code: string): Bytes {
    return utf8(`${CODE_LABEL}${purpose}\n${code}\n${subject}`);
}

/** `purpose` and `subject`, where a code is kept for them. */
function asked(purpose: string, subject: string): void {
    if (!name(purpose)) {
        throw new TokenError('bad_purpose');
    }
    // A subject is text as Rust holds it, and Rust holds no half of a character.
    if (
        subject === '' ||
        longerThan(subject, MOST_SUBJECT_BYTES) ||
        wellFormed(subject) !== subject
    ) {
        throw new TokenError('bad_subject');
    }
}
