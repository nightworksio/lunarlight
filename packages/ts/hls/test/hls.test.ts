import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    KINDS,
    Limits,
    MOST_BYTES,
    MOST_DIGITS,
    MOST_EXPANDED,
    MOST_LINES,
    Options,
    PLAYLIST_KINDS,
    PlaylistError,
    ROLES,
    SKIPS,
    read,
    says,
} from '../src/index.ts';
import { CLASSES, REQUIRED, TAGS, addressesOf, known, knowsRequired } from '../src/tags.ts';

test('the tables are the Rust crate’s', () => {
    expect(tables('hls')).toEqual({
        CLASSES: Object.fromEntries(
            [...CLASSES].map(([classed, names]) => [String(classed), names]),
        ),
        KINDS: KINDS.map((kind) => [kind, says(kind)]),
        LIMITS: { bytes: MOST_BYTES, lines: MOST_LINES, expanded: MOST_EXPANDED },
        MOST_DIGITS,
        PLAYLIST_KINDS,
        REQUIRED: Object.fromEntries(REQUIRED),
        ROLES,
        SKIPS,
        TAGS: TAGS.map(({ name, form, group, once, addresses }) => [
            name,
            form,
            group,
            once,
            addresses,
        ]),
    });
});

test('a tag is known by its exact name', () => {
    expect(known('EXT-X-KEY')).toEqual({
        name: 'EXT-X-KEY',
        form: 'attributes',
        group: 'media',
        once: false,
        addresses: ['URI'],
    });
    for (const unknown of ['ext-x-key', 'EXT-X-KEY ', 'EXT-X-ALLOW-CACHE', 'constructor', '']) {
        expect(known(unknown), unknown).toBeUndefined();
    }
});

test("a date range's addresses are those of its class", () => {
    const range = known('EXT-X-DATERANGE');
    const media = known('EXT-X-MEDIA');
    if (range === undefined || media === undefined) {
        throw new Error('the tags are known');
    }
    expect(addressesOf(range, 'com.apple.hls.interstitial')).toEqual([
        'X-ASSET-URI',
        'X-ASSET-LIST',
    ]);
    expect(addressesOf(range, 'com.apple.hls.preload')).toEqual(['X-URI']);
    expect(addressesOf(range, 'com.example.ad')).toEqual([]);
    expect(addressesOf(range, undefined)).toEqual([]);
    expect(addressesOf(media, 'com.apple.hls.interstitial')).toEqual(['URI']);
});

test('only a variant knows a required attribute', () => {
    expect(knowsRequired('EXT-X-STREAM-INF', 'REQ-VIDEO-LAYOUT')).toBe(true);
    expect(knowsRequired('EXT-X-I-FRAME-STREAM-INF', 'REQ-VIDEO-LAYOUT')).toBe(true);
    expect(knowsRequired('EXT-X-STREAM-INF', 'REQ-OTHER')).toBe(false);
    expect(knowsRequired('EXT-X-MEDIA', 'REQ-VIDEO-LAYOUT')).toBe(false);
});

test('each kind says what it means and its limit, and never what the playlist says', () => {
    const limited: [string, number, string][] = [
        ['too_large', 4, 'the playlist is longer than 4 bytes'],
        ['too_large', 1, 'the playlist is longer than 1 byte'],
        ['too_many_lines', 5, 'the playlist has more than 5 lines'],
        ['too_many_lines', 1, 'the playlist has more than 1 line'],
        ['too_expanded', 6, "the playlist's variables add more than 6 bytes to it"],
        ['too_expanded', 1, "the playlist's variables add more than 1 byte to it"],
    ];
    const bytes = new TextEncoder().encode('#EXTM3U\nhush');
    for (const [kind, limit, words] of limited) {
        expect(says(kind as 'too_large', limit)).toBe(words);
        const error = new PlaylistError(kind as 'too_large', bytes, 8, limit);
        expect([error.name, error.kind, error.limit, error.at, error.line, error.message]).toEqual([
            'PlaylistError',
            kind,
            limit,
            8,
            2,
            `line 2: ${words}`,
        ]);
    }
    for (const kind of KINDS.slice(3)) {
        const error = new PlaylistError(kind, bytes, 8);
        expect(JSON.parse(JSON.stringify(error.said))).toEqual({
            id: 'lines.on_line',
            arguments: { line: error.line, fault: { id: `hls.kind.${kind}`, arguments: {} } },
        });
        expect([error.limit, error.message]).toEqual([undefined, `line 2: ${says(kind)}`]);
    }
    expect(KINDS).toHaveLength(23);
});

test('the defaults take a long playlist, and each setting changes only itself', () => {
    const limits = new Limits();
    expect([limits.mostBytes(), limits.mostLines(), limits.mostExpanded()]).toEqual([
        16 * 1024 * 1024,
        262_144,
        16 * 1024 * 1024,
    ]);
    const set = limits.bytes(1).lines(2).expanded(3);
    expect([set.mostBytes(), set.mostLines(), set.mostExpanded()]).toEqual([1, 2, 3]);
    expect([limits.mostBytes(), limits.mostLines(), limits.mostExpanded()]).toEqual([
        MOST_BYTES,
        MOST_LINES,
        MOST_EXPANDED,
    ]);
    const lines = limits.lines(2);
    expect([lines.mostBytes(), lines.mostLines(), lines.mostExpanded()]).toEqual([
        MOST_BYTES,
        2,
        MOST_EXPANDED,
    ]);
    const expanded = limits.expanded(3);
    expect([expanded.mostBytes(), expanded.mostLines(), expanded.mostExpanded()]).toEqual([
        MOST_BYTES,
        MOST_LINES,
        3,
    ]);
    for (const bad of [-1, 1.5, Number.NaN]) {
        expect(() => limits.bytes(bad)).toThrow(RangeError);
        expect(() => limits.lines(bad)).toThrow(RangeError);
        expect(() => limits.expanded(bad)).toThrow(RangeError);
    }
    const options = new Options();
    expect([options.limits().mostBytes(), options.address(), options.imported()]).toEqual([
        MOST_BYTES,
        undefined,
        undefined,
    ]);
    expect(new Options({ address: 'https://a.example/' }).address()?.expose()).toBe(
        'https://a.example/',
    );
    expect(read('#EXTM3U').kind).toBe('either');
});
