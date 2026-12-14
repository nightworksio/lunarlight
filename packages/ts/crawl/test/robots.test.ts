// A robots.txt read as the Rust crate reads it: its groups, its rules, its delays and its bounds,
// and the steps a question takes, counted rather than timed.
import { expect, test } from 'vitest';

import { type By, type Grouping, Limits, MOST_CRAWL_DELAY_SECONDS, Robots } from '../src/index.ts';
import { encoded, matches } from '../src/path.ts';
import { token } from '../src/group.ts';
import { delay, lines, withinBytes } from '../src/robots.ts';

/** What `robots` says of each path for `agent`: whether it allows it, and why. */
function said(
    robots: Robots,
    agent: string,
    grouping: Grouping,
    paths: readonly string[],
): [boolean, By][] {
    const asked = robots.agent(agent, grouping);
    return paths.map((path) => {
        const { allowed, by } = asked.check(path);
        return [allowed, by];
    });
}

/** RFC 9309, section 5.1. */
const SIMPLE =
    'User-Agent: *\nDisallow: *.gif$\nDisallow: /example/\nAllow: /publications/\n\n' +
    'User-Agent: foobot\nDisallow:/\nAllow:/example/page.html\nAllow:/example/allowed.gif\n\n' +
    'User-Agent: barbot\nUser-Agent: bazbot\nDisallow: /example/page.html\n\n' +
    'User-Agent: quxbot\n\nEOF\n';

test("RFC 9309's simple example is read as it says", () => {
    const robots = Robots.read(SIMPLE);
    expect(robots.allows('foobot', '/example/page.html')).toBe(true);
    expect(robots.allows('foobot', '/example/allowed.gif')).toBe(true);
    expect(robots.allows('foobot', '/example/other.html')).toBe(false);
    expect(robots.allows('foobot', '/')).toBe(false);
    expect(robots.allows('barbot', '/example/page.html')).toBe(false);
    expect(robots.allows('BazBot/2.0', '/example/page.html')).toBe(false);
    expect(robots.allows('barbot', '/example/other.html')).toBe(true);
    // A group of its own with no rules lets quxbot fetch everything.
    expect(robots.allows('quxbot', '/example/page.html')).toBe(true);
    expect(robots.agent('quxbot').named).toBe(true);
    // Every other crawler is told what `*` is.
    expect(robots.allows('otherbot', '/example/x')).toBe(false);
    expect(robots.allows('otherbot', '/a/b.gif')).toBe(false);
    expect(robots.allows('otherbot', '/publications/x')).toBe(true);
    expect(robots.allows('otherbot', '/')).toBe(true);
    expect(robots.agent('otherbot').named).toBe(false);
});

test("RFC 9309's longest match decides, and groups naming one crawler merge", () => {
    const longest = Robots.read(
        'User-Agent: foobot\nAllow: /example/page/\nDisallow: /example/page/disallowed.gif\n',
    );
    expect(longest.allows('foobot', '/example/page/')).toBe(true);
    expect(longest.allows('foobot', '/example/page/allowed.gif')).toBe(true);
    expect(longest.allows('foobot', '/example/page/disallowed.gif')).toBe(false);
    const merged = Robots.read(
        'user-agent: ExampleBot\ndisallow: /foo\ndisallow: /bar\n\nuser-agent: ExampleBot\ndisallow: /baz\n',
    );
    for (const path of ['/foo', '/bar', '/baz']) {
        expect(merged.allows('ExampleBot', path)).toBe(false);
    }
    expect(merged.allows('ExampleBot', '/qux')).toBe(true);
});

