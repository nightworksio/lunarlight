// How much of a file the reader will take. A cap on an upload is a cap on the file, not on what the
// file expands into, so each thing that grows with the input has a limit of its own, and a file
// past one is refused with the limit named, before anything is built from it.

import { lineTooLong, tooLarge, tooManyEntries, tooManyLines } from './refused.ts';
import { bytesOf } from './text.ts';

/** The limits a file is held to: the Rust crate's, in the same units. */
export interface Held {
    readonly bytes: number;
    readonly line: number;
    readonly lines: number;
    readonly field: number;
    readonly cells: number;
    readonly file_cells: number;
    readonly entries: number;
    readonly depth: number;
}

/** The defaults, which fit every statement a bank exports for one account over several years. */
export const DEFAULTS: Held = {
    bytes: 16 * 1024 * 1024,
    line: 65_536,
    lines: 100_000,
    field: 16_384,
    cells: 16_384,
    file_cells: 1_048_576,
    entries: 20_000,
    depth: 64,
};

/** The earliest year a reader reads in: the Rust crate's. */
export const EARLIEST_YEAR = -32_768;

/** The latest year a reader reads in: the Rust crate's. */
export const LATEST_YEAR = 32_767;

/** What a reader is told besides the file. */
export interface Told {
    readonly limits: Held;
    /** The year the file is read in, which settles a two-digit year. */
    readonly year: number;
}

/** Refuses `bytes` when they are more than the limit. Every reader asks this first. */
export function admit(limits: Held, bytes: Uint8Array): void {
    if (bytes.length > limits.bytes) {
        throw tooLarge(limits.bytes);
    }
}

/** Refuses the line numbered `line` when it is too long, or the file has run past its lines. */
export function admitLine(limits: Held, line: number, text: string): void {
    if (line > limits.lines) {
        throw tooManyLines(limits.lines);
    }
    if (bytesOf(text) > limits.line) {
        throw lineTooLong(line, limits.line);
    }
}

/** Refuses a file whose entries now number `count`, when that is past the limit. */
export function admitEntries(limits: Held, count: number): void {
    if (count > limits.entries) {
        throw tooManyEntries(limits.entries);
    }
}
