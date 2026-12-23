// What the layouts of Rust and of TypeScript share: how wide a text is, and how the lines either
// makes of one are written.

import type { Writer } from '../writer.ts';

/**
 * How many columns `text` takes: a character each, which is what both formatters count for every
 * character a terminal shows one column wide.
 */
export function width(text: string): number {
    return Array.from(text).length;
}

/** Writes each of `lines` at the writer's depth. */
export function put(writer: Writer, lines: readonly string[]): void {
    for (const line of lines) {
        writer.line(line);
    }
}