test('a tie goes to allow and the first of two alike, and the most octets win', () => {
    const agent = Robots.read(
        'User-agent: *\nDisallow: /a\nAllow: /a\nDisallow: /b\nDisallow: /b\n',
    ).agent('x');
    expect(agent.check('/a')).toMatchObject({ allowed: true, by: 'matched', rule: { line: 3 } });
    expect(agent.check('/b')).toMatchObject({ allowed: false, rule: { line: 4 } });
    const allowed = Robots.read('User-agent: *\nAllow: /c\nAllow: /c\n').agent('x').check('/c');
    expect(allowed).toMatchObject({ allowed: true, rule: { line: 2 } });
    const shop = Robots.read('User-agent: *\nAllow: /shop\nDisallow: /shop/\n');
    expect(shop.allows('x', '/shop/cart')).toBe(false);
    expect(shop.allows('x', '/shop')).toBe(true);
    // `/*.pdf$` is seven octets, so it outweighs `/files`.
    const files = Robots.read('User-agent: *\nAllow: /files\nDisallow: /*.pdf$\n');
    expect(files.allows('x', '/files/a.pdf')).toBe(false);
    expect(files.allows('x', '/files/a.pdf?y=1')).toBe(true);
    // A pattern is as long as it is encoded: `/é` is `/%C3%A9`.
    const encodedRules = Robots.read('User-agent: *\nDisallow: /\u00e9\nAllow: /%c3%a9x\n');
    expect(encodedRules.allows('x', '/%C3%A9')).toBe(false);
    expect(encodedRules.allows('x', '/\u00e9x')).toBe(true);
});

test("the RFC's named group is all a named crawler is told, unless the groups are merged", () => {
    const robots = Robots.read(
        'User-agent: friendly\nAllow: /recipes/\n\nUser-agent: *\nDisallow: /\nCrawl-delay: 9\n',
    );
    expect(said(robots, 'Friendly/1.0', 'named', ['/recipes/x', '/private/x'])).toEqual([
        [true, 'matched'],
        [true, 'unmatched'],
    ]);
    expect(said(robots, 'Friendly/1.0', 'merged', ['/recipes/x', '/private/x'])).toEqual([
        [true, 'matched'],
        [false, 'matched'],
    ]);
    // A crawler no group names reads the `*` group either way.
    expect(said(robots, 'other', 'merged', ['/recipes/x'])).toEqual([[false, 'matched']]);
    expect(robots.agent('friendly').crawlDelay).toBeUndefined();
    expect(robots.agent('friendly', 'merged').crawlDelay).toBe(9000);
});

test('a product token is read case blind and up to its first other character', () => {
    expect(token('ExampleBot/1.0 (+https://example.com)')).toBe('examplebot');
    expect(token('Example_Bot-2')).toBe('example_bot-');
    expect(token('/1.0')).toBe('');
    expect(token('')).toBe('');
    expect(token('a1b')).toBe('a');
    const robots = Robots.read(
        'User-agent: examplebot/3.1\nDisallow: /\n\nUser-agent: /odd\nDisallow: /\n',
    );
    expect(robots.allows('EXAMPLEBOT', '/x')).toBe(false);
    // A line that names no token names no crawler, and an empty agent is named by none.
    expect(robots.agent('').named).toBe(false);
    expect(robots.allows('', '/x')).toBe(true);
    // A token is matched whole, not as the start of another.
    expect(robots.allows('example', '/x')).toBe(true);
    expect(robots.allows('examplebotter', '/x')).toBe(true);
    // A name that starts with `*` is the `*` group, and one that ends with it is its token.
    const starred = Robots.read('User-agent: *bot\nDisallow: /a\n\nUser-agent: c*\nDisallow: /c\n');
    expect(starred.allows('other', '/a')).toBe(false);
    expect(starred.allows('other', '/c')).toBe(true);
    expect(starred.allows('c', '/c')).toBe(false);
    // A group that names a crawler and `*` is the `*` group too.
    const both = Robots.read('User-agent: a\nUser-agent: *\nDisallow: /x\n');
    expect(both.allows('other', '/x')).toBe(false);
});

