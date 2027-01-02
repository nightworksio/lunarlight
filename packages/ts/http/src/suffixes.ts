// The public suffixes a jar refuses a `Domain` of, read as the Public Suffix List writes them and
// as the Rust crate's `jar` reads them.
//
// The list is not a list of names. Beside the names it holds wildcard rules (`*.ck`: every name of
// one label under `ck`), exceptions to them (`!www.ck`: not this one), comments, and names in
// Unicode (`公司.cn`), where a request's host is written in ASCII. Each is read here as the list
// means it, and held in a set, so a lookup asks a few names and never walks the ten thousand rules.

import { lower, points, punycode } from '@nightworksio/lunarlight-shared';
import { ACE, ascii, uLabel } from '@nightworksio/lunarlight-idna';

/** The white space a line of the list is read up to: ASCII's, as the Rust crate's. */
const SPACE = /[ \t\n\f\r]/u;

/** The rules of a public suffix list, each name in ASCII, lower case, and without a dot at either end. */
export class Suffixes {
    /** The names that are a public suffix: `co.uk`. */
    readonly #names = new Set<string>();
    /** The names every name of one label under is one: `ck`, of `*.ck`. */
    readonly #wildcards = new Set<string>();
    /**
     * The names that are none, and nor is a name under them, though a wildcard would make them one:
     * `www.ck`, of `!www.ck`.
     */
    readonly #exceptions = new Set<string>();

    /**
     * The rule `line` writes, held, as the list's own format reads a line: up to its first white
     * space, a comment where it starts with `//`, nothing where it is blank. A rule whose label past
     * ASCII is no U-label, as the list's never are, names no host and is left out.
     */
    add(line: string): void {
        const rule = line.split(SPACE).find((word) => word !== '');
        if (rule === undefined || rule.startsWith('//')) {
            return;
        }
        const bare = rule.replace(/^\./u, '');
        let set = this.#names;
        let name = bare;
        if (bare.startsWith('!')) {
            set = this.#exceptions;
            name = bare.slice(1);
        } else if (bare.startsWith('*.')) {
            set = this.#wildcards;
            name = bare.slice(2);
        }
        // The dot of the root is taken off the name, so that `*.` is a wildcard of nothing.
        const written = asAscii(name.replace(/\.$/u, ''));
        if (written !== undefined) {
            set.add(written);
        }
    }

    /** How many rules it holds. */
    get size(): number {
        return this.#names.size + this.#wildcards.size + this.#exceptions.size;
    }

    /**
     * Whether `domain`, in lower case, is a public suffix as the list's algorithm finds one: a name
     * of one label always is, as the list's implicit `*` rule says; another is where a name or a
     * wildcard rule names it whole, and no exception names it or a name it is under.
     */
    isPublic(domain: string): boolean {
        const bare = domain.endsWith('.') ? domain.slice(0, -1) : domain;
        const dot = bare.indexOf('.');
        if (dot === -1) {
            return true;
        }
        // An exception prevails over every other rule, and makes the public suffix the name it is
        // directly under: shorter than `bare`, whichever name of `bare` it names.
        const excepted = under(bare).some((name) => this.#exceptions.has(name));
        return !excepted && (this.#names.has(bare) || this.#wildcards.has(bare.slice(dot + 1)));
    }
}

/** `name` and each name it is under, while it has two labels or more: `a.b.c` and `b.c`. */
export function under(name: string): string[] {
    const found: string[] = [];
    let rest = name;
    while (rest.includes('.')) {
        found.push(rest);
        rest = rest.slice(rest.indexOf('.') + 1);
    }
    return found;
}

/**
 * `name` written in ASCII, as a request's host is: each label of ASCII in lower case, and each past
 * it, where it is a U-label, as its A-label. Nothing where it is empty, or a label past ASCII is no
 * U-label.
 */
export function asAscii(name: string): string | undefined {
    if (name === '') {
        return undefined;
    }
    const labels: string[] = [];
    for (const label of name.split('.')) {
        if (ascii(label)) {
            labels.push(lower(label));
            continue;
        }
        const characters = points(label);
        const encoded = uLabel(characters) ? punycode(characters) : undefined;
        if (encoded === undefined) {
            return undefined;
        }
        labels.push(ACE + encoded);
    }
    return labels.join('.');
}
