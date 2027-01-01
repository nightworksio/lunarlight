// What the layouts of Rust and of TypeScript share: how the lines either makes of a text are written.

import type { Writer } from '../writer.ts';

/** Writes each of `lines` at the writer's depth. */
export function put(writer: Writer, lines: readonly string[]): void {
    for (const line of lines) {
        writer.line(line);
    }
}