test('a run of user-agent lines is one group, and a rule or a crawl delay ends it', () => {
    const robots = Robots.read(
        'User-agent: a\n\nUser-agent: b\nDisallow: /x\nUser-agent: c\nDisallow: /y\n',
    );
    expect(robots.allows('a', '/x')).toBe(false);
    expect(robots.allows('b', '/x')).toBe(false);
    expect(robots.allows('b', '/y')).toBe(true);
    expect(robots.allows('c', '/y')).toBe(false);
    expect(robots.allows('c', '/x')).toBe(true);
    const delayed = Robots.read(
        'User-agent: a\nCrawl-delay: 30\n\nUser-agent: b\nCrawl-delay: 30\n\nUser-agent: *\nDisallow: /cart\n',
    );
    expect(delayed.allows('a', '/cart')).toBe(true);
    expect(delayed.allows('other', '/cart')).toBe(false);
    expect(delayed.agent('other').crawlDelay).toBeUndefined();
    const listed = Robots.read(
        'User-agent: a\nSitemap: https://example.com/s.xml\nContent-Signal: search=yes\nUser-agent: b\nDisallow: /x\n',
    );
    expect(listed.allows('a', '/x')).toBe(false);
    expect(listed.sitemaps).toEqual(['https://example.com/s.xml']);
});

test('a rule outside every group is not read, and an empty one makes a group of no rule', () => {
    const outside = Robots.read(
        'Disallow: /\nAllow: /x\nCrawl-delay: 4\nUser-agent: *\nDisallow: /y\n',
    );
    expect(outside.allows('x', '/a')).toBe(true);
    expect(outside.allows('x', '/y')).toBe(false);
    expect(outside.skipped).toBe(0);
    expect(outside.agent('x').crawlDelay).toBeUndefined();
    const empty = Robots.read('User-agent: examplebot\nDisallow:\n\nUser-agent: *\nDisallow: /\n');
    expect(empty.allows('examplebot', '/')).toBe(true);
    expect(empty.allows('other', '/')).toBe(false);
    expect(Robots.read('User-agent: *\nAllow:\nDisallow: /a\n').allows('x', '/b')).toBe(true);
});

test('comments, space and line ends are read as the RFC writes them', () => {
    const robots = Robots.read(
        '\ufeff# a file\r\n USER-AGENT : * # all of them\rdisallow\t:\t/private # not this\n\nnot a record\nAllow /private/x\n',
    );
    expect(robots.allows('x', '/private/x')).toBe(false);
    expect(robots.allows('x', '/public')).toBe(true);
    const { rule } = robots.agent('x').check('/private');
    expect(rule).toMatchObject({ allows: false, pattern: '/private', line: 3 });
    // A line with no colon before its comment is no record, and a comment runs to the line's end.
    expect(Robots.read('Sitemaps\nSitemap # : x\n').sitemaps).toEqual([]);
    const commented = Robots.read('User-agent: *\nDisallow: /a#bc\nDisallow: /d#\n');
    expect(commented.agent('x').check('/ab').rule).toMatchObject({ pattern: '/a' });
    expect(commented.agent('x').check('/de').rule).toMatchObject({ pattern: '/d' });
});

test('the crawl delay is read to the millisecond, and the largest holds', () => {
    expect(delay('10')).toBe(10_000);
    expect(delay('0.5')).toBe(500);
    expect(delay('1.2345')).toBe(1234);
    expect(delay('2.05')).toBe(2050);
    expect(delay('0')).toBe(0);
    for (const refused of ['', '-1', '+1', '1.', '.5', '1.2.3', '5s', '1e3', ' 1', '\u0661']) {
        expect(delay(refused)).toBeUndefined();
    }
    expect(delay('999999999.25')).toBe(999_999_999_250);
    expect(delay('1000000000.5')).toBe(MOST_CRAWL_DELAY_SECONDS * 1000);
    expect(delay('123456789012345678901234567890')).toBe(MOST_CRAWL_DELAY_SECONDS * 1000);
    expect(delay('0000000000000000000005')).toBe(5000);
    const robots = Robots.read(
        'User-agent: a\nCrawl-delay: 2\nCrawl-delay: 7\nCrawl-delay: x\n\nUser-agent: a\nCrawl-delay: 5\n',
    );
    expect(robots.agent('a').crawlDelay).toBe(7000);
});

