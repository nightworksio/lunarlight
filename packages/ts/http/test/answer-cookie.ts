// What this package answers for a vector of `vectors/http/cookie/`, as the Rust crate's
// `tests/vectors.rs` describes it: a cookie or a `Cookie` header read or written, and what a jar
// keeps and sends, step by step.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    JAR_PER_KEY,
    JAR_TOTAL,
    Jar,
    type JarError,
    type SameSite,
    SetCookie,
    cookieHeader,
    cookiesOf,
} from '../src/index.ts';
import { publicSuffixList } from '../src/psl.ts';

/** What each step of a case below `cookie/jar/` came to: what was kept, or the header sent. */
function jar(input: Fields): unknown {
    fields(input, [
        'case',
        'scope',
        'per_key',
        'total',
        'public_suffix_list',
        'public_suffixes',
        'steps',
    ]);
    const clock = new StoppedClock(new Date(0));
    const { scope = 'origin', per_key: perKey = JAR_PER_KEY, total = JAR_TOTAL } = input;
    if (
        (scope !== 'origin' && scope !== 'host') ||
        typeof perKey !== 'number' ||
        typeof total !== 'number'
    ) {
        throw new TypeError('a jar is kept by origin or host, within counts');
    }
    const held = new Jar(clock)
        .scope(scope)
        .limits(perKey, total)
        .publicSuffixes(input['public_suffix_list'] === true ? publicSuffixList() : [])
        .publicSuffixes(list(input['public_suffixes']).map(text));
    return list(input['steps']).map((written) => {
        const step = fields(written, ['at', 'url', 'set']);
        const at = step['at'];
        if (typeof at !== 'number') {
            throw new TypeError(`${JSON.stringify(at)} is no moment`);
        }
        clock.set(new Date(at * 1000));
        const url = text(step['url']);
        if (step['set'] === undefined) {
            return held.header(url)?.expose() ?? null;
        }
        return list(step['set']).map((cookie) => {
            const read = SetCookie.parse(text(cookie));
            if (read === undefined) {
                throw new TypeError(`${JSON.stringify(cookie)} is no cookie`);
            }
            try {
                held.set(url, read);
                return 'kept';
            } catch (error) {
                return (error as JarError).kind;
            }
        });
    });
}

/** What a case below `cookie/` asks: a cookie or a `Cookie` header, read or written. */
export function cookie(input: Fields, path: string): unknown {
    if (path.startsWith('cookie/jar/')) {
        return jar(input);
    }
    if (path.startsWith('cookie/set/')) {
        fields(input, ['case', 'text']);
        const read = SetCookie.parse(text(input['text']));
        return read === undefined
            ? null
            : {
                  name: read.name(),
                  value: read.value().expose(),
                  expires: read.expiresAt() ?? null,
                  max_age: read.maxAgeSeconds() ?? null,
                  domain: read.domainNamed() ?? null,
                  path: read.pathNamed() ?? null,
                  secure: read.isSecure(),
                  http_only: read.isHttpOnly(),
                  same_site: read.sameSiteNamed() ?? null,
              };
    }
    if (path.startsWith('cookie/header/')) {
        fields(input, ['case', 'text']);
        return cookiesOf(text(input['text'])).map(([name, value]) => [name, value.expose()]);
    }
    if (path.startsWith('cookie/pairs/')) {
        fields(input, ['case', 'pairs']);
        const pairs = list(input['pairs']).map((pair) => {
            const [name, value] = list(pair);
            return [text(name), Secret.of(text(value))] as const;
        });
        return cookieHeader(pairs).expose();
    }
    if (!path.startsWith('cookie/write/')) {
        throw new TypeError(`${path} is no case of a cookie`);
    }
    fields(input, [
        'case',
        'name',
        'value',
        'expires',
        'max_age',
        'domain',
        'path',
        'secure',
        'http_only',
        'same_site',
    ]);
    let written = SetCookie.new(text(input['name']), Secret.of(text(input['value'])));
    const {
        expires,
        max_age: maxAge,
        domain,
        path: below,
        secure,
        http_only: httpOnly,
        same_site: sameSite,
    } = input;
    if (typeof expires === 'number') {
        written = written.expires(expires);
    }
    if (typeof maxAge === 'number') {
        written = written.maxAge(maxAge);
    }
    if (domain !== undefined) {
        written = written.domain(text(domain));
    }
    if (below !== undefined) {
        written = written.path(text(below));
    }
    if (secure === true) {
        written = written.secure();
    }
    if (httpOnly === true) {
        written = written.httpOnly();
    }
    if (sameSite !== undefined) {
        written = written.sameSite(text(sameSite) as SameSite);
    }
    return written.header().expose();
}
