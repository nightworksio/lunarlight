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
//
// How they are held is set before there are any, and is settled from then on: a margin or a clock
// changed later would change what whoever else holds them has let go.

import {
    EARLIEST_TIMESTAMP_MILLIS,
    LATEST_TIMESTAMP_MILLIS,
} from '@nightworksio/lunarlight-shared';
import { type Clock, systemClock } from '@nightworksio/lunarlight-clock';
import type { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { isBlank } from './bytes.ts';
import type { Options } from './engine.ts';
import { Gate } from './gate.ts';
import { Redactor } from './redactor.ts';
import { spellings } from './spelling.ts';

/** For as long as the process runs: after every time there is. */
const EVER = Infinity;

/**
 * One value held, until a time in milliseconds, or {@link EVER}, and the latest time in
 * milliseconds it was learned to expire at, where it was: a sending that says none keeps to it.
 */
interface Entry {
    secret: Secret;
    until: number;
    expires: number | undefined;
}

/** Whether more values are held than are many, and whether that was said. */
type Crowded = 'not' | 'unsaid' | 'said';

/**
 * Every value learned while the process runs.
 *
 * How they are held is set by {@link Learned.timed}, {@link Learned.margin}, {@link Learned.retained},
 * {@link Learned.crowdedPast} and {@link Learned.spelled}, until the first value is learned or
 * anything but {@link Learned.many} is asked of them. From then on each of those is a `TypeError`.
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
     * sent, in seconds. A value whose expiry is known is held {@link Learned.MARGIN} past it
     * instead, however it is sent.
     */
    static readonly RETAINED: number = 24 * 60 * 60;

    /**
     * How many values are many unless the caller says otherwise: past it, every value is still held
     * and removed, and {@link Learned.crowded} says so once.
     */
    static readonly MANY_VALUES = 4096;

    readonly #rules: Options;
    readonly #shortest: number;
    #many: number = Learned.MANY_VALUES;
    #margin: number = Learned.MARGIN * 1000;
    #retained: number = Learned.RETAINED * 1000;
    #spelled = false;
    #clock: Clock | undefined = systemClock;
    /** Whether how the values are held may no longer be set. */
    #settled = false;
    /**
     * Each value held, by the value, in the order it was first held. Many may be held, and one is
     * looked for each time one is learned.
     */
    readonly #values = new Map<string, Entry>();
    /** The soonest time a value is held through, {@link EVER} where each is held for good. */
    #next: number = EVER;
    /** The redactor of the rules and the values, until they change. */
    #built: Redactor | undefined;
    #crowded: Crowded = 'not';

    /**
     * Values learned for a redactor of `rules`, none of them yet, each left alone where it is
     * shorter than `shortest` characters: a short value stands for every place its characters are.
     *
     * It lets go of a value by the host's clock unless it is given another, or none by
     * {@link Learned.forGood}, and takes {@link Learned.MANY_VALUES} values for many: a value that
     * can no longer be valid is let go in every language unless the caller says otherwise.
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
     *
     * A clock that tells an Invalid Date, or a time past the last a timestamp of the Rust crate
     * holds, tells none: no value is let go by it, and one sent then is held for as long as the
     * process runs, as nothing says when that was.
     *
     * @throws TypeError where how the values are held is settled.
     */
    timed(clock: Clock): this {
        this.#set();
        this.#clock = clock;
        return this;
    }

    /**
     * The same without a clock, so no value is let go, whenever it expires.
     *
     * @throws TypeError where how the values are held is settled.
     */
    forGood(): this {
        this.#set();
        this.#clock = undefined;
        return this;
    }

    /**
     * The same, holding a value `seconds` past its expiry.
     *
     * @throws RangeError where `seconds` is no length of time: below none, no number, or past what
     * the Rust crate's duration holds.
     * @throws TypeError where how the values are held is settled.
     */
    margin(seconds: number): this {
        this.#set();
        this.#margin = lasting(seconds);
        return this;
    }

    /**
     * The same, holding a value that was only sent for `seconds` after it was last sent.
     *
     * @throws RangeError where `seconds` is no length of time, as {@link Learned.margin} has it.
     * @throws TypeError where how the values are held is settled.
     */
    retained(seconds: number): this {
        this.#set();
        this.#retained = lasting(seconds);
        return this;
    }

    /**
     * The same, taking `many` values for many.
     *
     * @throws RangeError where `many` is not a whole number above 0.
     * @throws TypeError where how the values are held is settled.
     */
    crowdedPast(many: number): this {
        this.#set();
        this.#many = counted(many, 'how many are many');
        return this;
    }

    /**
     * The same, removing each value in every spelling as well as as it is.
     *
     * @throws TypeError where how the values are held is settled.
     */
    spelled(): this {
        this.#set();
        this.#spelled = true;
        return this;
    }

    /**
     * `secret` held for as long as the process runs, and each line of a value that spans lines on
     * its own as well: a key's lines are written one at a time as often as whole. A secret that
     * carries when it expires is held as {@link Learned.keepUntil} holds it, until it can no longer
     * be valid.
     *
     * Every line of at least the shortest length is held, whatever it reads as. A secret that is a
     * whole document, such as a service account's JSON, makes each of its lines a known value, among
     * them lines such as `"type": "service_account",` that are no secret, and those are removed from
     * every text from then on. A caller that keeps such a document keeps the values in it, the
     * private key among them, rather than the document.
     */
    keep(secret: Secret): void {
        this.#prune();
        const expires = secret.expires?.getTime();
        const until = expires === undefined ? EVER : this.#expiring(expires);
        for (const part of parts(secret)) {
            this.#hold(part, until, expires);
        }
    }

    /**
     * `secret`, which expires at `expires`, held until it can no longer be valid, and each of its
     * lines as well. Without a clock it is held for as long as the process runs. `expires` is what
     * is held to, whatever the secret carries.
     */
    keepUntil(secret: Secret, expires: Date): void {
        this.#prune();
        const until = this.#expiring(expires.getTime());
        for (const part of parts(secret)) {
            this.#hold(part, until, expires.getTime());
        }
    }

    /**
     * Every secret `text` carries held until it can no longer be valid: a URL or a header as it was
     * sent, which may carry a value that was minted for it. A secret whose expiry is known, because
     * it carries it or because its value was learned with one before, is held as
     * {@link Learned.keepUntil} holds it, the margin past its expiry however often it is sent: a
     * sending does not make a value valid for longer. Any other is held for the time retained after
     * it was last sent. Without a clock each is held for as long as the process runs.
     */
    sent(text: SecretText): void {
        this.#prune();
        const now = this.#now();
        const retained = now === undefined ? EVER : after(now, this.#retained);
        for (const secret of text.secrets()) {
            const expires = secret.expires?.getTime() ?? this.#expires(secret.expose());
            if (expires === undefined) {
                this.#hold(secret, retained, undefined);
                continue;
            }
            const until = this.#expiring(expires);
            for (const part of parts(secret)) {
                this.#hold(part, until, expires);
            }
        }
    }

    /**
     * How many values are many: {@link Learned.MANY_VALUES}, or what {@link Learned.crowdedPast} set. A
     * caller that reads its own count of what it handed over warns as it nears this, before
     * {@link Learned.crowded} says it is past. It settles nothing, as it asks of how the values are
     * held alone.
     */
    many(): number {
        return this.#many;
    }

    /** How many values are held, where more are held than are many, told once each time it becomes so. */
    crowded(): number | undefined {
        this.#prune();
        if (this.#crowded !== 'unsaid') {
            return undefined;
        }
        this.#crowded = 'said';
        return this.#values.size;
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
        this.#built = new Redactor({
            ...this.#rules,
            known: [...(this.#rules.known ?? []), ...this.#known()],
        });
        return this.#built;
    }

    /** A gate for every value held now of at least the shortest length. */
    gate(): Gate {
        this.#prune();
        return new Gate(this.#known());
    }

    /** Refuses to set how the values are held where that is settled. */
    #set(): void {
        if (this.#settled) {
            throw new TypeError('how the values are held is set before the first is learned');
        }
    }

    /**
     * The time in milliseconds, none where there is no clock, and `NaN` where the clock tells no time
     * there is. The first there is stands for none too, as the crate's clock has no other way to say
     * it.
     */
    #now(): number | undefined {
        const now = this.#clock?.now().getTime();
        return now === undefined ||
            (now > EARLIEST_TIMESTAMP_MILLIS && now <= LATEST_TIMESTAMP_MILLIS)
            ? now
            : Number.NaN;
    }

    /**
     * The latest time in milliseconds the value `value` was learned to expire at, where it is held
     * and was learned so.
     */
    #expires(value: string): number | undefined {
        return this.#values.get(value)?.expires;
    }

    /**
     * How long a value that expires at `expires`, in milliseconds, is held: the margin past it, or
     * for as long as the process runs where there is no clock.
     */
    #expiring(expires: number): number {
        return this.#now() === undefined ? EVER : after(expires, this.#margin);
    }

    /**
     * `secret` held until `until`, or longer where it is held longer, and shown by the name of the
     * one held longest. Where it was learned to expire at `expires`, the latest such time is
     * remembered for it.
     */
    #hold(secret: Secret, until: number, expires: number | undefined): void {
        const value = secret.expose();
        if (isBlank(value)) {
            return;
        }
        const found = this.#values.get(value);
        if (found !== undefined) {
            found.expires = latest(found.expires, expires);
            if (found.until >= until) {
                return;
            }
        }
        if (found === undefined) {
            this.#values.set(value, { secret, until, expires });
        } else {
            found.secret = secret;
            found.until = until;
        }
        this.#built = undefined;
        this.#next = Math.min(this.#next, until);
        if (this.#values.size > this.#many && this.#crowded === 'not') {
            this.#crowded = 'unsaid';
        }
    }

    /**
     * Every value held until a time already past let go, where there is a clock: a value is held
     * through its time. Until the earliest time a value is held to has passed, nothing is let go,
     * and the redactor made stays.
     *
     * Everything that learns a value or asks of those held begins with it, so how they are held is
     * settled here.
     */
    #prune(): void {
        this.#settled = true;
        const now = this.#now();
        if (now === undefined || Number.isNaN(now) || this.#next >= now) {
            return;
        }
        this.#built = undefined;
        // Not by spreading the times into `Math.min`: a call takes some hundred thousand arguments
        // at the most, and that many values may be held.
        let next = EVER;
        for (const [value, entry] of this.#values) {
            if (entry.until < now) {
                this.#values.delete(value);
            } else {
                next = Math.min(next, entry.until);
            }
        }
        this.#next = next;
        if (this.#values.size <= this.#many) {
            this.#crowded = 'not';
        }
    }

    /** Each value held of at least the shortest length, in each spelling where it is to be spelled. */
    #known(): Secret[] {
        const long = Array.from(this.#values.values(), (entry) => entry.secret).filter(
            (secret) => Array.from(secret.expose()).length >= this.#shortest,
        );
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
 * `seconds` in milliseconds, where they are a length of time: a margin below none would let a value go
 * before it expires.
 */
