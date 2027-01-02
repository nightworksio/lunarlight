// Changing what a JSON document says, and not one byte around it.
//
// A document that is parsed and written again has other spaces, other numbers and no member twice.
// So it is changed as text: each value is found where it stands, and what is not changed is copied.
// The text is walked once, however deep it is nested.
import {
    sameAscii,
    trimmedWhite,
    trimmedWhiteEnd,
    trimmedWhiteStart,
} from '@nightworksio/lunarlight-shared';

import { withholds } from './credentials.ts';
import { REDACTED, alone } from './marker.ts';
import { parsed } from './parse.ts';

/** What is written in place of what a document says. */
export interface Rewrite {
    /** What `text` becomes: a string, without its quotes and its escapes, the name of a member, or a whole number. */
    text(text: string): string;
    /** Whether the value `raw` goes whole, being the one of the member `name`. */
    takes(name: string, raw: string): boolean;
    /**
     * Whether `name`, standing beside a value in an object of its own, says that it is a
     * credential: `{"name": "Authorization", "value": "…"}`.
     */
    announces(name: string): boolean;
}

/** The members that name what the member `value` beside them is. */
export const NAMING: readonly string[] = ['name', 'key', 'header'];

/** The members that hold what is named beside them. */
export const NAMED: readonly string[] = ['value', 'values'];

/** A number as JSON writes one, with the spaces it allows around it. */
const NUMBER = /^[ \t\n\r]*-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?[ \t\n\r]*$/u;

/** `text` as `by` rewrites it, or nothing where it is no JSON document: an object or a list. */
export function rewritten(text: string, by: Rewrite): string | undefined {
    const start = trimmedWhiteStart(text);
    if (!start.startsWith('{') && !start.startsWith('[')) {
        return undefined;
    }
    return parsed(text) === undefined ? undefined : value(new Walk(text).value(), by);
}

/** A value of a document, with the space around it: an object, a list, or what is neither. */
interface Part {
    readonly raw: string;
    readonly members?: readonly Member[];
    /** An empty list holds one value of nothing but the space in it. */
    readonly items?: readonly [Part, ...Part[]];
}

/** A name, as it is written and as it reads, and the value after its `:`. */
interface Member {
    readonly raw: string;
    readonly name: string;
    readonly held: Part;
}

/** One walk over a document that was read before, so that what opens closes. */
class Walk {
    readonly #text: string;
    #at = 0;

    constructor(text: string) {
        this.#text = text;
    }

    /** The value that stands next, up to the sign after it. */
    value(): Part {
        const from = this.#at;
        this.#plain();
        const opens = this.#text.charAt(this.#at);
        let holds: Omit<Part, 'raw'> = {};
        if (opens === '{') {
            this.#sign();
            holds = { members: this.#members() };
        } else if (opens === '[') {
            this.#sign();
            holds = { items: this.#items() };
        }
        // The space after what closed.
        this.#plain();
        return { raw: this.#text.slice(from, this.#at), ...holds };
    }

    /** The members up to the `}` that closes them, which goes with them. */
    #members(): Member[] {
        const members: Member[] = [];
        let raw = this.#plain();
        // An empty object closes where a name would stand.
        while (this.#sign() === ':') {
            members.push({ raw, name: String(string(raw)), held: this.value() });
            if (this.#sign() !== ',') {
                break;
            }
            raw = this.#plain();
        }
        return members;
    }

    /** The items up to the `]` that closes them, which goes with them. */
    #items(): [Part, ...Part[]] {
        const items: [Part, ...Part[]] = [this.value()];
        while (this.#sign() === ',') {
            items.push(this.value());
        }
        return items;
    }

    /** The text up to the next sign that is in no string. */
    #plain(): string {
        const from = this.#at;
        let quoted = false;
        let escaped = false;
        let character = this.#text.charAt(from);
        // Past the end of the text stands nothing, which ends the walk as a sign does.
        while (quoted || !'{}[],:'.includes(character)) {
            quoted = quoted !== (character === '"' && !escaped);
            escaped = quoted && character === '\\' && !escaped;
            this.#at += 1;
            character = this.#text.charAt(this.#at);
        }
        return this.#text.slice(from, this.#at);
    }

    /** The sign that stands next. */
    #sign(): string {
        const sign = this.#text.charAt(this.#at);
        this.#at += 1;
        return sign;
    }
}

function value(part: Part, by: Rewrite): string {
    const { raw } = part;
    if (part.members !== undefined) {
        // The space between the braces names nothing.
        return part.members.length === 0 ? raw : inPlace(raw, `{${members(part.members, by)}}`);
    }
    return inPlace(
        raw,
        part.items === undefined ? plain(trimmedWhite(raw), by) : `[${items(part.items, by)}]`,
    );
}

function plain(core: string, by: Rewrite): string {
    const text = string(core);
    if (text !== undefined) {
        return changed(core, text, by.text(text));
    }
    return /^\d*$/u.test(core) ? changed(core, core, by.text(core)) : core;
}

/** `raw`, which says `text`, or `next` where that is something else. */
function changed(raw: string, text: string, next: string): string {
    if (next === text) {
        return raw;
    }
    return raw === text && NUMBER.test(next) && Number.isFinite(Number(next))
        ? next
        : JSON.stringify(next);
}

/** `written` with the space that is around `raw`. */
function inPlace(raw: string, written: string): string {
    const before = raw.length - trimmedWhiteStart(raw).length;
    const after = Math.max(trimmedWhiteEnd(raw).length, before);
    return raw.slice(0, before) + written + raw.slice(after);
}

/** A marker in place of `raw`, or `raw` where it is one. */
function taken(raw: string): string {
    const text = string(trimmedWhite(raw));
    return text !== undefined && alone(text) ? raw : inPlace(raw, JSON.stringify(REDACTED));
}

/** The text of a string, or nothing where `raw` is none. */
function string(raw: string): string | undefined {
    const core = trimmedWhite(raw);
    // A list or an object is not read to learn that it is none.
    const value = /^[[{]/u.test(core) ? undefined : parsed(core)?.value;
    return typeof value === 'string' ? value : undefined;
}

function isOneOf(name: string, of: readonly string[]): boolean {
    return of.some((one) => sameAscii(name, one));
}

function members(all: readonly Member[], by: Rewrite): string {
    const announced = all.some(({ name, held }) => {
        const said = isOneOf(name, NAMING) ? string(held.raw) : undefined;
        return said !== undefined && by.announces(said);
    });
    return all
        .map(({ raw, name, held }) => {
            const takes = (announced && isOneOf(name, NAMED)) || by.takes(name, held.raw);
            const written = takes ? taken(held.raw) : value(held, by);
            return `${inPlace(raw, changed(trimmedWhite(raw), name, by.text(name)))}:${written}`;
        })
        .join(',');
}

/** The items of a list. A list of two may be a header and its value. */
function items(all: readonly [Part, ...Part[]], by: Rewrite): string {
    const [name, held, ...more] = all;
    const header = string(name.raw);
    if (
        held !== undefined &&
        more.length === 0 &&
        header !== undefined &&
        withholds(header) &&
        string(held.raw) !== undefined
    ) {
        return `${name.raw},${taken(held.raw)}`;
    }
    return all.map((item) => value(item, by)).join(',');
}