test('the status of the answer says what a missing file means', () => {
    const disallowing = 'User-agent: *\nDisallow: /\n';
    for (const status of [200, 204, 299]) {
        const robots = Robots.answered(status, disallowing);
        expect(robots.availability).toBe('read');
        expect(robots.allows('x', '/')).toBe(false);
    }
    for (const status of [300, 301, 399, 400, 403, 404, 410, 428, 430, 499]) {
        const robots = Robots.answered(status, disallowing, new Limits());
        expect(robots.availability).toBe('unavailable');
        expect(said(robots, 'x', 'named', ['/'])).toEqual([[true, 'unavailable']]);
    }
    for (const status of [0, 100, 199, 429, 500, 503, 599, 600, 999]) {
        const robots = Robots.answered(status, '');
        expect(robots.availability).toBe('unreachable');
        expect(said(robots, 'x', 'named', ['/robots.txt'])).toEqual([[false, 'unreachable']]);
    }
    expect(Robots.unreachable().availability).toBe('unreachable');
    expect(Robots.unavailable().availability).toBe('unavailable');
    expect(Robots.unavailable().allows('x', '/')).toBe(true);
});

test('robots.txt itself is always allowed, and an empty path is the root', () => {
    const robots = Robots.read('User-agent: *\nDisallow: /\n');
    expect(said(robots, 'x', 'named', ['/robots.txt', '', '/robots.txt?x'])).toEqual([
        [true, 'robots_txt'],
        [false, 'matched'],
        [false, 'matched'],
    ]);
});

test('a text past its bytes is read to its last whole line', () => {
    const text = 'User-agent: *\nDisallow: /admin\n';
    const cut = Robots.read(text, new Limits().bytes(text.length - 4));
    expect(cut.cut).toBe(true);
    // The rule cut in two is not read as `Disallow: /ad`.
    expect(cut.allows('x', '/admin')).toBe(true);
    expect(cut.allows('x', '/ad')).toBe(true);
    const whole = Robots.read(text, new Limits().bytes(text.length));
    expect(whole.cut).toBe(false);
    expect(whole.allows('x', '/admin')).toBe(false);
    const none = Robots.read(text, new Limits().bytes(5));
    expect(none.cut).toBe(true);
    expect(none.allows('x', '/admin')).toBe(true);
    // The byte order mark is not counted, and a byte is one of UTF-8.
    expect(Robots.read(`\ufeff${text}`, new Limits().bytes(text.length)).cut).toBe(false);
    expect(Robots.read('\u00e9', new Limits().bytes(1)).cut).toBe(true);
    // A carriage return ends a line as well.
    const returned = Robots.read(
        'User-agent: *\rDisallow: /a\rDisallow: /b',
        new Limits().bytes(27),
    );
    expect(returned.cut).toBe(true);
    expect(returned.allows('x', '/a')).toBe(false);
    expect(returned.allows('x', '/b')).toBe(true);
});

test('a rule past its bounds is counted and not read', () => {
    const limits = new Limits().rules(2).ruleBytes(6).wildcards(1);
    const robots = Robots.read(
        'User-agent: *\nDisallow: /a\nDisallow: /toolong\nDisallow: /*b*\nDisallow: /\u00e9\nDisallow: /c\nDisallow: /d\nDisallow: /e\n',
        limits,
    );
    // `/é` is `/%C3%A9`, seven bytes as it is matched.
    expect(robots.skipped).toBe(5);
    expect(robots.allows('x', '/a')).toBe(false);
    expect(robots.allows('x', '/c')).toBe(false);
    expect(robots.allows('x', '/d')).toBe(true);
    expect(robots.allows('x', '/toolong')).toBe(true);
    const exact = Robots.read('User-agent: *\nDisallow: /abcde\nDisallow: /*b\n', limits);
    expect(exact.skipped).toBe(0);
});

