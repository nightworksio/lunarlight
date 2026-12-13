// A phone number in E.164's international form, read without any country's numbering plan.

import { longerThan } from '@nightworksio/lunarlight-bytes';

import { IdentError } from './error.ts';
import { MOST_BYTES, SEPARATORS, SPACES, digits as isDigit } from './text.ts';

/**
 * What a person writes between the digits of a phone number, beside a space and `SEPARATORS`:
 * `(020) 123 4567`, `030/1234567`.
 */
export const PHONE_SEPARATORS: readonly string[] = ['(', ')', '/'];

/**
 * The trunk digit written inside an international number, `+31 (0)6 …`: the zero a caller in the
 * country dials before the number, and a caller from outside it does not. Written so, without a
 * space in it.
 */
export const TRUNK_DIGIT = '(0)';

/** The trunk prefix most countries dial, and a `Dialling` starts with. */
export const TRUNK = '0';

/** The exit prefix ITU-T recommends, and a `Dialling` starts with. */
export const EXIT = '00';

/** The longest prefix a `Dialling` takes, in digits: Australia's exit prefix, `0011`, is as long as one is. */
export const MOST_PREFIX_DIGITS = 4;

/** The fewest digits a number has, its calling code among them: a number of Niue or Tokelau has four after a code of three. */
export const LEAST_PHONE_DIGITS = 7;

/** The most digits a number has, its calling code among them, as E.164 bounds them. */
export const MOST_PHONE_DIGITS = 15;

/** Whether `prefix` is no more than `MOST_PREFIX_DIGITS` ASCII digits. */
function prefixOf(prefix: string): boolean {
    return /^[0-9]*$/.test(prefix) && prefix.length <= MOST_PREFIX_DIGITS;
}

/**
 * How numbers are dialled in the country a number was written in: its calling code, the trunk
 * prefix dialled before a number within it, and the exit prefix dialled before one abroad. These
 * are the three things a number written for a person of that country leaves out, and nothing more
 * of its numbering plan is needed to write the number in international form.
 */
export class Dialling {
    /** The country's calling code. */
    readonly code: number;
    /** The trunk prefix, empty where the country dials none. */
    readonly trunk: string;
    /** The exit prefix. */
    readonly exit: string;

    private constructor(code: number, trunk: string, exit: string) {
        this.code = code;
        this.trunk = trunk;
        this.exit = exit;
    }

    /**
     * Dialling in the country of calling code `code`, from 1 to 999, with the prefixes ITU-T
     * recommends and most countries dial: a trunk prefix of `0`, and an exit prefix of `00`.
     * `undefined` for a code that is none.
     */
    static of(code: number): Dialling | undefined {
        return Number.isInteger(code) && code >= 1 && code <= 999
            ? new Dialling(code, TRUNK, EXIT)
            : undefined;
    }

    /**
     * The same, with the trunk prefix `prefix`: up to four digits, or nothing for a country that
     * dials none, as Italy and Spain do. A country whose prefix may be left out, as the `1` of North
     * America, is read as one without it: which leading digit is a trunk prefix is what only its
     * numbering plan says.
     */
    withTrunk(prefix: string): Dialling | undefined {
        return prefixOf(prefix) ? new Dialling(this.code, prefix, this.exit) : undefined;
    }

    /** The same, with the exit prefix `prefix`: one to four digits, as North America's `011`. */
    withExit(prefix: string): Dialling | undefined {
        return prefix !== '' && prefixOf(prefix)
            ? new Dialling(this.code, this.trunk, prefix)
            : undefined;
    }
}

/** A digit written, and whether it is a trunk digit in brackets. */
type Written = readonly [string, boolean];

/**
 * A phone number in ITU-T E.164's international form: `+`, the country's calling code, and the
 * number within the country, `+31612345678`.
 *
 * It is read without any country's numbering plan, the tables that say how long a country's
 * numbers are, which of them are mobile, and where its calling code ends. So what it tells is what
 * every number holds to: digits after a `+`, the first of them not a zero, as no calling code
 * starts with one, and from `LEAST_PHONE_DIGITS` to E.164's `MOST_PHONE_DIGITS` of them. It cannot
 * tell a number that is given out from one that is not, nor one of too few digits for its country
 * from one of enough, and it cannot tell `+31 06 …`, where a trunk zero was written without its
 * brackets, from a country whose numbers keep their zero, as Italy's do: the zero is kept as
 * written. Where the number came from a country's own form, `06 1234 5678`, the caller says how
 * numbers are dialled there, by a `Dialling`.
 */
