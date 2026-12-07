// Values learned while the process runs, and removed from then on.
//
// A redactor does not change, and a secret often becomes known only after it was built: a token
// minted at run time, a secret read when it is first needed. `Learned` holds them as they come and
// hands out a redactor of the rules and every value it holds.
//
// A value is held until it can no longer be valid, where a clock says when that is, and for as
// long as the process runs where none does. However many there are, none is let go before its
// time: a value forgotten to save memory is a value that is written. Past a count the caller
// chose, that is said once instead.

import { Secret, type SecretText } from '@nightworksio/lunarlight-secret';

import type { Options } from './engine.ts';
import { Gate } from './gate.ts';
import { Redactor } from './redactor.ts';
import { isBlank, spellings } from './spelling.ts';

/** What tells the time. */
export interface Clock {
    now(): Date;
}

/**
 * The first and the last time there is, in milliseconds since 1970: those the Rust crate's clock
 * holds, so that a time past them is for as long as the process runs in every language.
 */
const FIRST = -377_705_023_201_000;
const LAST = 253_402_207_200_999;

/** For as long as the process runs: after every time there is. */
const EVER = Infinity;

/** One value held, until a time in milliseconds, or {@link EVER}. */
interface Entry {
    secret: Secret;
    until: number;
}

/** Whether more values are held than are many, and whether that was said. */
type Crowded = 'not' | 'unsaid' | 'said';

/**
 * Every value learned while the process runs.
 *
 * Nothing about it shows a value: what it holds is in fields of its own, which no inspection and no
 * JSON reaches.
 */
export class Learned {
    /**
     * How long after its expiry a value is still held, in seconds, for a clock that runs behind the
     * one that set it.
     */
    static readonly MARGIN: number = 10 * 60;

    /**
     * How long a value of no known expiry, known only by its sending, is held after it was last
     * sent, in seconds.
     */
    static readonly RETAINED: number = 24 * 60 * 60;

    /**
     * How many values are many unless the caller says otherwise: past it, every value is still held
     * and removed, and {@link Learned.crowded} says so once.
     */
    static readonly CROWDED = 4096;

    readonly #rules: Options;
    readonly #shortest: number;
    #many: number = Learned.CROWDED;
    #margin: number = Learned.MARGIN * 1000;
    #retained: number = Learned.RETAINED * 1000;
    #spelled = false;
    #clock: Clock | undefined;
    readonly #values: Entry[] = [];
    /** The soonest time a value is held through. */
    #next: number | undefined;
    /** The redactor of the rules and the values, until they change. */
    #built: Redactor | undefined;
    #crowded: Crowded = 'not';

    /**
     * Values learned for a redactor of `rules`, none of them yet, each left alone where it is
     * shorter than `shortest` characters: a short value stands for every place its characters are.
     *
     * It lets go of no value until it is given a clock, and takes {@link Learned.CROWDED} values
     * for many.
     *
     * @throws RangeError where `shortest` is not a whole number above 0.
     */
    constructor(shortest: number, rules: Options = {}) {
        this.#shortest = counted(shortest, 'the shortest value');
        this.#rules = rules;
    }

    /**
     * The same, letting go by `clock` of a value once it can no longer be valid: {@link MARGIN}
     * after its expiry where it has one, and {@link RETAINED} after it was last sent where it was
     * only sent.
     */
    timed(clock: Clock): this {
        this.#clock = clock;
        return this;
    }

    /** The same, holding a value `seconds` past its expiry. */
    margin(seconds: number): this {
        this.#margin = seconds * 1000;
        return this;
    }

    /** The same, holding a value that was only sent for `seconds` after it was last sent. */
    retained(seconds: number): this {
        this.#retained = seconds * 1000;
        return this;
    }

    /**
     * The same, taking `many` values for many.
     *
     * @throws RangeError where `many` is not a whole number above 0.
     */
    crowdedPast(many: number): this {
        this.#many = counted(many, 'how many are many');
        return this;
    }

    /** The same, removing each value in every spelling as well as as it is. */
    spelled(): this {
        this.#spelled = true;
        this.#built = undefined;
        return this;
    }

    /**
     * `secret` held for as long as the process runs, and each line of a value that spans lines on
     * its own as well: a key's lines are written one at a time as often as whole.
     */
    keep(secret: Secret): void {
        this.#prune();
        for (const part of parts(secret)) {
            this.#hold(part, EVER);
        }
    }

    /**
     * `secret`, which expires at `expires`, held until it can no longer be valid, and each of its
     * lines as well. Without a clock it is held for as long as the process runs.
     */
    keepUntil(secret: Secret, expires: Date): void {
        this.#prune();
        const until = this.#now() === undefined ? EVER : after(expires.getTime(), this.#margin);
        for (const part of parts(secret)) {
            this.#hold(part, until);
        }
    }

