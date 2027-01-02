// TOTP (RFC 6238): the six digits an authenticator app shows, worked out from a secret the app and
// the application share and the time.

import { type Bytes, lower, type Random, secondsOf, utf8 } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { hmac } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { percentEncode } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretBytes, inspectedAs, same } from '@nightworksio/lunarlight-secret';

import {
    MOST_SUBJECT_BYTES,
    TOTP_DIGITS,
    TOTP_FEWEST_SECRET_BYTES,
    MOST_TOTP_DIGITS,
    MOST_TOTP_SECRET_BYTES,
    TOTP_SECRET_BYTES,
    TOTP_STEP,
    TOTP_WINDOW,
} from './bounds.ts';
import { Code } from './code.ts';
import { TokenError } from './error.ts';
import { drawn } from './token.ts';
import { handed, totpChecked, totpCoded } from './wasm.ts';

/** The base32 alphabet of RFC 4648. */
const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';

/**
 * The alphabet in capitals and then in small letters, a letter's place in it the letter's value and
 * a multiple of the alphabet's length: only ASCII letters are read in either case, as no other
 * character is among them.
 */
const EITHER_CASE = `${ALPHABET}${lower(ALPHABET)}`;

/**
 * A secret shared with an authenticator app, and the digits of its codes.
 *
 * The secret never prints, and leaves only through `base32` and `uri`, where the application shows
 * it once.
 * A code carries no count and no record of its use: `check` answers the step a code holds at, and
 * the caller keeps the last step it took for the person and hands it back as `after`, so a code is
 * taken once, and counts the wrong tries.
 */
export class Totp {
    readonly #secret: SharedKey;
    readonly #digits: number;

    private constructor(secret: SharedKey, digits: number) {
        this.#secret = secret;
        this.#digits = digits;
    }

    /**
     * The codes of the bytes `secret` holds, of `TOTP_DIGITS` digits; refused as `bad_secret` where
     * they are fewer than `TOTP_FEWEST_SECRET_BYTES` or more than `MOST_TOTP_SECRET_BYTES`.
     */
    static of(secret: SecretBytes): Totp {
        const length = secret.expose().length;
        if (length < TOTP_FEWEST_SECRET_BYTES || length > MOST_TOTP_SECRET_BYTES) {
            throw new TokenError('bad_secret');
        }
        return new Totp(SharedKey.of(secret), TOTP_DIGITS);
    }

    /**
     * A new secret of `TOTP_SECRET_BYTES` bytes drawn from `random`, the host's own where none is
     * given; refused as `unrandom` where it had none to give.
     */
    static draw(random?: Random): Totp {
        return Totp.of(new SecretBytes(drawn(random, TOTP_SECRET_BYTES)));
    }

    /**
     * The secret `text` writes in base32 (RFC 4648), as an app's setup shows it or a person types
     * it: letters in either case, spaces anywhere, and `=` only at its end. Refused as `bad_secret`
     * where it is not base32, its last letter carries bits past the last byte, or it is not a
     * secret of 16 to 64 bytes.
     */
    static fromBase32(text: string): Totp {
        const bytes = unbase32(text);
        if (bytes === undefined) {
            throw new TokenError('bad_secret');
        }
        return Totp.of(new SecretBytes(bytes));
    }

    /**
     * The step `at` falls in: its whole seconds since 1970 divided by `TOTP_STEP`. Refused as
     * `bad_time` before 1970, or where `at` is no time the Rust crate's timestamps hold.
     */
    static stepOf(at: Date): number {
        const step = stepAt(at);
        if (step === undefined) {
            throw new TokenError('bad_time');
        }
        return step;
    }

