// What this package answers for a vector of `vectors/units/`, whose shapes are written at the head
// of `crates/lunarlight-units/tests/vectors.rs`. The kind of a case is its directory, the first
// two below `duration/` and `rate/`, which `cases.ts` hands over as `kind`; a count of bytes is a
// decimal text, a length of time a number of milliseconds, and one read in decimal a decimal text
// of nanoseconds. A length past the most is written by no language, which `writeDuration` says by
// a `RangeError` and a vector by `null`.

import { type Fields, fields, number, optional, text } from '../../tools/vectors.ts';
import {
    type Bare,
    Places,
    Rate,
    type System,
    TimeError,
    UnitsError,
    read,
    readDecimalDuration,
    readDuration,
    readTimeUnit,
    write,
    writeDuration,
} from '../src/index.ts';

/** What a refusal names beside its kind: the symbol a slip of a unit meant, where it has one. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    const meant =
        error instanceof UnitsError || error instanceof TimeError ? error.meant : undefined;
    return meant === undefined ? {} : { meant };
}

const SYSTEMS: readonly unknown[] = ['decimal', 'binary'];
const BARES: readonly unknown[] = ['refused', ...SYSTEMS];

/** `milliseconds` written, or `null` where it is a length no language writes. */
function written(milliseconds: number): { written: string } | null {
    try {
        return { written: writeDuration(milliseconds) };
    } catch (error) {
        if (error instanceof RangeError) {
            return null;
        }
        throw error;
    }
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'write': {
            const { bytes, system, places } = fields(rest, ['bytes', 'system', 'places']);
            const asked = places === undefined ? Places.ONE : Places.of(number(places));
            if (!SYSTEMS.includes(system) || asked === undefined) {
                throw new TypeError(`${JSON.stringify(rest)} asks for no size this writes`);
            }
            return { written: write(BigInt(text(bytes)), system as System, asked) };
        }
        case 'read': {
            const { text: written, bare } = fields(rest, ['text', 'bare']);
            const meant = optional(bare) ?? 'refused';
            if (!BARES.includes(meant)) {
                throw new TypeError(`${meant} is no meaning of a bare letter`);
            }
            return { bytes: read(text(written), meant as Bare).toString() };
        }
        case 'duration/read':
            return { milliseconds: readDuration(text(fields(rest, ['text'])['text'])) };
        case 'duration/decimal': {
            const { text: written, unit } = fields(rest, ['text', 'unit']);
            return readDecimalDuration(text(written), readTimeUnit(text(unit)))?.toString() ?? null;
        }
        case 'duration/write':
            return written(number(fields(rest, ['milliseconds'])['milliseconds']));
        case 'rate/read': {
            const rate = Rate.read(text(fields(rest, ['text'])['text']));
            return { count: rate.count, per: rate.per, written: rate.toString() };
        }
        case 'rate/exceeds': {
            const { rate, other } = fields(rest, ['rate', 'other']);
            return Rate.read(text(rate)).exceeds(Rate.read(text(other)));
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