function lasting(seconds: number): number {
    // What a duration of the Rust crate holds: 64 bits of whole seconds.
    if (!(seconds >= 0 && seconds < 2 ** 64)) {
        throw new RangeError(
            'the seconds are no duration: not a number, below none, or past what one holds',
        );
    }
    return seconds * 1000;
}

/** The later of two times in milliseconds, where either is one. */
function latest(held: number | undefined, given: number | undefined): number | undefined {
    if (held === undefined) {
        return given;
    }
    return given === undefined ? held : Math.max(held, given);
}

/**
 * The time `by` milliseconds after `from`, or for as long as the process runs where that is no time
 * there is: before the first, past the last, or not a number.
 */
function after(from: number, by: number): number {
    const at = from + by;
    return Number.isNaN(at) || at < EARLIEST_TIMESTAMP_MILLIS || at > LATEST_TIMESTAMP_MILLIS
        ? EVER
        : at;
}

/**
 * `secret`, and each of its lines, derived from it. A value of one line is its own line, given twice,
 * and a value held twice is held once.
 *
 * A line ends where the rules end one: at a `\n` or a `\r`, the lone `\r` of a value written with
 * classic Mac OS line ends included. A value is found in a text line by line, so a line of it that
 * a text may write alone is held alone. The empty line between the two of a `\r\n`, and the one
 * after a last line end, are blank, and no blank value is held.
 */
function parts(secret: Secret): Secret[] {
    const value = secret.expose();
    return [value, ...value.split(/[\n\r]/)].map((part) => secret.derived(part));
}
