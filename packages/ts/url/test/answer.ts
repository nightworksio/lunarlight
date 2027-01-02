// What this package answers for a vector of `vectors/url/`, whose shapes are written at the head of
// `crates/lunarlight-url/tests/vectors.rs`. The kind of a case is its directory, which `cases.ts`
// hands over as `kind`.

import { byteLength } from '@nightworksio/lunarlight-shared';

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import { POSITIONS, type Position, Url, UrlError } from '../src/index.ts';

/** What this package answers for `input`, by its kind: an answer for each item of its list. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'parse':
        case 'wpt/parse': {
            const { cases } = fields(rest, ['cases']);
            return list(cases).map(parsed);
        }
        case 'wpt/host': {
            const { hosts } = fields(rest, ['hosts']);
            return list(hosts).map((host) => read(`https://${text(host)}/x`)?.exposeHref() ?? null);
        }
        case 'long': {
            const { urls } = fields(rest, ['urls']);
            return list(urls).map(long);
        }
        case 'shown': {
            const { urls } = fields(rest, ['urls']);
            return list(urls).map((url) => read(text(url))?.toString() ?? null);
        }
        case 'slice': {
            const { url, runs } = fields(rest, ['url', 'runs']);
            const held = Url.parse(text(url));
            return list(runs).map((run) => {
                const { from, to } = fields(run, ['from', 'to']);
                return {
                    slice: held.slice(place(from), place(to)) ?? null,
                    exposed: held.exposeSlice(place(from), place(to)) ?? null,
                };
            });
        }
        case 'origin': {
            const { pairs } = fields(rest, ['pairs']);
            return list(pairs).map(origins);
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The place `named` names, or none where it is `null`. */
function place(named: unknown): Position | undefined {
    if (named === null) {
        return undefined;
    }
    const name = text(named);
    const found = POSITIONS.find((position) => position === name);
    if (found === undefined) {
        throw new TypeError(`${name} is no place`);
    }
    return found;
}

/** Whether the origin of each URL of a pair is a tuple, and whether the two are the same origin. */
function origins(pair: unknown): unknown {
    const [one, other] = list(pair).map((url) => Url.parse(text(url)).origin());
    if (one === undefined || other === undefined) {
        throw new TypeError('a pair holds two URLs');
    }
    return { tuples: [one.isTuple(), other.isTuple()], same: one.sameOrigin(other) };
}

/** The URL `input` writes, against `base` where one is given, or `undefined` where it is none. */
function read(input: string, base?: string): Url | undefined {
    try {
        return base === undefined ? Url.parse(input) : Url.parse(base).join(input);
    } catch {
        return undefined;
    }
}

/** A part the standard's API writes with its mark, `?` or `#`, where it is not empty. */
function marked(mark: string, part: string | undefined): string {
    return part === undefined || part === '' ? '' : `${mark}${part}`;
}

/** The parts a `URL` shows of a case, as the standard's API writes them, or `null`. */
function parsed(value: unknown): unknown {
    const { input, base, origin } = fields(value, ['input', 'base', 'origin']);
    const url = read(text(input), base === null ? undefined : text(base));
    if (url === undefined) {
        return null;
    }
    const hostname = url.hostStr() ?? '';
    const port = url.port()?.toString() ?? '';
    const login = url.userinfo();
    return {
        href: url.exposeHref(),
        protocol: `${url.scheme()}:`,
        username: login?.exposeUsername() ?? '',
        password: login?.exposePassword() ?? '',
        host: port === '' ? hostname : `${hostname}:${port}`,
        hostname,
        port,
        pathname: url.path(),
        search: marked('?', url.query()),
        hash: marked('#', url.fragment()),
        ...(origin === true ? { origin: url.origin().toString() } : {}),
    };
}

/**
 * What an item of `long/` is answered with: the bytes of the `href` of the text of its head, its
 * run written so many times and its tail, or `too_long` where that is refused for its length, or
 * `null` where it is refused otherwise.
 */
function long(value: unknown): unknown {
    const { head, run, times, tail } = fields(value, ['head', 'run', 'times', 'tail']);
    const written = `${text(head)}${text(run).repeat(number(times))}${text(tail)}`;
    try {
        return byteLength(Url.parse(written).exposeHref());
    } catch (error) {
        return error instanceof UrlError && error.kind === 'too_long' ? 'too_long' : null;
    }
}
