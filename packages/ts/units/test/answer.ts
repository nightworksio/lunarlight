// What this package answers for a vector of `vectors/units/`, whose shapes are written at the head
// of `crates/lunarlight-units/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`; a count of bytes is a decimal text.

import { type Fields, fields, optional, text } from '../../tools/vectors.ts';
import { type Bare, Places, type System, read, write } from '../src/index.ts';

const SYSTEMS: readonly unknown[] = ['decimal', 'binary'];
const BARES: readonly unknown[] = ['refused', ...SYSTEMS];

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'write': {
            const { bytes, system, places } = fields(rest, ['bytes', 'system', 'places']);
            const asked = places === undefined ? Places.ONE : Places.of(Number(places));
            if (!SYSTEMS.includes(system) || asked === undefined || typeof places === 'string') {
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
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
