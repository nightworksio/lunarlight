import { MOST_U64 } from '@nightworksio/lunarlight-shared';

import { STEP, type System, type Unit, UNITS_OF, bytesOf } from './unit.ts';

/**
 * The most places after the point a size is written with. Each decimal unit is a thousand of the
 * one below it, so a fourth place says what the next unit down says better; a binary one is near
 * enough the same.
 */
export const MOST_PLACES = 3;

/** How many places after the point a size is written with, from 0 to {@link MOST_PLACES}. */
export class Places {
    /**
     * One place: enough to tell 1.4 GB from 1.5 GB, and a size whose point is how much room there
     * is reads no better to the byte.
     */
    static readonly ONE: Places = new Places(1);

    readonly #places: number;

    private constructor(places: number) {
        this.#places = places;
    }

    /** `places` places, where that is a whole number from 0 to {@link MOST_PLACES}. */
    static of(places: number): Places | undefined {
        return Number.isInteger(places) && places >= 0 && places <= MOST_PLACES
            ? new Places(places)
            : undefined;
    }

    /** How many places. */
    get(): number {
        return this.#places;
    }
}

/**
 * A count of bytes rounded into the unit it is written in: the number and the unit.
 *
 * Written as a text it is `1.5 GB`: the number with a point, never a comma, and as many places as
 * asked for, a zero kept, then a space and the unit's symbol. A caller that writes a number the way
 * a language does, as `Intl.NumberFormat` would, takes {@link Written.whole}, {@link
 * Written.fraction} and {@link Written.unit} and writes them itself.
 */
export class Written {
    readonly #scaled: bigint;
    readonly #places: number;
    readonly #unit: Unit;

    private constructor(scaled: bigint, places: number, unit: Unit) {
        this.#scaled = scaled;
        this.#places = places;
        this.#unit = unit;
    }

    /**
     * `bytes` in the largest unit of `system` it fills at least one of, rounded to `places` places,
     * the nearest of two equally near being the larger; a `RangeError` where `bytes` is no count of
     * 64 bits, as Rust's `u64` holds one.
     *
     * Bytes are written whole, with no places: `512 B`. Where the number rounds up to a whole next
     * unit, it is written in that unit, so 999,999 bytes are `1.0 MB` and never `1000.0 kB`; the exa
     * units have none above them. Every step is in `bigint`, so no floating point rounds a size
     * another way: a size exactly between two that can be written, such as 1,050,000 bytes to one
     * place, is the larger, `1.1 MB`, as `Intl.NumberFormat` rounds a half by default.
     */
    static of(bytes: bigint | number, system: System, places: Places = Places.ONE): Written {
        const count = countOf(bytes);
        const units = UNITS_OF[system];
        for (let at = 0; ; at += 1) {
            // The most a count of 64 bits is, 16 EiB, is below a step of the last unit, so the
            // last one is written in at the latest, and `at` is one of them.
            const [unit] = units.slice(at) as [Unit];
            const digits = unit === 'B' ? 0 : places.get();
            const scale = 10n ** BigInt(digits);
            const scaled = rounded(count * scale, bytesOf(unit));
            // From bytes up, a number that rounds to `step` or more of a unit is one or more of the
            // next, and is written in that: the largest unit it fills, or the next where it rounds
            // up to a whole one of it.
            if (scaled < STEP[system] * scale) {
                return new Written(scaled, digits, unit);
            }
        }
    }

    /** The unit it is written in. */
    unit(): Unit {
        return this.#unit;
    }

    /** How many places it is written with: none for bytes, and as many as asked for otherwise. */
    places(): number {
        return this.#places;
    }

    /** The number before the point. */
    whole(): bigint {
        return this.#scaled / 10n ** BigInt(this.#places);
    }

    /** The places after the point, as one number: `5n` for `1.5 GB`, and `50n` for `1.050 GB`. */
    fraction(): bigint {
        return this.#scaled % 10n ** BigInt(this.#places);
    }

    toString(): string {
        const fraction =
            this.#places === 0 ? '' : `.${this.fraction().toString().padStart(this.#places, '0')}`;
        return `${this.whole().toString()}${fraction} ${this.#unit}`;
    }
}

/**
 * `bytes` written in the largest unit of `system` it fills, to `places` places, as {@link
 * Written.of} rounds it: `1.5 GB`, `1.4 GiB`, `512 B`.
 */
export function write(bytes: bigint | number, system: System, places: Places = Places.ONE): string {
    return Written.of(bytes, system, places).toString();
}

/** `top ÷ bottom`, rounded to the nearest whole number, a half up. @internal */
export function rounded(top: bigint, bottom: bigint): bigint {
    return (2n * top + bottom) / (2n * bottom);
}

/** `bytes` as a count of 64 bits; a `RangeError` where it is none. */
function countOf(bytes: bigint | number): bigint {
    let count = -1n;
    if (typeof bytes === 'bigint') {
        count = bytes;
    } else if (Number.isSafeInteger(bytes)) {
        count = BigInt(bytes);
    }
    // The most a count of bytes is that a size is written from is the most of Rust's `u64`.
    if (count < 0n || count > MOST_U64) {
        throw new RangeError(`a size is a count of bytes of 64 bits, not ${String(bytes)}`);
    }
    return count;
}