test('a path past its bytes is disallowed', () => {
    const robots = Robots.read('User-agent: *\nAllow: /\n', new Limits().pathBytes(4));
    expect(said(robots, 'x', 'named', ['/abc', '/abcd', '/\u00e9'])).toEqual([
        [true, 'matched'],
        [false, 'too_long'],
        [false, 'too_long'],
    ]);
    // The robots.txt is longer than the bound, and is still allowed; a path far longer than the
    // bound is refused as one just past it.
    const long = `/${'\u00e9'.repeat(100_000)}`;
    expect(said(robots, 'x', 'named', ['/robots.txt', '/robots.txtx', long])).toEqual([
        [true, 'robots_txt'],
        [false, 'too_long'],
        [false, 'too_long'],
    ]);
    const none = Robots.read('User-agent: *\nAllow: /\n', new Limits().pathBytes(0));
    expect(said(none, 'x', 'named', ['/robots.txt', '/'])).toEqual([
        [true, 'robots_txt'],
        [false, 'too_long'],
    ]);
});

test('a hostile file is answered within its steps, and then disallows', () => {
    // Within the caps, each rule makes the matcher try its last `*` from every byte of the path,
    // and the digits it ends in are never found: some 3500 steps a rule, past a million for the
    // file.
    const count = 400;
    const rules = Array.from(
        { length: count },
        (_, n) => `Disallow: /${'a'.repeat(250)}${'*a'.repeat(8)}${n}$\n`,
    ).join('');
    const text = `User-agent: *\n${rules}`;
    const path = `/${'a'.repeat(1900)}`;
    const robots = Robots.read(text);
    expect(robots.skipped).toBe(0);
    expect(said(robots, 'x', 'named', [path])).toEqual([[false, 'spent']]);
    // Each rule costs at most its length times the path's: counted, not timed, the whole file
    // within that bound is answered, and takes the steps it takes.
    const bound = robots.rules.reduce(
        (sum, rule) => sum + (rule.matched.length + 1) * (path.length + 1),
        0,
    );
    expect(said(Robots.read(text, new Limits().steps(bound)), 'x', 'named', [path])).toEqual([
        [true, 'unmatched'],
    ]);
    const steps = { left: bound };
    for (const rule of robots.rules) {
        expect(matches(rule.matched, path, steps)).toBe(false);
    }
    const taken = bound - steps.left;
    expect(taken).toBe(1_420_400);
    const exactly = Robots.read(text, new Limits().steps(taken));
    expect(said(exactly, 'x', 'named', [path])).toEqual([[true, 'unmatched']]);
    const short = Robots.read(text, new Limits().steps(taken - 1));
    expect(said(short, 'x', 'named', [path])).toEqual([[false, 'spent']]);
    // An honest question of the same file takes two steps a rule: the `/`, and the byte after it
    // that no rule has.
    const honest = Robots.read(text, new Limits().steps(count * 2));
    expect(said(honest, 'x', 'named', ['/b'])).toEqual([[true, 'unmatched']]);
    const shorter = Robots.read(text, new Limits().steps(count * 2 - 1));
    expect(said(shorter, 'x', 'named', ['/b'])).toEqual([[false, 'spent']]);
});

