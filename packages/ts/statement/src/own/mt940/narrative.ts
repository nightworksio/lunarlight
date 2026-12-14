// Reading the narrative of an entry, field 86. Banks that follow the German convention structure it:
// a three-digit business transaction code, then subfields that each open with `?` and two digits.
// `?20` to `?29` and `?60` to `?65` hold the purpose, `?31` the counterparty's account and `?32`,
// `?33` their name. Inside the purpose, SEPA details follow keywords such as `EREF+` and `SVWZ+`.
// Other banks structure it with code words between slashes, which `coded.ts` reads. A narrative
// structured in neither way is free text.

import { coded } from './coded.ts';
import { number } from '../date.ts';
import { collapse, digits, stated, trim } from '../text.ts';

/** The SEPA keywords of a purpose, in the order an entry's `raw` lists them. */
const KEYWORDS = [
    'EREF',
    'MREF',
    'CRED',
    'SVWZ',
    'KREF',
    'PURP',
    'IBAN',
    'ABWA',
    'MDAT',
    'COAM',
    'OAMT',
];

/** What stands before a BIC in a purpose. */
const BIC = 'BIC ';

/** A keyword and the `+` after it, wherever it stands. */
const KEYWORD = new RegExp(String.raw`(${KEYWORDS.join('|')})\+`);

/** Where a keyword's value ends: at a `BIC `, or at a keyword between two `+`. */
const BOUNDARY = new RegExp(String.raw`${BIC}|\+${KEYWORD.source}`);

/** What a narrative says. */
export interface Narrative {
    readonly code: string | undefined;
    readonly name: string | undefined;
    account: string | undefined;
    description: string | undefined;
    /** Each keyword and its value, in the order an entry's `raw` lists them. */
    readonly keywords: readonly (readonly [string, string])[];
    /** Whether it is written with code words between slashes. */
    readonly coded: boolean;
}

/** An empty narrative. */
export const NONE: Narrative = {
    code: undefined,
    name: undefined,
    account: undefined,
    description: undefined,
    keywords: [],
    coded: false,
};

/** The value of `keyword` in `narrative`, where it has one. */
export function keyword(narrative: Narrative, keyword: string): string | undefined {
    return narrative.keywords.find(([name]) => name === keyword)?.[1];
}

/** The subfields of `body`, each by its number, the text of a number written twice joined. */
function subfields(body: string): Map<number, string> {
    const found = new Map<number, string>();
    for (const part of body
        .replace(/[\r\n]/g, '')
        .split('?')
        .slice(1)) {
        // A part of one digit names a subfield below ten, which no narrative reads.
        const code = number(part.slice(0, 2));
        if (code === undefined) {
            continue;
        }
        found.set(code, (found.get(code) ?? '') + part.slice(2));
    }
    return found;
}

function joined(subfields: Map<number, string>, codes: readonly number[]): string {
    return codes.map((code) => subfields.get(code) ?? '').join('');
}

/** Where a keyword's value that starts at `from` ends: at the next boundary, or the purpose's end. */
function valueEnd(purpose: string, from: number): number {
    const found = purpose.slice(from).search(BOUNDARY);
    return found < 0 ? purpose.length : from + found;
}

/**
 * The first keyword followed by `+` at or after `at`, and where it starts. Where two start at one
 * place, the first of the list is taken.
 */
function nextKeyword(purpose: string, at: number): [number, string] | undefined {
    const found = KEYWORD.exec(purpose.slice(at));
    return found === null ? undefined : [at + found.index, String(found[1])];
}

/** The keywords of a purpose and their values, the last of a keyword written twice kept. */
function keywords(purpose: string): [string, string][] {
    let found: [string, string][] = [];
    let at = 0;
    for (let next = nextKeyword(purpose, at); next !== undefined; next = nextKeyword(purpose, at)) {
        const [start, keyword] = next;
        const from = start + keyword.length + 1;
        const end = valueEnd(purpose, from);
        const value = purpose.slice(from, end);
        found = found.filter(([known]) => known !== keyword);
        if (value !== '') {
            found.push([keyword, value]);
        }
        at = end;
    }
    // Only the first `BIC ` that has anything after it is read, and a value of nothing but spaces
    // is no value.
    let bic: string | undefined;
    for (let start = purpose.indexOf(BIC); start >= 0; start = purpose.indexOf(BIC, start + 1)) {
        const from = start + BIC.length;
        if (from < purpose.length) {
            const first = String.fromCodePoint(Number(purpose.codePointAt(from))).length;
            bic = stated(purpose.slice(from, valueEnd(purpose, from + first)));
            break;
        }
    }
    found.sort(([one], [other]) => KEYWORDS.indexOf(one) - KEYWORDS.indexOf(other));
    if (bic !== undefined) {
        found.push(['BIC', bic]);
    }
    return found;
}

/** The purpose without its keywords, their values and its BIC, as one line. */
function unmarked(purpose: string): string {
    let kept = '';
    let rest = purpose;
    for (let next = nextKeyword(rest, 0); next !== undefined; next = nextKeyword(rest, 0)) {
        const [start, keyword] = next;
        kept += rest.slice(0, start);
        const value = rest.slice(start + keyword.length + 1);
        const end = value.indexOf('+');
        rest = end < 0 ? '' : value.slice(end);
    }
    kept += rest;
    let withoutBic = '';
    rest = kept;
    for (let at = rest.indexOf(BIC); at >= 0; at = rest.indexOf(BIC)) {
        const after = rest.slice(at + BIC.length);
        const end = !after.includes('+') ? after.length : after.indexOf('+');
        withoutBic += rest.slice(0, at);
        if (end === 0) {
            withoutBic += BIC;
            rest = after;
        } else {
            rest = after.slice(end);
        }
    }
    withoutBic += rest;
    return collapse(withoutBic);
}

/** What field 86 `content` says. */
export function parse(content: string): Narrative {
    const read = coded(content);
    if (read !== undefined) {
        return read;
    }
    const trimmed = trim(content);
    // The code is digits, so every subfield is after it, and a text too short for a code holds no
    // subfield.
    const code = trimmed.slice(0, 3);
    if (!digits(code) || !trimmed.includes('?')) {
        return { ...NONE, description: stated(trimmed) };
    }
    const found = subfields(trimmed);
    const purpose = joined(found, [20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 60, 61, 62, 63, 64, 65]);
    const narrative: Narrative = {
        code,
        name: stated(joined(found, [32, 33])),
        account: stated(joined(found, [31])),
        description: undefined,
        keywords: keywords(purpose),
        coded: false,
    };
    narrative.account ??= keyword(narrative, 'IBAN');
    const named = keyword(narrative, 'SVWZ');
    narrative.description =
        (named === undefined ? undefined : stated(named)) ?? stated(unmarked(purpose));
    return narrative;
}