    /**
     * Every secret `text` carries held until it can no longer be valid: a URL or a header as it was
     * sent, which may carry a value that was minted for it. Without a clock each is held for as long
     * as the process runs.
     */
    sent(text: SecretText): void {
        this.#prune();
        const now = this.#now();
        const until = now === undefined ? EVER : after(now, this.#retained);
        for (const segment of text.segments) {
            if (segment instanceof Secret) {
                this.#hold(segment, until);
            }
        }
    }

    /** How many values are held, where more are held than are many, told once each time it becomes so. */
    crowded(): number | undefined {
        this.#prune();
        if (this.#crowded !== 'unsaid') {
            return undefined;
        }
        this.#crowded = 'said';
        return this.#values.length;
    }

    /**
     * A redactor of the rules and every value held now, made again only where they changed since it
     * was last asked for.
     *
     * @throws {@link RuleError} where the rules are none a redactor can be made of. Write nothing
     * then: what is not redacted is not written.
     */
    redactor(): Redactor {
        this.#prune();
        if (this.#built !== undefined) {
            return this.#built;
        }
        const learned = this.#known().map((secret) => ({
            value: secret.expose(),
            name: secret.name,
        }));
        this.#built = new Redactor({
            ...this.#rules,
            known: [...(this.#rules.known ?? []), ...learned],
        });
        return this.#built;
    }

    /** A gate for every value held now of at least the shortest length. */
    gate(): Gate {
        this.#prune();
        return new Gate(this.#known());
    }

    #now(): number | undefined {
        return this.#clock?.now().getTime();
    }

    /**
     * `secret` held until `until`, or longer where it is held longer, and shown by the name of the
     * one held longest.
     */
    #hold(secret: Secret, until: number): void {
        const value = secret.expose();
        if (isBlank(value)) {
            return;
        }
        const found = this.#values.find((entry) => entry.secret.expose() === value);
        if (found !== undefined && found.until >= until) {
            return;
        }
        if (found === undefined) {
            this.#values.push({ secret, until });
        } else {
            found.secret = secret;
            found.until = until;
        }
        this.#built = undefined;
        if (until !== EVER) {
            this.#next = Math.min(this.#next ?? until, until);
        }
        if (this.#values.length > this.#many && this.#crowded === 'not') {
            this.#crowded = 'unsaid';
        }
    }

    /**
     * Every value held until a time already past let go, where there is a clock: a value is held
     * through its time.
     */
    #prune(): void {
        const [now, next] = [this.#now(), this.#next];
        if (now === undefined || next === undefined || next >= now) {
            return;
        }
        const kept = this.#values.filter((entry) => entry.until >= now);
        if (kept.length !== this.#values.length) {
            this.#built = undefined;
        }
        this.#values.splice(0, this.#values.length, ...kept);
        const timed = kept.map((entry) => entry.until).filter((until) => until !== EVER);
        this.#next = timed.length === 0 ? undefined : Math.min(...timed);
        if (kept.length <= this.#many) {
            this.#crowded = 'not';
        }
    }

    /** Each value held of at least the shortest length, in each spelling where it is to be spelled. */
    #known(): Secret[] {
        const long = this.#values
            .map((entry) => entry.secret)
            .filter((secret) => Array.from(secret.expose()).length >= this.#shortest);
        return this.#spelled ? long.flatMap(spellings) : long;
    }
}

/** `count`, which is a whole number above 0, or a `RangeError` that says what it is. */
function counted(count: number, what: string): number {
    if (!Number.isInteger(count) || count < 1) {
        throw new RangeError(`${what} is a whole number above 0, and ${String(count)} is none`);
    }
    return count;
}

/**
 * The time `by` milliseconds after `from`, or for as long as the process runs where that is past
 * the last time there is.
 */
function after(from: number, by: number): number {
    const at = from + by;
    return Number.isNaN(at) || at < FIRST || at > LAST ? EVER : at;
}

/** `secret`, and each of its lines where it has more than one, by its name. */
function parts(secret: Secret): Secret[] {
    const value = secret.expose();
    // As Rust's `lines` reads them: a `\r` ends a line only before a `\n`, and the last `\n` ends
    // the last line rather than beginning one.
    const lines = value.split(/\r?\n/);
    if (lines.at(-1) === '') {
        lines.pop();
    }
    const each = lines.filter((line) => line !== value);
    return [value, ...each].map((part) => new Secret(part, secret.name));
}