test('the steps of a question are exactly what its rules take', () => {
    const text = 'User-agent: *\nDisallow: /a\nAllow: /ab\n';
    // `/a` against `/ab`: two steps and one more to see the rule has ended; `/ab` against `/ab`:
    // three.
    expect(said(Robots.read(text, new Limits().steps(6)), 'x', 'named', ['/ab'])).toEqual([
        [true, 'matched'],
    ]);
    expect(said(Robots.read(text, new Limits().steps(5)), 'x', 'named', ['/ab'])).toEqual([
        [false, 'spent'],
    ]);
    const counted = (pattern: string, path: string): [boolean | undefined, number] => {
        const steps = { left: 1000 };
        const matched = matches(pattern, path, steps);
        return [matched, 1000 - steps.left];
    };
    expect(counted('/a', '/abc')).toEqual([true, 3]);
    expect(counted('/abc', '/abc')).toEqual([true, 4]);
    expect(counted('/abc*', '/abc')).toEqual([true, 5]);
    expect(counted('/**', '/')).toEqual([true, 3]);
    expect(counted('/a$', '/ab')).toEqual([false, 3]);
    expect(counted('/a$', '/a')).toEqual([true, 2]);
    expect(counted('/*c', '/abd')).toEqual([false, 5]);
    // The trailing wildcards take a step each, and stop where none is left.
    expect(matches('/**', '/', { left: 2 })).toBeUndefined();
    expect(matches('/a', '/a', { left: 0 })).toBeUndefined();
});

test('a wildcard is any run of bytes, and a final dollar the end of the path', () => {
    const cases: [string, string, boolean][] = [
        ['/', '/anything', true],
        ['/*', '/', true],
        ['/*.php$', '/index.php', true],
        ['/*.php$', '/index.php/x', false],
        ['/*.php$', '/index.php5', false],
        ['/fish*', '/fish.html', true],
        ['/fish*', '/Fish.asp', false],
        ['/fish/', '/fish', false],
        ['/*.php', '/folder/any.php.file.html', true],
        ['/a*b*c', '/aXbYc', true],
        ['/a*b*c', '/aXcYb', false],
        ['/a*b*c$', '/abcabc', true],
        ['/a*b*c$', '/abcab', false],
        ['/$', '/', true],
        ['/$', '/x', false],
    ];
    for (const [pattern, path, matched] of cases) {
        expect([pattern, path, matches(pattern, path, { left: 1000 })]).toEqual([
            pattern,
            path,
            matched,
        ]);
    }
});

/** A bound no encoding here reaches. */
const ALL = Number.MAX_SAFE_INTEGER;

test('a path and a rule are percent-encoded as RFC 9309 compares them', () => {
    // Section 2.2.2's table.
    expect(encoded('/foo/bar?baz=quz', true, ALL)).toBe('/foo/bar?baz=quz');
    expect(encoded('/foo/bar/\u30c4', true, ALL)).toBe('/foo/bar/%E3%83%84');
    expect(encoded('/foo/bar/%E3%83%84', true, ALL)).toBe('/foo/bar/%E3%83%84');
    expect(encoded('/foo/bar/%62%61%7A', true, ALL)).toBe('/foo/bar/baz');
    // Capitals, a lone `%`, and what is no hexadecimal digit.
    expect(encoded('/a%2fb%2Fc', true, ALL)).toBe('/a%2Fb%2Fc');
    expect(encoded('/100%', true, ALL)).toBe('/100%');
    expect(encoded('/%4', true, ALL)).toBe('/%4');
    expect(encoded('/%zz', true, ALL)).toBe('/%zz');
    expect(encoded('/%41%2d%5F%7e', true, ALL)).toBe('/A-_~');
    expect(encoded('/%0a', true, ALL)).toBe('/%0A');
    // Each end of each range of unreserved bytes is decoded, and the bytes just past them are not.
    expect(encoded('/%30%39%41%5a%61%7a%2e', true, ALL)).toBe('/09AZaz.');
    expect(encoded('/%2f%3a%40%5b%60%7b', true, ALL)).toBe('/%2F%3A%40%5B%60%7B');
    // A `%` before a digit and a letter that is none is itself, and so is every byte of ASCII.
    expect(encoded('/%4g%g4', true, ALL)).toBe('/%4g%g4');
    expect(encoded('/\u007f\u0100', true, ALL)).toBe('/\u007f%C4%80');
    // Section 2.2.3: a `*` and a `$` in a path are themselves, and so is a `$` in a rule that does
    // not end it.
    expect(encoded('/a*b$', true, ALL)).toBe('/a%2Ab%24');
    expect(encoded('/a*b$', false, ALL)).toBe('/a*b$');
    expect(encoded('/a$b$', false, ALL)).toBe('/a%24b$');
    expect(encoded('/path/file-with-a-%24.html', false, ALL)).toBe('/path/file-with-a-%24.html');
    expect(encoded('/path/foo-%2A.html', false, ALL)).toBe('/path/foo-%2A.html');
});

