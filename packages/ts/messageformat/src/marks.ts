// The marks in what a message says: its markup, and the tags in its text, each as its kind
// (`open`, `close` or `standalone`), its name and where it is.
import type { Pattern, Text } from './tree.ts';

export type Mark = readonly ['open' | 'close' | 'standalone', string, number, number];

/** Tags that nothing closes. */
const VOID: ReadonlySet<string> = new Set(['br', 'hr', 'img', 'input', 'wbr']);

/** The marks of a pattern, without those of the variants within it. */
export function marksOf(pattern: Pattern): Mark[] {
    const marks = new Marks();
    for (const part of pattern) {
        if (part.type === 'text') {
            marks.text(part);
        } else if (part.type === 'markup') {
            marks.found.push([part.kind, part.name, part.start, part.end]);
        }
    }
    return marks.found;
}

/** The marks that open something nothing closes, or close what is not open. */
export function unpaired(marks: readonly Mark[]): Mark[] {
    const open: Mark[] = [];
    const lonely: Mark[] = [];
    for (const mark of marks) {
        if (mark[0] === 'open') {
            open.push(mark);
        } else if (mark[0] === 'close') {
            if (open.at(-1)?.[1] === mark[1]) {
                open.pop();
            } else {
                lonely.push(mark);
            }
        }
    }
    return [...lonely, ...open];
}

class Marks {
    readonly found: Mark[] = [];
    /** The tag whose `>` is still to come: its attributes may have values in them, as in `<a href="{url}">`. */
    #within: Mark | undefined = undefined;

    text(part: Text): void {
        let rest = part.text;
        for (;;) {
            if (this.#within !== undefined) {
                const close = rest.indexOf('>');
                if (close < 0) {
                    return;
                }
                const inside = rest.slice(0, close);
                const [kind, name, start, end] = this.#within;
                const alone = inside.endsWith('/') || VOID.has(name);
                this.found.push([alone ? 'standalone' : kind, name, start, end]);
                this.#within = undefined;
                rest = rest.slice(close + 1);
            }
            const open = rest.indexOf('<');
            if (open < 0) {
                return;
            }
            rest = rest.slice(open + 1);
            this.#within = tag(rest, part);
        }
    }
}

/** The tag whose `<` is before `text`, if it is one. */
function tag(text: string, part: Text): Mark | undefined {
    const close = text.startsWith('/');
    const name = (close ? text.slice(1) : text).replace(/[^A-Za-z0-9-][\s\S]*$/, '');
    return /^[A-Za-z]/.test(name)
        ? [close ? 'close' : 'open', name, part.start, part.end]
        : undefined;
}
