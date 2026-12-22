import { type Random } from '../../bytes/src/index.ts';
import type { SharedKey } from '../../crypto/src/index.ts';
/**
 * What a code's HMAC is made over before its purpose: a tag made with the same key for a token, or
 * for another protocol, does not pass for a code's.
 */
export declare const CODE_LABEL = "lunarlight-token-code\n";
/** The digits of a code unless the caller asks for more: one in a million is guessed. */
export declare const DIGITS = 6;
/** How a kept code is written before its hex digits. */
export declare const KEPT_PREFIX = "hmac-sha256:";
/** The random bytes drawn for each try at a code: a 64-bit number, of which codes are remainders. */
export declare const DRAWN_BYTES = 8;
/**
 * How many draws a code is tried from before none is made. A draw is put back only where it falls
 * in the last, partial run of the remainders, so a source that gives four such in a row repeats
 * itself.
 */
export declare const MOST_DRAWS = 4;
/**
 * A code, which lets whoever types it in for as long as the caller keeps it. It never prints, and
 * leaves only through `expose`, where the caller writes it into the mail it is sent in.
 */
export declare class Code {
    #private;
    /** @internal */
    constructor(code: string);
    /** The code's digits, to write into the mail it is sent in. */
    expose(): string;
    /** The redaction. */
    redacted(): string;
    /** The redaction. */
    toString(): string;
    /** The redaction. */
    toJSON(): string;
}
/**
 * What an application keeps of a code: the HMAC-SHA-256 of it, its purpose and its subject, written
 * `hmac-sha256:` and 64 lowercase hex digits. Without the key it opens nothing, so it prints as it
 * is written; two are compared in constant time.
 */
export declare class KeptCode {
    #private;
    /** @internal */
    constructor(tag: Uint8Array<ArrayBuffer>);
    /**
     * The kept code `written` names, as `toString` writes one; refused as `bad_kept` where it is
     * not `hmac-sha256:` and 64 lowercase hex digits.
     */
    static read(written: string): KeptCode;
    /** Whether the two are the same kept code, compared in constant time. */
    equals(other: KeptCode): boolean;
    /** `hmac-sha256:` and the hex digits. */
    toString(): string;
    /** As `toString` writes it. */
    toJSON(): string;
}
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
export declare class Codes {
    #private;
    private constructor();
    /** Codes of `DIGITS` digits under `key`; refused as `weak_key` where it is too short. */
    static of(key: SharedKey): Codes;
    /** The same codes, of `digits` digits; refused as `bad_digits` outside 6 to 10. */
    digits(digits: number): Codes;
    /** How many digits a code has. */
    length(): number;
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
    mint(purpose: string, subject: string, random?: Random): Promise<MintedCode>;
    /**
     * What is kept of `code` for `purpose` and `subject`: the HMAC-SHA-256 under the key of
     * `CODE_LABEL`, the purpose, a line feed, the code, a line feed and the subject's UTF-8.
     * Refused as `bad_purpose` where the purpose is not a name, `bad_subject` where the subject is
     * empty or longer than `MOST_SUBJECT_BYTES`, `bad_code` where `code` is not as many ASCII
     * digits as these codes have, and `crypto` where the HMAC came back of another length than a
     * SHA-256 digest: no tag is made up in its place.
     */
    kept(purpose: string, subject: string, code: string): Promise<KeptCode>;
    /**
     * Whether `presented` is the code `kept` keeps for `purpose` and `subject`, checked by the HMAC
     * itself in constant time, so a fault in working it out holds nothing. A presented code that is not as many ASCII digits as these codes have holds
     * nothing and is no error: it is what a person typed. Refused as `bad_purpose` and
     * `bad_subject` as `kept` says.
     */
    holds(kept: KeptCode, purpose: string, subject: string, presented: string): Promise<boolean>;
    /** How many digits, never the key. */
    toJSON(): {
        digits: number;
    };
}
