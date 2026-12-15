// What this package answers for a vector of `vectors/url/`, whose shapes are written at the head of
// `crates/lunarlight-url/tests/vectors.rs`. The kind of a case is its directory, which `cases.ts`
// hands over as `kind`.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { Url } from '../src/index.ts';

/** What this package answers for `input`, by its kind: an answer for each item of its list. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'wpt/parse': {
            const { cases } = fields(rest, ['cases']);
            return list(cases).map(parsed);
        }
        case 'wpt/host': {
            const { hosts } = fields(rest, ['hosts']);
            return list(hosts).map((host) => read(`https://${text(host)}/x`)?.exposeHref() ?? null);
        }
        case 'shown': {
            const { urls } = fields(rest, ['urls']);
            return list(urls).map((url) => read(text(url))?.toString() ?? null);
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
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
        ...(origin === true ? { origin: url.origin() } : {}),
    };
}
