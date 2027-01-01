// What this package answers for a vector of `vectors/xml/`, whose shapes are written at the head of
// `crates/lunarlight-xml/tests/vectors.rs`. The kind of a case is its first two directories, which
// `cases.ts` hands over as `kind`.

import { lossy, utf8 } from '@nightworksio/lunarlight-shared';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { CONTROLS, type Controls, HtmlEscape, HtmlReader, unescape } from '../src/index.ts';

/** The elements whose raw text a browser reads the references of. */
const ESCAPABLE: ReadonlySet<string> = new Set(['title', 'textarea']);

/** What a control character is written as, `kept` where the vector leaves it out. */
function controls(value: unknown): Controls {
    const named = value === undefined ? 'kept' : text(value);
    const found = CONTROLS.find((one) => one === named);
    if (found === undefined) {
        throw new TypeError(`${named} is no way of writing a control character`);
    }
    return found;
}

/** Whether the quotes are escaped, as they are where the vector leaves it out. */
function quotes(value: unknown): boolean {
    if (value === undefined) {
        return true;
    }
    if (typeof value !== 'boolean') {
        throw new TypeError(`${JSON.stringify(value)} is no boolean`);
    }
    return value;
}

/** `raw` as a CDATA section or the text of a `script` says it: each line's end made `\n`. */
function literal(raw: string): string {
    return raw.replaceAll('\r\n', '\n').replaceAll('\r', '\n');
}

/**
 * What the page `html` says in order, read as deep as 128 elements, as the crate's runner says it:
 * each element as `<` and its name, its attributes as `@name=value`, and its end as `>`; text and
 * CDATA side by side as one `t` and what they say; a comment as `!` and a document type as `d`,
 * each with what it holds. A tag that is no part of the elements says nothing, as the crate's tree
 * holds none.
 */
function tree(html: string): string[] {
    const bytes = utf8(html);
    const of = (start: number, end: number): string => lossy(bytes.subarray(start, end));
    const reader = new HtmlReader(bytes, 128);
    const parts: string[] = [];
    // The names of the elements open, folded, and the run of text not yet ended.
    const open: string[] = [];
    let run = '';
    const part = (said: string): void => {
        if (run !== '') {
            parts.push(`t${run}`);
            run = '';
        }
        parts.push(said);
    };
    for (;;) {
        const event = reader.next();
        switch (event.kind) {
            case 'start':
                part(`<${event.tag.name}`);
                parts.push(...event.tag.attributes.map(({ name, value }) => `@${name}=${value}`));
                open.push(event.tag.name.toLowerCase());
                break;
            case 'end':
                open.pop();
                part('>');
                break;
            case 'text': {
                const raw = of(event.start, event.end);
                const references = !event.raw || ESCAPABLE.has(String(open.at(-1)));
                run += references ? unescape(raw) : literal(raw);
                break;
            }
            case 'other':
                if (event.part === 'cdata') {
                    run += literal(of(...event.holds));
                } else if (event.part !== 'stray') {
                    part(`${event.part === 'comment' ? '!' : 'd'}${of(...event.holds)}`);
                }
                break;
            case 'eof':
                if (run !== '') {
                    parts.push(`t${run}`);
                }
                return parts;
        }
    }
}

/** What the package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    switch (input['kind']) {
        case 'html/escape': {
            const read = fields(input, ['kind', 'text', 'quotes', 'controls']);
            return new HtmlEscape(controls(read['controls']), quotes(read['quotes'])).escape(
                text(read['text']),
            );
        }
        case 'html/text': {
            const read = fields(input, ['kind', 'text', 'controls']);
            return new HtmlEscape(controls(read['controls'])).text(text(read['text']));
        }
        case 'html/tree':
            return tree(text(fields(input, ['kind', 'text'])['text']));
        default:
            throw new Error(`no kind of case ${String(input['kind'])}`);
    }
}
