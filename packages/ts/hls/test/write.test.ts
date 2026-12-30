import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { type Address, Limits, Options, type Role, read } from '../src/index.ts';
import { thrown } from './refused.ts';

const PROXY = 'https://proxy.example/fetch?u=';

const options = (): Options => new Options({ address: 'https://origin.example/a/main.m3u8' });

function throughProxy(address: Address): string | undefined {
    return address.resolved === undefined ? undefined : `${PROXY}${address.resolved.length}`;
}

test('segment and key addresses go through the proxy, and nothing else changes', () => {
    const text =
        '#EXTM3U\r\n#EXT-X-VERSION:3\r\n\r\n#EXT-X-KEY:METHOD=AES-128,URI="key?k=1",IV=0x1\r\n#EXTINF:6.0,\r\nhls1/main/0.ts?a=1&b=2\r\n#EXTINF:6.0,\r\n  /abs/1.ts  \r\n# a comment URI="left.ts"\n#ext-x-map:URI="left.mp4"\n#EXTINF:6.0,\nlast.ts';
    expect(read(text, options()).rewrite(throughProxy)).toBe(
        `#EXTM3U\r\n#EXT-X-VERSION:3\r\n\r\n#EXT-X-KEY:METHOD=AES-128,URI="${PROXY}32",IV=0x1\r\n#EXTINF:6.0,\r\n${PROXY}47\r\n#EXTINF:6.0,\r\n  ${PROXY}31  \r\n# a comment URI="left.ts"\n#ext-x-map:URI="left.mp4"\n#EXTINF:6.0,\n${PROXY}32`,
    );
});

test('an address given back as it was written gives back the text', () => {
    const text =
        '#EXTM3U\n#EXT-X-DEFINE:NAME="b",VALUE="x/"\n#EXT-X-MAP:URI="{$b}init.mp4"\n#EXTINF:1,\n {$b}s.ts\n';
    const playlist = read(text, options());
    expect(playlist.rewrite(() => undefined)).toBe(text);
    const bytes = utf8(text);
    const same = thrown(() =>
        playlist.rewrite((address) => new TextDecoder().decode(bytes.subarray(...address.span))),
    );
    expect([same.kind, same.line]).toEqual(['bad_replacement', 3]);
    expect(playlist.rewrite((address) => address.reference)).toBe(
        '#EXTM3U\n#EXT-X-DEFINE:NAME="b",VALUE="x/"\n#EXT-X-MAP:URI="x/init.mp4"\n#EXTINF:1,\n x/s.ts\n',
    );
});

test('only an address that reads back as itself is written', () => {
    const playlist = read('#EXTM3U\n#EXT-X-MAP:URI="i"\n#EXTINF:1,\ns\n', options());
    const as = (role: Role, replacement: string) => () =>
        playlist.rewrite((address) => (address.role === role ? replacement : undefined));
    for (const bad of [
        '',
        'a"b',
        'a\nb',
        'a\rb',
        'a\tb',
        '{$a}',
        'a\u0085',
        'a\u0000',
        'a\u007F',
        'a\uD800',
        '\uDC00a',
    ]) {
        expect(thrown(as('attribute', bad)).kind, JSON.stringify(bad)).toBe('bad_replacement');
    }
    for (const bad of ['', '#x', ' x', 'x ', 'a\nb', '{$v}']) {
        expect(thrown(as('segment', bad)).kind, JSON.stringify(bad)).toBe('bad_replacement');
    }
    expect(as('attribute', ' a#b {$ \u00A0\u{1F600}')()).toBe(
        '#EXTM3U\n#EXT-X-MAP:URI=" a#b {$ \u00A0\u{1F600}"\n#EXTINF:1,\ns\n',
    );
    expect(as('attribute', '#a')()).toContain('URI="#a"');
    expect(as('segment', 'a"b c')()).toBe('#EXTM3U\n#EXT-X-MAP:URI="i"\n#EXTINF:1,\na"b c\n');
    expect(as('segment', 'x#')()).toContain('\nx#\n');
    const error = thrown(as('attribute', ''));
    expect([error.line, error.at]).toEqual([2, 24]);
});

test("a variant's line is rewritten as a line", () => {
    const playlist = read('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n', options());
    expect(thrown(() => playlist.rewrite(() => '#v')).kind).toBe('bad_replacement');
    expect(playlist.rewrite(() => 'w.m3u8')).toBe(
        '#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nw.m3u8\n',
    );
});

test('a rewrite is held to the bytes it was read within', () => {
    const text = '#EXTM3U\n#EXTINF:1,\na\n#EXTINF:1,\nb\n';
    const within = (bytes: number) =>
        new Options({ limits: new Limits().bytes(bytes).lines(9).expanded(0) });
    const length = utf8(text).length;
    expect(read(text, within(length + 2)).rewrite(() => 'aa')).toBe(
        '#EXTM3U\n#EXTINF:1,\naa\n#EXTINF:1,\naa\n',
    );
    const tight = thrown(() => read(text, within(length + 1)).rewrite(() => 'aa'));
    expect([tight.kind, tight.limit, tight.line, tight.at]).toEqual([
        'too_large',
        length + 1,
        5,
        33,
    ]);
    const exact = thrown(() =>
        read(text, within(length)).rewrite((address) => (address.line === 3 ? 'aa' : undefined)),
    );
    expect([exact.kind, exact.at, exact.line]).toEqual(['too_large', 20, 3]);
    const early = read(text, within(length + 4));
    const long = thrown(() =>
        early.rewrite((address) => (address.line === 3 ? 'a'.repeat(6) : undefined)),
    );
    expect(long.line).toBe(3);
    const longer = thrown(() =>
        early.rewrite((address) => (address.line === 3 ? 'a'.repeat(40) : undefined)),
    );
    expect([longer.at, longer.line]).toEqual([19, 3]);
    expect(
        read(text, within(length + 4)).rewrite((address) =>
            address.line === 5 ? 'bbbbb' : undefined,
        ),
    ).toBe('#EXTM3U\n#EXTINF:1,\na\n#EXTINF:1,\nbbbbb\n');
    const wide = thrown(() =>
        read(text, within(length + 4)).rewrite((address) =>
            address.line === 3 ? 'ééé' : undefined,
        ),
    );
    expect([wide.kind, wide.at]).toEqual(['too_large', 20]);
});