test('an encoding stops once it is past its bound', () => {
    // It writes to the bound and one step past it, a start of the whole.
    expect(encoded('/\u00e9\u00e9\u00e9', true, 4)).toBe('/%C3%A9');
    expect(encoded('/abcdef', false, 2)).toBe('/ab');
    expect(encoded('/%61bcdef', true, 1)).toBe('/a');
    // Within the bound, it is the whole encoding, and a `$` the text ends in ends it.
    expect(encoded('/\u00e9', true, 7)).toBe('/%C3%A9');
    expect(encoded('/a$', false, 3)).toBe('/a$');
    expect(encoded('/a$b', false, 2)).toBe('/a%24');
    expect(encoded('/%41%42', true, 1)).toBe('/A');
    expect(encoded('', true, 0)).toBe('');
});

test('lines end at either line end or both, and a text is cut at its last whole line', () => {
    expect(lines('a\r\nb\rc\n\nd')).toEqual(['a', 'b', 'c', '', 'd']);
    expect(lines('a\n')).toEqual(['a']);
    expect(lines('a\r')).toEqual(['a']);
    expect(lines('')).toEqual([]);
    expect(withinBytes('ab\ncd', 4)).toEqual(['ab\n', true]);
    expect(withinBytes('ab\rcd', 4)).toEqual(['ab\r', true]);
    expect(withinBytes('ab\ncd', 5)).toEqual(['ab\ncd', false]);
    expect(withinBytes('abcd', 2)).toEqual(['', true]);
    // The line end that counts is within the bound, the first byte too.
    expect(withinBytes('abcd\nef', 4)).toEqual(['', true]);
    expect(withinBytes('abc\r\nef', 4)).toEqual(['abc\r', true]);
    expect(withinBytes('\nabcdef', 4)).toEqual(['\n', true]);
});

test('the sitemaps are kept in order, and an empty one is none', () => {
    const robots = Robots.read(
        'Sitemap: https://a.example/1.xml\nsitemap:https://a.example/2.xml # two\nSitemap:\nUser-agent: *\nSitemap: /3.xml\n',
    );
    expect(robots.sitemaps).toEqual([
        'https://a.example/1.xml',
        'https://a.example/2.xml',
        '/3.xml',
    ]);
});

test('limits are set one at a time, and each must be a count', () => {
    const limits = new Limits()
        .bytes(1)
        .rules(2)
        .ruleBytes(3)
        .wildcards(4)
        .pathBytes(5)
        .steps(6)
        .sitemapBytes(7)
        .entries(8);
    expect([
        limits.mostBytes(),
        limits.mostRules(),
        limits.mostRuleBytes(),
        limits.mostWildcards(),
        limits.mostPathBytes(),
        limits.mostSteps(),
        limits.mostSitemapBytes(),
        limits.mostEntries(),
    ]).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    expect(new Limits().mostSteps()).toBe(1_000_000);
    expect(() => new Limits().steps(-1)).toThrow(RangeError);
    expect(() => new Limits().bytes(1.5)).toThrow('a limit is a count, not 1.5');
});