export class Phone {
    /** Its international form. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /**
     * The number `text` writes in international form, `+` and its digits, with any spaces,
     * hyphens, dots, brackets and slashes between them; a `TRUNK_DIGIT` in it is left out. An
     * {@link IdentError} says why a text is none.
     */
    static read(text: string): Phone {
        return Phone.readWith(text, undefined);
    }

    /**
     * The number `text` writes, as it is written in the country `plan` dials in: in international
     * form, after `+` or after the exit prefix, or as a number within the country, after its trunk
     * prefix or, where it dials none, as it is. A `TRUNK_DIGIT` is left out of a number in
     * international form, and in a number within the country is the zero it is.
     */
    static readIn(text: string, plan: Dialling): Phone {
        return Phone.readWith(text, plan);
    }

    private static readWith(text: string, plan: Dialling | undefined): Phone {
        if (longerThan(text, MOST_BYTES)) {
            throw new IdentError('phone', 'too_long');
        }
        const written: Written[] = [];
        let plus = false;
        // Each character, but a trunk digit in brackets, which is read as one.
        for (const [character] of text.matchAll(/\(0\)|./gsu)) {
            if (character === TRUNK_DIGIT) {
                written.push(['0', true]);
            } else if (isDigit(character)) {
                written.push([character, false]);
            } else if (character === '+') {
                if (plus || written.length > 0) {
                    throw new IdentError('phone', 'form');
                }
                plus = true;
            } else if (
                !SPACES.includes(character) &&
                !SEPARATORS.includes(character) &&
                !PHONE_SEPARATORS.includes(character)
            ) {
                throw new IdentError('phone', 'character');
            }
        }
        if (written.length === 0) {
            throw new IdentError('phone', 'empty');
        }
        const digits = plus ? international(written) : national(written, plan);
        if (digits.startsWith('0')) {
            throw new IdentError('phone', 'form');
        }
        if (digits.length < LEAST_PHONE_DIGITS || digits.length > MOST_PHONE_DIGITS) {
            throw new IdentError('phone', 'length');
        }
        return new Phone(`+${digits}`);
    }

    /**
     * Its digits without the `+`, `31612345678`: what a service that matches people by a hash of
     * their number most often hashes.
     */
    get digits(): string {
        return this.text.slice(1);
    }

    /**
     * The digits dialled for it in `plan`'s country: its trunk prefix and the number within the
     * country where the number is of that country, `0612345678`, and its exit prefix and every
     * digit where it is of another, `0032470123456`. No calling code is the start of another, so a
     * number is of the country whose code it starts with, where that code is one ITU-T has given
     * out.
     */
    dialledFrom(plan: Dialling): string {
        const code = String(plan.code);
        return this.digits.startsWith(code)
            ? plan.trunk + this.digits.slice(code.length)
            : plan.exit + this.digits;
    }

    /** Its international form. */
    toString(): string {
        return this.text;
    }
}

/** The digits of a number in international form: every one written, but a trunk digit in brackets. */
function international(written: readonly Written[]): string {
    return written
        .filter(([, bracketed]) => !bracketed)
        .map(([digit]) => digit)
        .join('');
}

/**
 * The digits of a number written without `+`, in international form: after the exit prefix of
 * `plan`'s country, or after its trunk prefix as one within it, and refused where there is no
 * plan to read it by or it starts with neither.
 */
function national(written: readonly Written[], plan: Dialling | undefined): string {
    if (plan === undefined) {
        throw new IdentError('phone', 'national');
    }
    // Fewer digits than the exit prefix are no exit prefix, as what they are is shorter.
    if (international(written.slice(0, plan.exit.length)) === plan.exit) {
        return international(written.slice(plan.exit.length));
    }
    const all = written.map(([digit]) => digit).join('');
    if (!all.startsWith(plan.trunk)) {
        throw new IdentError('phone', 'national');
    }
    return String(plan.code) + all.slice(plan.trunk.length);
}