    /** The same secret, its codes of `digits` digits; refused as `bad_digits` outside 6 to 8. */
    digits(digits: number): Totp {
        if (!(Number.isInteger(digits) && digits >= TOTP_DIGITS && digits <= MOST_TOTP_DIGITS)) {
            throw new TokenError('bad_digits');
        }
        return new Totp(this.#secret, digits);
    }

    /** How many digits a code has. */
    length(): number {
        return this.#digits;
    }

    /**
     * The secret in base32, upper case and without padding: what the application shows once, for a
     * person to type where their app reads no `uri`. A `Secret`: it prints as its redaction.
     */
    base32(): Secret {
        const bytes = this.#secret.exposeBytes();
        try {
            return new Secret(base32(bytes));
        } finally {
            bytes.fill(0);
        }
    }

    /**
     * The address an authenticator app reads the secret from, most often as a QR code of it:
     * `otpauth://totp/`, the `issuer` and the `account` with a `:` between them, and the secret, the
     * issuer again, the algorithm, the digits and the seconds of a step as its query.
     *
     * The issuer is the application's name and the account what its holder knows it by, such as an
     * address. No standard defines the address: it is the form the first apps read, which every
     * other reads. It holds the secret, so it is a `Secret`, shown once and never sent to another
     * service to be drawn. Refused as `bad_label` where either name is empty, is longer than
     * `MOST_SUBJECT_BYTES`, or holds a `:`.
     */
    uri(issuer: string, account: string): Secret {
        const by = labelled(issuer);
        const label = `${by}:${labelled(account)}`;
        const secret = this.base32().expose();
        return new Secret(
            `otpauth://totp/${label}?secret=${secret}&issuer=${by}&algorithm=SHA1&digits=${this.#digits}&period=${TOTP_STEP}`,
        );
    }

    /**
     * The code of `step`: the HMAC-SHA-1 of the step's eight big-endian bytes under the secret,
     * truncated as RFC 4226 says, written in decimal with its leading zeros. Refused as
     * `bad_step` where `step` is no whole number from 0 to `MOST_TOTP_STEP`.
     */
    async code(step: number): Promise<Code> {
        stepped(step);
        const module = handed();
        if (module !== undefined) {
            return new Code(await totpCoded(module, this.base32(), this.#digits, step));
        }
        return new Code(await this.#workedOut(step));
    }

    /**
     * The step `presented` holds at against `clock`: the latest of the step now and the
     * `TOTP_WINDOW` either side whose code it is, past `after`, or nothing.
     *
     * `after` is the last step the caller took for this secret, so a code is taken once: one at or
     * before it holds nothing, though it is the code shown. Each code of the window is compared in
     * constant time. A presented code that is not as many ASCII digits as the codes have holds
     * nothing and is no error: it is what a person typed.
     *
     * An `after` that is no whole number from 0 to `MOST_TOTP_STEP`, `null`, text, a fraction or
     * one below zero among them, is refused as `bad_step` before any code is worked out, here and
     * through the module alike: a step taken is never read as none or as another step, so no code
     * is taken twice.
     */
    async check(clock: Clock, presented: string, after?: number): Promise<number | undefined> {
        if (after !== undefined) {
            stepped(after);
        }
        const module = handed();
        if (module !== undefined) {
            return totpChecked(module, this.base32(), this.#digits, clock, presented, after);
        }
        const now = stepAt(clock.now());
        if (now === undefined) {
            return undefined;
        }
        const typed = utf8(presented);
        let held: number | undefined;
        for (let step = Math.max(0, now - TOTP_WINDOW); step <= now + TOTP_WINDOW; step++) {
            const code = utf8(await this.#workedOut(step));
            // A code is as many ASCII digits as the codes have, and `same` compares the lengths
            // too, so what is not one is never the same.
            if (same(code, typed) && (after === undefined || step > after)) {
                held = step;
            }
        }
        return held;
    }

    /** How many digits, never the secret. */
    toJSON(): { digits: number } {
        return { digits: this.#digits };
    }

    async #workedOut(step: number): Promise<string> {
        const counter = new Uint8Array(8);
        new DataView(counter.buffer).setBigUint64(0, BigInt(step));
        const tag = await hmac(this.#secret, 'SHA-1', counter);
        const read = new DataView(tag.buffer, tag.byteOffset, tag.byteLength);
        // The low four bits of the last byte say where the four bytes read start.
        const offset = read.getUint8(tag.byteLength - 1) & 0x0f;
        const number = read.getUint32(offset) & 0x7f_ff_ff_ff;
        tag.fill(0);
        return String(number % 10 ** this.#digits).padStart(this.#digits, '0');
    }
}

inspectedAs(Totp, 'Totp', (totp) => totp.toJSON());

/** `name`, an issuer or an account, as an `otpauth://` address holds it. */
function labelled(name: string): string {
    if (name === '' || utf8(name).length > MOST_SUBJECT_BYTES || name.includes(':')) {
        throw new TokenError('bad_label');
    }
    return percentEncode(name);
}

/** Refuses `step` as `bad_step` where it is no whole number from 0 to `MOST_TOTP_STEP`. */
function stepped(step: unknown): asserts step is number {
    if (typeof step !== 'number' || !Number.isSafeInteger(step) || step < 0) {
        throw new TokenError('bad_step');
    }
}

/** The step of the moment `at`, or nothing before 1970 or where no timestamp of the crate holds it. */
function stepAt(at: Date): number | undefined {
    // A second is read as the crate reads one: its milliseconds cut toward zero.
    const seconds = secondsOf(at);
    if (seconds === undefined || seconds < 0) {
        return undefined;
    }
    return Math.floor(seconds / TOTP_STEP) + 0;
}

/** `bytes` in base32, upper case and without padding. */
function base32(bytes: Bytes): string {
    // The letters are gathered and joined once, so no text of a part of the secret is left behind
    // for each letter added.
    const written: string[] = [];
    let buffer = 0;
    let bits = 0;
    for (const byte of bytes) {
        buffer = ((buffer << 8) | byte) & 0xffff;
        bits += 8;
        while (bits > 4) {
            bits -= 5;
            written.push(ALPHABET.charAt((buffer >> bits) & 0x1f));
        }
        buffer &= (1 << bits) - 1;
    }
    if (bits > 0) {
        written.push(ALPHABET.charAt((buffer << (5 - bits)) & 0x1f));
    }
    return written.join('');
}

/**
 * The bytes `text` writes in base32, or nothing where it is no base32 of whole bytes. They are
 * written straight into what is answered, which is as long as the letters make whole bytes of, and
 * wiped where it is not answered: no plain list of them is left to the collector.
 */
function unbase32(text: string): Uint8Array<ArrayBuffer> | undefined {
    const spaced = text.replaceAll(' ', '');
    // The padding at its end, `=` by `=`: a pattern of a run at the end reads it again from each.
    let end = spaced.length;
    while (spaced.endsWith('=', end)) {
        end--;
    }
    const letters = spaced.slice(0, end);
    const bytes = new Uint8Array(Math.floor((letters.length * 5) / 8));
    if (filled(bytes, letters)) {
        return bytes;
    }
    bytes.fill(0);
    return undefined;
}

/** Whether `letters` are base32 of `bytes`, which are written as far as they are read. */
function filled(bytes: Uint8Array, letters: string): boolean {
    let written = 0;
    let buffer = 0;
    let bits = 0;
    for (const letter of letters) {
        const value = EITHER_CASE.indexOf(letter) % ALPHABET.length;
        if (value < 0) {
            return false;
        }
        buffer = (buffer << 5) | value;
        bits += 5;
        if (bits >= 8) {
            bits -= 8;
            bytes[written] = (buffer >> bits) & 0xff;
            written += 1;
            buffer &= (1 << bits) - 1;
        }
    }
    // A last letter of whole bytes carries at most four bits past them, each of them zero.
    return bits < 5 && buffer === 0;
}
