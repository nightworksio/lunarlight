// Cutting an MT940 file into its fields. A field opens on a line that starts with its tag between
// colons, `:61:`, and runs over the lines that follow until the next tag or the `-` that ends a
// message. Some exporters wrap each message in the SWIFT envelope, `{1:…}{2:…}{4:` before it and
// `-}` after, and some do not.

import { type Held, admitLine } from '../ceiling.ts';
import { fieldTooLong } from '../refused.ts';
import { bytesOf, lines } from '../text.ts';

/** A field: its tag, what follows the tag over its lines, and the line it opens on. */
export interface Field {
    readonly tag: string;
    content: string;
    readonly line: number;
}

/** The tag and the rest of `line`, where it opens a field: two digits, and a capital or none. */
function opening(line: string): [string, string] | undefined {
    const found = /^:([0-9]{2}[A-Z]?):/.exec(line);
    return found ? [String(found[1]), line.slice(found[0].length)] : undefined;
}

/** The fields of `text`, each held to the ceilings. */
export function fields(text: string, ceilings: Held): Field[] {
    const found: Field[] = [];
    let open: Field | undefined;
    for (const [index, raw] of lines(text).entries()) {
        const number = index + 1;
        admitLine(ceilings, number, raw);
        // Block 4 of the envelope holds the message, and its first field may share the line with
        // the block's opening.
        const block = raw.lastIndexOf('{4:');
        const enveloped = block >= 0;
        const line = enveloped ? raw.slice(block + 3) : raw;
        const ends = enveloped || line === '-' || line.startsWith('-}');
        const opened = opening(line);
        if (opened !== undefined) {
            if (open !== undefined) {
                found.push(open);
            }
            open = { tag: opened[0], content: opened[1], line: number };
        } else if (ends) {
            if (open !== undefined) {
                found.push(open);
            }
            open = undefined;
        } else if (open !== undefined) {
            open.content += `\n${line}`;
        }
        if (open !== undefined && bytesOf(open.content) > ceilings.field) {
            throw fieldTooLong(number, ceilings.field);
        }
    }
    if (open !== undefined) {
        found.push(open);
    }
    for (const field of found) {
        field.content = field.content.replace(/[\r\n]+$/, '');
    }
    return found;
}
