// A URL or a relative reference parted as RFC 3986 parts one, and a reference resolved against a
// base, as the Rust crate `lunarlight-http` does both.
//
// Parting is the regular expression of RFC 3986, Appendix B: it takes any text, checks none of its
// characters, and decodes nothing, so a part is a slice of the text as written. Resolving follows
// section 5.2 strictly: a reference with a scheme is taken whole, whatever the base's scheme.

/** The parts of a URL or a reference, each where the text has it. */
export interface Parts {
    /** Before the first `:`. */
    readonly scheme: string | undefined;
    /** After `//` and up to the path. */
    readonly authority: string | undefined;
    /** Empty where the text has none. */
    readonly path: string;
    /** After `?`, without it. */
    readonly query: string | undefined;
    /** After `#`, without it. */
    readonly fragment: string | undefined;
}

/**
 * `text` parted into its scheme, authority, path, query and fragment. A scheme is the text before
 * a `:` that comes before any `/`, `?` or `#`, and is not empty.
 */
export function split(text: string): Parts {
    const at = text.search(/[:/?#]/);
    const schemed = at > 0 && text[at] === ':';
    const scheme = schemed ? text.slice(0, at) : undefined;
    let rest = schemed ? text.slice(at + 1) : text;
    let authority: string | undefined;
    if (rest.startsWith('//')) {
        const after = rest.slice(2);
        const end = after.search(/[/?#]/);
        authority = end < 0 ? after : after.slice(0, end);
        rest = end < 0 ? '' : after.slice(end);
    }
    const [before, fragment] = parted(rest, '#');
    const [path, query] = parted(before, '?');
    return { scheme, authority, path, query, fragment };
}

/**
 * `reference` resolved against `base` (RFC 3986, section 5.2), or `undefined` where the base has
 * no scheme and so is no base. Nothing is decoded or put in lower case: the parts are joined as
 * they were written, the dot segments of the path taken out.
 */
export function resolve(base: string, reference: string): string | undefined {
    const of = split(base);
    if (of.scheme === undefined) {
        return undefined;
    }
    const to = split(reference);
    let { authority, query } = to;
    let path: string;
    if (to.scheme !== undefined || to.authority !== undefined) {
        path = withoutDots(to.path);
    } else if (to.path === '') {
        ({ authority, path } = of);
        query = to.query ?? of.query;
    } else {
        authority = of.authority;
        path = withoutDots(to.path.startsWith('/') ? to.path : merged(of, to.path));
    }
    return (
        `${to.scheme ?? of.scheme}:` +
        (authority === undefined ? '' : `//${authority}`) +
        path +
        (query === undefined ? '' : `?${query}`) +
        (to.fragment === undefined ? '' : `#${to.fragment}`)
    );
}

/** `text` before the first `mark` and what follows it, where there is one. */
function parted(text: string, mark: string): readonly [string, string | undefined] {
    const at = text.indexOf(mark);
    return at < 0 ? [text, undefined] : [text.slice(0, at), text.slice(at + 1)];
}

/** A relative `path` put below the base's path (RFC 3986, section 5.2.3). */
function merged(base: Parts, path: string): string {
    if (base.authority !== undefined && base.path === '') {
        return `/${path}`;
    }
    return base.path.slice(0, base.path.lastIndexOf('/') + 1) + path;
}

/** `path` without its `.` and `..` segments (RFC 3986, section 5.2.4). */
function withoutDots(path: string): string {
    let input = path;
    let output = '';
    while (input !== '') {
        if (input.startsWith('../')) {
            input = input.slice(3);
        } else if (input.startsWith('./') || input.startsWith('/./')) {
            input = input.slice(2);
        } else if (input === '/.') {
            input = '/';
        } else if (input.startsWith('/../') || input === '/..') {
            input = input === '/..' ? '/' : input.slice(3);
            output = output.slice(0, Math.max(output.lastIndexOf('/'), 0));
        } else if (input === '.' || input === '..') {
            input = '';
        } else {
            const end = input.indexOf('/', 1);
            const cut = end === -1 ? input.length : end;
            output += input.slice(0, cut);
            input = input.slice(cut);
        }
    }
    return output;
}
