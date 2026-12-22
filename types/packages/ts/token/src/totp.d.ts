import { type Random } from '../../bytes/src/index.ts';
import type { Clock } from '../../clock/src/index.ts';
import { Secret, SecretBytes } from '../../secret/src/index.ts';
import { Code } from './code.ts';
/**
 * A secret shared with an authenticator app, and the digits of its codes.
 *
 * The secret never prints, and leaves only through `base32`, where the application shows it once.
 * A code carries no count and no record of its use: `check` answers the step a code holds at, and
 * the caller keeps the last step it took for the person and hands it back as `after`, so a code is
 * taken once, and counts the wrong tries.
 */
export declare class Totp {
    #private;
    private constructor();
    /**
     * The codes of the bytes `secret` holds, of `TOTP_DIGITS` digits; refused as `bad_secret` where
     * they are fewer than `TOTP_FEWEST_SECRET_BYTES` or more than `TOTP_MOST_SECRET_BYTES`.
     */
    static of(secret: SecretBytes): Totp;
    /**
     * A new secret of `TOTP_SECRET_BYTES` bytes drawn from `random`, the host's own where none is
     * given; refused as `unrandom` where it had none to give.
     */
    static draw(random?: Random): Totp;
    /**
     * The secret `text` writes in base32 (RFC 4648), as an app's setup shows it or a person types
     * it: letters in either case, spaces anywhere, and `=` only at its end. Refused as `bad_secret`
     * where it is not base32, its last letter carries bits past the last byte, or it is not a
     * secret of 16 to 64 bytes.
     */
    static fromBase32(text: string): Totp;
    /**
     * The step `at` falls in: its whole seconds since 1970 divided by `TOTP_STEP`. Refused as
     * `bad_time` before 1970, or where `at` is no time.
     */
    static stepOf(at: Date): number;
    /** The same secret, its codes of `digits` digits; refused as `bad_digits` outside 6 to 8. */
    digits(digits: number): Totp;
    /** How many digits a code has. */
    length(): number;
    /**
     * The secret in base32, upper case and without padding: what the application shows once, and
     * writes into the `otpauth://` address of a QR code. A `Secret`: it prints as its redaction.
     */
    base32(): Secret;
    /**
     * The code of `step`: the HMAC-SHA-1 of the step's eight big-endian bytes under the secret,
     * truncated as RFC 4226 says, written in decimal with its leading zeros. Refused as
     * `bad_step` where `step` is no whole number from 0 to `TOTP_MOST_STEP`.
     */
    code(step: number): Promise<Code>;
    /**
     * The step `presented` holds at against `clock`: the latest of the step now and the
     * `TOTP_WINDOW` either side whose code it is, past `after`, or nothing.
     *
     * `after` is the last step the caller took for this secret, so a code is taken once: one at or
     * before it holds nothing, though it is the code shown. Each code of the window is compared in
     * constant time. A presented code that is not as many ASCII digits as the codes have holds
     * nothing and is no error: it is what a person typed.
     *
     * An `after` that is no whole number from 0 to `TOTP_MOST_STEP`, `null`, text, a fraction or
     * one below zero among them, is refused as `bad_step` before any code is worked out, here and
     * through the module alike: a step taken is never read as none or as another step, so no code
     * is taken twice.
     */
    check(clock: Clock, presented: string, after?: number): Promise<number | undefined>;
    /** How many digits, never the secret. */
    toJSON(): {
        digits: number;
    };
}
