// Reading a field 86 that is structured with code words between slashes, in the two layouts the
// banks that write them describe.
//
// Code words closed by a slash, as ING writes them: `/EREF/E2E-1//CNTP/<account>/<BIC>/<name>/<city>
// //REMI/USTD//Invoice 12/`. The code words come in one order, a subfield may hold slashes of its
// own except in `CNTP`, so a code word ends where the closing slash is followed by a code word that
// comes later in the order. `CNTP` is the counterparty, and `REMI` a code, an issuer and the
// remittance information. A line is cut at its width wherever that falls, so the lines are joined
// with nothing between them.
//
// Code words in running text, as RegioBank writes them: the first line is the counterparty's
// account, a space and their name, the second may be their address, and the code words start on a
// line of their own with `/trtp/` or `/rtyp/`, in small letters. A value runs to the next code word,
// and may hold slashes of its own.
//
// Beside such a field the customer's reference of field 61 is no end-to-end reference, so an entry
// with code words has one only from `EREF`.

import { lower as asciiLower, cut as cutAt, smallest } from '@nightworksio/lunarlight-shared';

import type { Narrative } from './narrative.ts';
import { lines, stated, trim, trimStart } from '../text.ts';

/** The code words closed by a slash, in the one order they come in. */
const ORDERED = [
    'RTRN',
    'CREF',
    'EREF',
    'PREF',
    'IREF',
    'MARF',
    'CSID',
    'CNTP',
    'REMI',
    'PURP',
    'ULTC',
    'ULTD',
    'EXCH',
    'CHGS',
];

/** The code words in running text, as they are written there, and the name each is kept under. */
const RUNNING: readonly (readonly [string, string])[] = [
    ['/ultd//name/', 'ULTD'],
    ['/ordp//id/', 'ORDP'],
    ['/benm//id/', 'BENM'],
    ['/trtp/', 'TRTP'],
    ['/rtyp/', 'RTYP'],
    ['/csid/', 'CSID'],
    ['/name/', 'NAME'],
    ['/marf/', 'MARF'],
    ['/remi/', 'REMI'],
    ['/iban/', 'IBAN'],
    ['/bic/', 'BIC'],
    ['/eref/', 'EREF'],
    ['/rtrn/', 'RTRN'],
    ['/pref/', 'PREF'],
    ['/nrtx/', 'NRTX'],
    ['/pind/', 'PIND'],
    ['/addr/', 'ADDR'],
    ['/bban/', 'BBAN'],
    ['/iref/', 'IREF'],
    ['/isdt/', 'ISDT'],
    ['/svcl/', 'SVCL'],
    ['/swoc/', 'SWOC'],
    ['/swod/', 'SWOD'],
    ['/sha1/', 'SHA1'],
];

/** What opens the code words in running text. */
const OPENING = ['/trtp/', '/rtyp/'];

type Words = [string, string][];

function word(words: Words, name: string): string | undefined {
    return words.find(([known]) => known === name)?.[1];
}

/**
 * The code word `text` opens with, by its place in the order, and what follows it. Each code word is
 * four letters, so no two open the same text.
 */
function opening(text: string): [number, string] | undefined {
    for (const [index, name] of ORDERED.entries()) {
        const marker = `/${name}/`;
        if (text.startsWith(marker)) {
            return [index, text.slice(marker.length)];
        }
    }
    return undefined;
}

/** The code words of `text`, where it is written with code words closed by a slash. */
function closed(text: string): Words | undefined {
    const found: Words = [];
    for (let next = opening(text); next !== undefined;) {
        const [index, body] = next;
        const cuts = ORDERED.slice(index + 1)
            .map((later) => body.indexOf(`//${later}/`))
            .filter((at) => at >= 0);
        const cut = cuts.length === 0 ? undefined : smallest(cuts);
        const end = cut ?? body.length;
        // The first of the two slashes closes this code word, and a slash at the end the last.
        const value =
            cut === undefined && body.endsWith('/') ? body.slice(0, -1) : body.slice(0, end);
        found.push([String(ORDERED[index]), value]);
        // What follows the cut opens with the later code word, and nothing follows the end.
        next = opening(body.slice(end + 1));
    }
    return found.length === 0 ? undefined : found;
}

function ofClosed(words: Words): Narrative {
    const party = (word(words, 'CNTP') ?? '').split('/');
    const subfield = (at: number) => {
        const written = party[at];
        return written === undefined ? undefined : stated(written);
    };
    const [account, bic, name] = [subfield(0), subfield(1), subfield(2)];
    // The remittance information follows a code and an issuer; where it has neither, it is none.
    const remitted = word(words, 'REMI')?.split('/').slice(2).join('/');
    const description = remitted === undefined ? undefined : stated(remitted);
    return {
        code: undefined,
        name,
        account,
        description,
        keywords: bic === undefined ? words : [...words, ['BIC', bic]],
        coded: true,
    };
}

/** The code words of `text`, written in running text, the first of a name kept. */
function running(text: string): Words {
    // The code words are in ASCII, so the text in small letters has every one of them at the place
    // it has in the text itself.
    const lower = asciiLower(text);
    const marks: [number, number, string][] = [];
    // Every code word opens with a slash, so the text is looked at from its start and each slash.
    for (let at = 0; at >= 0; at = lower.indexOf('/', at + 1)) {
        const last = marks.at(-1);
        const free = last === undefined || at >= last[1];
        const marker = RUNNING.find(([written]) => lower.startsWith(written, at));
        if (marker !== undefined && free) {
            marks.push([at, at + marker[0].length, marker[1]]);
        }
    }
    const found: Words = [];
    for (const [index, [, from, name]] of marks.entries()) {
        const end = marks[index + 1]?.[0] ?? text.length;
        if (word(found, name) === undefined) {
            found.push([name, trim(text.slice(from, end))]);
        }
    }
    return found;
}

function ofRunning(content: string): Narrative | undefined {
    const written = lines(content);
    const at = written.findIndex((line) => {
        const lower = asciiLower(trimStart(line));
        return OPENING.some((opening) => lower.startsWith(opening));
    });
    if (at < 0) {
        return undefined;
    }
    const keywords = running(trim(written.slice(at).join('')));
    // The line above the code words names the counterparty, and the code words say it again where
    // the bank knows more.
    const first = at === 0 ? '' : trim(String(written[0]));
    const [number, holder] = cutAt(first, ' ') ?? ['', ''];
    const told = (name: string) => {
        const value = word(keywords, name);
        return value === undefined ? undefined : stated(value);
    };
    return {
        code: undefined,
        name: told('NAME') ?? stated(holder),
        account: told('IBAN') ?? told('BBAN') ?? stated(number),
        description: told('REMI'),
        keywords,
        coded: true,
    };
}

/** What field 86 `content` says, where it is written with code words between slashes. */
export function coded(content: string): Narrative | undefined {
    const read = closed(trim(lines(content).join('')));
    return read === undefined ? ofRunning(content) : ofClosed(read);
}
