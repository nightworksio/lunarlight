// How much of a file the reader will take. A cap on an upload is a cap on the file, not on what the
// file expands into, so each thing that grows with the input has a ceiling of its own, and a file
// past one is refused with the ceiling named, before anything is built from it.

import { lineTooLong, tooLarge, tooManyEntries, tooManyLines } from './refused.ts';
import { bytesOf } from './text.ts';

/** The ceilings a file is held to: the Rust crate's, in the same units. */
export interface Held {
    readonly bytes: number;
    readonly line: number;
    readonly lines: number;
    readonly field: number;
    readonly entries: number;
    readonly depth: number;
}

/** The defaults, which fit every statement a bank exports for one account over several years. */
export const DEFAULTS: Held = {
    bytes: 16 * 1024 * 1024,
    line: 65_536,
    lines: 100_000,
    field: 16_384,
    entries: 20_000,
    depth: 64,
};

/** What a reader is told besides the file. */
export interface Told {
    readonly ceilings: Held;
    /** The year the file is read in, which settles a two-digit year. */
    readonly year: number;
}

/** Refuses `bytes` when they are more than the ceiling. Every reader asks this first. */
export function admit(ceilings: Held, bytes: Uint8Array): void {
    if (bytes.length > ceilings.bytes) {
        throw tooLarge(ceilings.bytes);
    }
}

/** Refuses the line numbered `line` when it is too long, or the file has run past its lines. */
export function admitLine(ceilings: Held, line: number, text: string): void {
    if (line > ceilings.lines) {
        throw tooManyLines(ceilings.lines);
    }
    if (bytesOf(text) > ceilings.line) {
        throw lineTooLong(line, ceilings.line);
    }
}

/** Refuses a file whose entries now number `count`, when that is past the ceiling. */
export function admitEntries(ceilings: Held, count: number): void {
    if (count > ceilings.entries) {
        throw tooManyEntries(ceilings.entries);
    }
}
