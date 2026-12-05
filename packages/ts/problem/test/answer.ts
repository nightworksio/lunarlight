// What this package answers for a line the Rust crate answered, here and inside workerd: everything
// the probe in `rust/probe` writes, as a digest.

import { type Fields, text } from '../../tools/vectors.ts';
import {
    Withholder,
    isSecret,
    login,
    withheld,
    withheldBy,
    withheldText,
    withoutCredentials,
    withoutQuery,
} from '../src/index.ts';

/** The digest of what this package makes of the `line` of an input. */
export function answer({ line }: Fields): string {
    return digest(canonical(answered(text(line))));
}

const worded = Withholder.of('(set, not shown)') ?? Withholder.of();

/** What this package makes of `line`, in the shape the probe writes. */
export function answered(line: string): unknown {
    return {
        withheld: withheld(line),
        text: withheldText(line),
        query: withoutQuery(line),
        credentials: withoutCredentials(line),
        none: withheldBy(line, () => false),
        all: withheldBy(line, () => true),
        secret: isSecret(line),
        login: login(line) ?? null,
        worded: worded.withheldText(line),
        marker: Withholder.of(line) !== undefined,
    };
}

/** `value` as JSON whose fields are in one order. */
export function canonical(value: unknown): string {
    return JSON.stringify(value, (_, held: unknown) =>
        typeof held === 'object' && held !== null && !Array.isArray(held)
            ? Object.fromEntries(Object.entries(held).sort())
            : held,
    );
}

/** A short digest of `text`: FNV-1a of its UTF-16 units, which is enough to tell two apart. */
export function digest(text: string): string {
    let hash = 0x811c_9dc5;
    for (let at = 0; at < text.length; at++) {
        hash = Math.imul(hash ^ text.charCodeAt(at), 0x0100_0193);
    }
    return (hash >>> 0).toString(16).padStart(8, '0');
}
