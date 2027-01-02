// Whether a document type puts a browser in quirks mode, as the `xml` crate's HTML reader decides
// it.
//
// Of all a browser does differently in quirks mode, one thing changes where an element ends: in
// quirks mode a `<table>` does not end an open `p`. A document with no document type is read in
// quirks mode, as is one whose document type names an old version of HTML. The lists are WHATWG's,
// from "The initial insertion mode" of the HTML Living Standard, under CC BY 4.0.

import { lower, sameAscii } from '@nightworksio/lunarlight-shared';

/** The public identifiers that start a document type in quirks mode, whatever their case. */
const PREFIXES: readonly string[] = [
    '+//silmaril//dtd html pro v0r11 19970101//',
    '-//as//dtd html 3.0 aswedit + extensions//',
    '-//advasoft ltd//dtd html 3.0 aswedit + extensions//',
    '-//ietf//dtd html 2.0 level 1//',
    '-//ietf//dtd html 2.0 level 2//',
    '-//ietf//dtd html 2.0 strict level 1//',
    '-//ietf//dtd html 2.0 strict level 2//',
    '-//ietf//dtd html 2.0 strict//',
    '-//ietf//dtd html 2.0//',
    '-//ietf//dtd html 2.1e//',
    '-//ietf//dtd html 3.0//',
    '-//ietf//dtd html 3.2 final//',
    '-//ietf//dtd html 3.2//',
    '-//ietf//dtd html 3//',
    '-//ietf//dtd html level 0//',
    '-//ietf//dtd html level 1//',
    '-//ietf//dtd html level 2//',
    '-//ietf//dtd html level 3//',
    '-//ietf//dtd html strict level 0//',
    '-//ietf//dtd html strict level 1//',
    '-//ietf//dtd html strict level 2//',
    '-//ietf//dtd html strict level 3//',
    '-//ietf//dtd html strict//',
    '-//ietf//dtd html//',
    '-//metrius//dtd metrius presentational//',
    '-//microsoft//dtd internet explorer 2.0 html strict//',
    '-//microsoft//dtd internet explorer 2.0 html//',
    '-//microsoft//dtd internet explorer 2.0 tables//',
    '-//microsoft//dtd internet explorer 3.0 html strict//',
    '-//microsoft//dtd internet explorer 3.0 html//',
    '-//microsoft//dtd internet explorer 3.0 tables//',
    '-//netscape comm. corp.//dtd html//',
    '-//netscape comm. corp.//dtd strict html//',
    "-//o'reilly and associates//dtd html 2.0//",
    "-//o'reilly and associates//dtd html extended 1.0//",
    "-//o'reilly and associates//dtd html extended relaxed 1.0//",
    '-//sq//dtd html 2.0 hotmetal + extensions//',
    '-//softquad software//dtd hotmetal pro 6.0::19990601::extensions to html 4.0//',
    '-//softquad//dtd hotmetal pro 4.0::19970916::extensions to html 4.0//',
    '-//spyglass//dtd html 2.0 extended//',
    '-//sun microsystems corp.//dtd hotjava html//',
    '-//sun microsystems corp.//dtd hotjava strict html//',
    '-//w3c//dtd html 3 1995-03-24//',
    '-//w3c//dtd html 3.2 draft//',
    '-//w3c//dtd html 3.2 final//',
    '-//w3c//dtd html 3.2//',
    '-//w3c//dtd html 3.2s draft//',
    '-//w3c//dtd html 4.0 frameset//',
    '-//w3c//dtd html 4.0 transitional//',
    '-//w3c//dtd html experimental 19960712//',
    '-//w3c//dtd html experimental 970421//',
    '-//w3c//dtd w3 html//',
    '-//w3o//dtd w3 html 3.0//',
    '-//webtechs//dtd mozilla html 2.0//',
    '-//webtechs//dtd mozilla html//',
];

/** The public identifiers that are in quirks mode as they are. */
const WHOLE: ReadonlySet<string> = new Set([
    '-//w3o//dtd w3 html strict 3.0//en//',
    '-/w3c/dtd html 4.0 transitional/en',
    'html',
]);

/** The system identifier that is in quirks mode as it is. */
const SYSTEM = 'http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd';

/** The public identifiers that are in quirks mode when no system identifier follows them. */
const WITHOUT_SYSTEM: readonly string[] = [
    '-//w3c//dtd html 4.01 frameset//',
    '-//w3c//dtd html 4.01 transitional//',
];

/** What a document type says, as its tokenizer reads it. */
interface Declared {
    readonly name: string;
    readonly public: string | undefined;
    readonly system: string | undefined;
    /**
     * Whether it is written so that a browser reads it in quirks mode whatever it says: with an
     * identifier not written as one.
     */
    readonly forced: boolean;
}

/** Whether `char` is space as HTML's tokenizer counts it. */
const isSpace = (char: string): boolean =>
    char === '\t' || char === '\n' || char === '\f' || char === '\r' || char === ' ';

/** `text` without the space it starts with. Past its end there is no character, and no space. */
function trimmedStart(text: string): string {
    let at = 0;
    while (isSpace(text.charAt(at))) {
        at += 1;
    }
    return text.slice(at);
}

/**
 * Whether a document type that holds `inner`, after `<!DOCTYPE` and its space, puts a browser in
 * quirks mode.
 */
export function quirky(inner: string): boolean {
    const declared = declare(inner);
    const id = declared.public === undefined ? undefined : lower(declared.public);
    const starts = (prefixes: readonly string[]): boolean =>
        id !== undefined && prefixes.some((prefix) => id.startsWith(prefix));
    return (
        declared.forced ||
        !sameAscii(declared.name, 'html') ||
        (id !== undefined && WHOLE.has(id)) ||
        (declared.system !== undefined && sameAscii(declared.system, SYSTEM)) ||
        starts(PREFIXES) ||
        (declared.system === undefined && starts(WITHOUT_SYSTEM))
    );
}

/**
 * What `inner` declares: a name, then `PUBLIC` and a quoted identifier with perhaps a second, or
 * `SYSTEM` and one.
 */
function declare(inner: string): Declared {
    // The name runs to the first space, or to the end, past which there is no character.
    let end = 0;
    while (inner.charAt(end) !== '' && !isSpace(inner.charAt(end))) {
        end += 1;
    }
    const name = inner.slice(0, end);
    const rest = trimmedStart(inner.slice(end));
    const declared = { name, public: undefined, system: undefined, forced: false };
    if (rest === '') {
        return declared;
    }
    const keyword = rest.slice(0, 6);
    const after = trimmedStart(rest.slice(6));
    if (sameAscii(keyword, 'public')) {
        const found = quoted(after);
        if (found === undefined) {
            return { ...declared, forced: true };
        }
        const [id, next] = found;
        const system = trimmedStart(next);
        if (system === '') {
            return { ...declared, public: id };
        }
        const other = quoted(system)?.[0];
        return { ...declared, public: id, system: other, forced: other === undefined };
    }
    if (sameAscii(keyword, 'system')) {
        const system = quoted(after)?.[0];
        return { ...declared, system, forced: system === undefined };
    }
    return { ...declared, forced: true };
}

/**
 * The identifier `text` starts with between quotes, and what follows it. One the document type
 * ends inside forces quirks mode, as having no quotes does.
 */
function quoted(text: string): readonly [string, string] | undefined {
    const quote = text.charAt(0);
    if (quote !== '"' && quote !== "'") {
        return undefined;
    }
    const close = text.indexOf(quote, 1);
    return close === -1 ? undefined : [text.slice(1, close), text.slice(close + 1)];
}
