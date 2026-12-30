import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Limits, Options, type Playlist, type Skip, Variables, read } from '../src/index.ts';
import { thrown } from './refused.ts';
import { walked } from './walked.ts';

const AT = 'https://door.home:8443/library/1/main.m3u8';

const options = (more: { readonly imported?: Variables } = {}): Options =>
    new Options({ address: AT, ...more });

function refused(text: string | Uint8Array, given: Options = options()): [string, number] {
    const error = thrown(() => read(text, given));
    return [error.kind, error.line];
}

function resolved(playlist: Playlist): (string | undefined)[] {
    return playlist.addresses.map((address) => address.resolved);
}

function reasons(playlist: Playlist): [number, Skip][] {
    return playlist.skipped.map((skipped) => [skipped.line, skipped.reason]);
}

function slice(playlist: Playlist, [start, end]: readonly [number, number]): string {
    return new TextDecoder().decode(utf8(playlist.text).subarray(start, end));
}

test("a media playlist's segments are resolved against its address", () => {
    const media = read(
        '#EXTM3U\n#EXTINF:6.0,\nseg-1.ts\n#EXTINF:6.0,\n/library/1/seg-2.ts\n',
        options(),
    );
    expect(media.kind).toBe('media');
    expect(resolved(media)).toEqual([
        'https://door.home:8443/library/1/seg-1.ts',
        'https://door.home:8443/library/1/seg-2.ts',
    ]);
    expect(media.addresses.every((address) => address.role === 'segment')).toBe(true);
    expect(media.tags).toHaveLength(3);
    expect(media.skipped).toEqual([]);
    expect(media.version).toBeUndefined();
});

test('every address a tag names is found, from the key and the map to a rendition', () => {
    const media = read(
        '#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="key.bin",IV=0x1\n#EXT-X-MAP:URI="init.mp4"\n#EXT-X-PART:DURATION=1,URI="p.mp4"\n#EXT-X-PRELOAD-HINT:TYPE=PART,URI="h.mp4"\n#EXT-X-RENDITION-REPORT:URI="../2/m.m3u8"\n#EXT-X-DATERANGE:ID="ad",CLASS="com.apple.hls.interstitial",START-DATE="2026-01-01T00:00:00Z",X-ASSET-URI="ad.m3u8"\n#EXT-X-DATERANGE:ID="p",CLASS="com.apple.hls.preload",START-DATE="2026-01-01T00:00:00Z",X-URI="pre.m3u8"\n#EXT-X-DATERANGE:ID="x",START-DATE="2026-01-01T00:00:00Z",X-ASSET-URI="not.m3u8"\n#EXT-X-DATERANGE:ID="y",CLASS=com.apple.hls.preload,X-URI="no.m3u8"\n',
        options(),
    );
    expect(media.addresses.map((address) => [address.tag, address.attribute])).toEqual([
        ['EXT-X-KEY', 'URI'],
        ['EXT-X-MAP', 'URI'],
        ['EXT-X-PART', 'URI'],
        ['EXT-X-PRELOAD-HINT', 'URI'],
        ['EXT-X-RENDITION-REPORT', 'URI'],
        ['EXT-X-DATERANGE', 'X-ASSET-URI'],
        ['EXT-X-DATERANGE', 'X-URI'],
    ]);
    expect(media.addresses[4]?.resolved).toBe('https://door.home:8443/library/2/m.m3u8');
    const key = media.addresses[0];
    expect([key?.line, key?.role, key?.span]).toEqual([2, 'attribute', [39, 46]]);
    expect(slice(media, key?.span ?? [0, 0])).toBe('key.bin');
    expect(media.tags[1]?.attribute('IV')?.asHex()).toBe('1');
});

test("a multivariant playlist's variants are the lines after their tags", () => {
    const multivariant = read(
        '#EXTM3U\n#EXT-X-CONTENT-STEERING:SERVER-URI="steer.json"\n#EXT-X-SESSION-KEY:METHOD=AES-128,URI="k.bin"\n#EXT-X-SESSION-DATA:DATA-ID="x",URI="d.json"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="a",NAME="English, described",URI="a/en.m3u8"\n#EXT-X-I-FRAME-STREAM-INF:BANDWIDTH=1,URI="i.m3u8"\n#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS="avc1.64001f,mp4a.40.2"\n\n# the low one\n  v.m3u8  \n',
        options(),
    );
    expect(multivariant.kind).toBe('multivariant');
    expect(multivariant.addresses.map((address) => address.role)).toEqual([
        'attribute',
        'attribute',
        'attribute',
        'attribute',
        'attribute',
        'variant',
    ]);
    const variant = multivariant.addresses[5];
    expect(slice(multivariant, variant?.span ?? [0, 0])).toBe('v.m3u8');
    expect([variant?.line, variant?.tag, variant?.attribute]).toEqual([10, undefined, undefined]);
    expect(reasons(multivariant)).toEqual([
        [8, 'blank'],
        [9, 'comment'],
    ]);
    expect(multivariant.skipped[0]?.span).toEqual([338, 338]);
});

test('lines end in a line feed, or a carriage return before one', () => {
    const crlf = read('#EXTM3U\r\n#EXTINF:1,\r\nseg-1.ts\r\n', options());
    expect(slice(crlf, crlf.addresses[0]?.span ?? [0, 0])).toBe('seg-1.ts');
    expect(crlf.tags[1]?.span).toEqual([9, 19]);
    expect(refused('#EXTM3U\r#EXTINF:1,\nx')).toEqual(['control_character', 1]);
    expect(refused('#EXTM3U\n#EXTINF:1,\nx\r')).toEqual(['control_character', 3]);
    expect(refused('#EXTM3U\n#EXTINF:1,\tx\nx')).toEqual(['control_character', 2]);
    expect(refused('#EXTM3U\n# \u0085\n')).toEqual(['control_character', 2]);
    for (const control of [
        '\u0000',
        '\u0009',
        '\u000B',
        '\u000C',
        '\u000E',
        '\u001F',
        '\u007F',
        '\u009F',
    ]) {
        const error = thrown(() => read(`#EXTM3U\n# é${control}\n`));
        expect([error.kind, error.at], JSON.stringify(control)).toEqual(['control_character', 12]);
    }
    // Ѐ and € hold bytes from 0x80 to 0x9F past their first, which no control starts.
    for (const plain of [' ', '~', '\u00A0', '\u00BF', '\u0400', '\u20AC']) {
        expect(read(`#EXTM3U\n# ${plain}\n`).skipped, JSON.stringify(plain)).toHaveLength(1);
    }
});

test('a playlist opens with its header in UTF-8 and no byte order mark', () => {
    expect(refused('')).toEqual(['not_a_playlist', 1]);
    expect(refused('#extm3u\n')).toEqual(['not_a_playlist', 1]);
    expect(refused('#EXTM3U \n')).toEqual(['not_a_playlist', 1]);
    expect(refused('\n#EXTM3U\n')).toEqual(['not_a_playlist', 1]);
    expect(refused('\uFEFF#EXTM3U\n')).toEqual(['byte_order_mark', 1]);
    const first = thrown(() => read('\u0001#EXTM3U\n'));
    expect([first.kind, first.at]).toEqual(['control_character', 0]);
    const error = thrown(() => read(new Uint8Array([...utf8('#EXTM3U\n# '), 0xff, 0x0a])));
    expect([error.kind, error.at, error.line]).toEqual(['encoding', 10, 2]);
    expect(refused('#EXTM3U\n#EXTM3U')).toEqual(['repeated_tag', 2]);
    expect(read('#EXTM3U').tags.map((tag) => tag.name)).toEqual(['EXTM3U']);
    expect(read('#EXTM3U\n\n').skipped).toEqual([
        expect.objectContaining({ line: 2, reason: 'blank' }),
    ]);
});

test('a tag is known only in its own case', () => {
    const media = read(
        '#EXTM3U\n#ext-x-map:uri="https://elsewhere.example/init.mp4"\n#EXT-x-key:URI="k"\n#EXT-X-UNKNOWN:URI="u"\n#ext-x-unknown\n#EX:T-X\n#EXT\n#EXTINF:1,\nx\n',
        options(),
    );
    expect(reasons(media)).toEqual([
        [2, 'tag_case'],
        [3, 'tag_case'],
        [4, 'unknown_tag'],
        [5, 'comment'],
        [6, 'comment'],
        [7, 'unknown_tag'],
    ]);
    expect(media.addresses).toHaveLength(1);
    // The long s is a capital S to Unicode's case, and no letter of ASCII's.
    expect(reasons(read('#EXTM3U\n#EXT-X-\u017FTART:TIME-OFFSET=1'))).toEqual([[2, 'unknown_tag']]);
});

test('a tag with a required attribute it does not know is skipped with its variant', () => {
    const multivariant = read(
        '#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-FUTURE=YES\nfuture.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-VIDEO-LAYOUT="CH-STEREO"\nstereo.m3u8\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="a",NAME="b",REQ-VIDEO-LAYOUT="x",URI="m"\n#EXT-X-I-FRAME-STREAM-INF:BANDWIDTH=1,REQ-VIDEO-LAYOUT="x",URI="i"\n',
        options(),
    );
    expect(reasons(multivariant)).toEqual([
        [2, 'required_attribute'],
        [3, 'skipped_variant'],
        [6, 'required_attribute'],
    ]);
    expect(resolved(multivariant)).toEqual([
        'https://door.home:8443/library/1/stereo.m3u8',
        'https://door.home:8443/library/1/i',
    ]);
    const skippedThenNone = read(
        '#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-X=1\n#EXT-X-STREAM-INF:BANDWIDTH=2\nv.m3u8\n',
    );
    expect(skippedThenNone.addresses[0]?.role).toBe('variant');
    expect(read('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-X=1\n').addresses).toEqual([]);
    expect(refused('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n#EXT-X-STREAM-INF:REQ-X=1\nv')).toEqual(
        ['variant_without_address', 2],
    );
    expect(reasons(read('#EXTM3U\n#EXT-X-MAP:URI="a",XREQ-A=1,REQ=1'))).toEqual([]);
    const media = read('#EXTM3U\n#EXT-X-MAP:URI="a",REQ-X=1\n#EXTINF:1,\ns.ts');
    expect(reasons(media)).toEqual([[2, 'required_attribute']]);
    expect(media.addresses.map((address) => [address.role, address.reference])).toEqual([
        ['segment', 's.ts'],
    ]);
});

test('a variant has its address on a line after it', () => {
    expect(refused('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n')).toEqual([
        'variant_without_address',
        2,
    ]);
    expect(
        refused('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n#EXT-X-STREAM-INF:BANDWIDTH=2\nv.m3u8'),
    ).toEqual(['variant_without_address', 2]);
    const multivariant = read('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n#EXT-X-UNKNOWN\n\nv.m3u8');
    expect(multivariant.addresses[0]?.role).toBe('variant');
});

test('a playlist is of one kind', () => {
    expect(refused('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n#EXTINF:1,\ns.ts')).toEqual([
        'mixed_kinds',
        4,
    ]);
    expect(
        refused('#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="a",NAME="b"'),
    ).toEqual(['mixed_kinds', 3]);
    expect(refused('#EXTM3U\n#EXT-X-SESSION-DATA:DATA-ID="a",VALUE="b"\nstray.ts')).toEqual([
        'mixed_kinds',
        3,
    ]);
    const empty = read('#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS');
    expect(empty.kind).toBe('either');
    expect(empty.version).toBe(7n);
    expect(read('#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-VERSION:3').kind).toBe('media');
    expect(
        read('#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="a",NAME="b"\n#EXT-X-START:TIME-OFFSET=1')
            .kind,
    ).toBe('multivariant');
    // A skipped tag says nothing of the kind.
    expect(read('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-X=1\nv.m3u8\n').kind).toBe('either');
});

// A line with spaces before its `#` is a tag or a comment to a player that trims it and an address
// to one that does not, so it is neither here.
test('a line with spaces before its hash is skipped for them', () => {
    const media = read(
        '#EXTM3U\n #EXT-X-KEY:METHOD=AES-128,URI="https://elsewhere.example/k"\n  # a comment\n#EXTINF:1,\ns.ts\n',
        options(),
    );
    expect(reasons(media)).toEqual([
        [2, 'indented'],
        [3, 'indented'],
    ]);
    expect(resolved(media)).toEqual(['https://door.home:8443/library/1/s.ts']);
    expect(media.tags).toHaveLength(2);
    // It is no address of the variant before it, whose address comes after.
    const variant = read('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n #v.m3u8\nv.m3u8\n');
    expect(reasons(variant)).toEqual([[3, 'indented']]);
    expect(variant.addresses[0]?.line).toBe(4);
    expect(variant.kind).toBe('multivariant');
    // Nor does it make a playlist a media one, as an address would.
    expect(read('#EXTM3U\n #s.ts\n').kind).toBe('either');
    // A `#` inside an address is the address's.
    expect(read('#EXTM3U\n#EXTINF:1,\n s.ts#t=1\n').addresses[0]?.reference).toBe('s.ts#t=1');
});

test("a known tag's value is in its form", () => {
    for (const good of [
        '#EXT-X-ENDLIST',
        '#EXT-X-TARGETDURATION:6',
        '#EXT-X-PLAYLIST-TYPE:VOD',
        '#EXTINF:6.006,',
        '#EXTINF:6,a title, with commas',
        '#EXT-X-BYTERANGE:1000',
        '#EXT-X-BYTERANGE:1000@20',
        '#EXT-X-PROGRAM-DATE-TIME:2026-01-01T00:00:00.000Z',
    ]) {
        expect(read(`#EXTM3U\n${good}`).tags, good).toHaveLength(2);
    }
    for (const bad of [
        '#EXT-X-ENDLIST:',
        '#EXT-X-ENDLIST:YES',
        '#EXT-X-TARGETDURATION',
        '#EXT-X-TARGETDURATION:6.0',
        '#EXT-X-PLAYLIST-TYPE:"VOD"',
        '#EXT-X-PLAYLIST-TYPE:',
        '#EXT-X-PLAYLIST-TYPE',
        '#EXTINF:6',
        '#EXTINF',
        '#EXTINF:-1,',
        '#EXT-X-BYTERANGE:1000@',
        '#EXT-X-BYTERANGE:@1',
        '#EXT-X-BYTERANGE:1@2@3',
        '#EXT-X-BYTERANGE',
        '#EXT-X-PROGRAM-DATE-TIME:',
        '#EXT-X-PROGRAM-DATE-TIME',
        '#EXT-X-KEY',
    ]) {
        expect(refused(`#EXTM3U\n${bad}`), bad).toEqual(['bad_tag', 2]);
    }
});

test('an attribute list is held to its grammar, and refused where it stops being one', () => {
    const stops: [string, number][] = [
        ['', 0],
        ['=1', 0],
        ['uri="x"', 0],
        ['A', 1],
        ['A =1', 1],
        ['A= 1', 2],
        ['A=', 2],
        ['A=1,', 3],
        ['A=1,,B=2', 4],
        ['A="x', 2],
        ['A="x"B=1', 5],
        ['A="x" ,B=1', 5],
        ['A=x"', 3],
        ['A=x y', 3],
        ['"URI=a",URI="b"', 0],
        ['@=1', 0],
        ['[=1', 0],
        ['/=1', 0],
        [':=1', 0],
        ['A=,B=1', 2],
    ];
    for (const [list, stop] of stops) {
        const error = thrown(() => read(`#EXTM3U\n#EXT-X-START:${list}`));
        expect([error.kind, error.at - 21], list).toEqual(['bad_attributes', stop]);
    }
    const listed = read('#EXTM3U\n#EXT-X-START:AZ09-=1,B="x,URI=y",C=""');
    expect(
        listed.tags[1]?.attributes.map((attribute) => [attribute.name, attribute.value.written()]),
    ).toEqual([
        ['AZ09-', '1'],
        ['B', '"x,URI=y"'],
        ['C', '""'],
    ]);
    expect(refused('#EXTM3U\n#EXT-X-MAP:URI="a",URI="b"')).toEqual(['repeated_attribute', 2]);
    expect(thrown(() => read('#EXTM3U\n#EXT-X-MAP:URI="a",URI="b"')).at).toBe(27);
    expect(thrown(() => read('#EXTM3U\n#EXT-X-MAP:URI="a",X')).at).toBe(28);
});

test('an address attribute is a quoted string that says something', () => {
    expect(refused('#EXTM3U\n#EXT-X-MAP:URI=init.mp4')).toEqual(['unquoted_address', 2]);
    expect(thrown(() => read('#EXTM3U\n#EXT-X-MAP:A=1,URI=init.mp4')).at).toBe(27);
    expect(refused('#EXTM3U\n#EXT-X-MAP:URI=""')).toEqual(['empty_address', 2]);
    expect(thrown(() => read('#EXTM3U\n#EXT-X-MAP:URI=""')).at).toBe(24);
    const quoted = read('#EXTM3U\n#EXT-X-MAP:URI="a,URI=b"');
    expect(quoted.addresses[0]?.reference).toBe('a,URI=b');
    expect(quoted.addresses[0]?.span).toEqual([24, 31]);
});

test('a value that only looks like an address attribute is read by its own', () => {
    const multivariant = read('#EXTM3U\n#EXT-X-MEDIA:NAME="x,URI=seg.ts",URI="a.m3u8",XURI="no"');
    expect(multivariant.addresses.map((address) => address.reference)).toEqual(['a.m3u8']);
});

test('variables are defined before they are used, and replaced once', () => {
    const text =
        '#EXTM3U\n#EXT-X-DEFINE:QUERYPARAM="base"\n#EXT-X-DEFINE:NAME="iv",VALUE="0A"\n#EXT-X-DEFINE:NAME="seg",VALUE="{$base}"\n#EXT-X-KEY:METHOD=AES-128,URI="{$base}k",IV=0x{$iv}\n#EXTINF:1,\n{$seg}a.ts\n';
    const at = new Options({
        address: 'https://a.example/m.m3u8?base=https%3A%2F%2Fcdn.example%2F%7B%24iv%7D',
    });
    const media = read(text, at);
    expect(resolved(media)).toEqual([
        'https://cdn.example/{$iv}k',
        'https://cdn.example/{$iv}a.ts',
    ]);
    expect(media.tags[4]?.attribute('IV')?.asHexBytes()).toEqual(new Uint8Array([0x0a]));
    expect(media.tags[4]?.attribute('IV')?.isQuoted).toBe(false);
    expect(media.variables.size).toBe(3);
    expect(media.variables.get('seg')).toBe('https://cdn.example/{$iv}');
    expect(refused('#EXTM3U\n#EXT-X-START:TIME-OFFSET=0X{$a}', at)).toEqual([
        'undefined_variable',
        2,
    ]);
});

test('a reference to no variable before it is refused', () => {
    expect(refused('#EXTM3U\n#EXTINF:1,\n{$a}.ts\n#EXT-X-DEFINE:NAME="a",VALUE="x"')).toEqual([
        'undefined_variable',
        3,
    ]);
    const error = thrown(() => read('#EXTM3U\n#EXT-X-MAP:URI="x{$a}"'));
    expect([error.kind, error.at]).toEqual(['undefined_variable', 25]);
    expect(thrown(() => read('#EXTM3U\n#EXT-X-START:A=0x{$a}')).at).toBe(25);
    expect(thrown(() => read('#EXTM3U\n#EXTINF:1,\n  x{$a}')).at).toBe(22);
    expect(refused('#EXTM3U\n#EXT-X-DEFINE:NAME="a",VALUE="{$a}"')).toEqual([
        'undefined_variable',
        2,
    ]);
    const unread = read('#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="a",NAME="b",CHANNELS={$x}');
    expect(unread.tags[1]?.attribute('CHANNELS')?.text).toBe('{$x}');
    expect(unread.tags[1]?.attribute('NONE')).toBeUndefined();
    const named = read(
        '#EXTM3U\n#EXT-X-DEFINE:NAME="a",VALUE="x"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="g",NAME="{$a}"\n#EXT-X-START:TIME-OFFSET=10x{$a}',
    );
    expect(named.tags[2]?.attribute('NAME')?.text).toBe('x');
    expect(named.tags[3]?.attribute('TIME-OFFSET')?.text).toBe('10x{$a}');
});

test('a definition names one variable in one way', () => {
    for (const bad of [
        '#EXT-X-DEFINE:VALUE="x"',
        '#EXT-X-DEFINE:NAME="a"',
        '#EXT-X-DEFINE:NAME="a",IMPORT="b",VALUE="x"',
        '#EXT-X-DEFINE:IMPORT="a",QUERYPARAM="b"',
        '#EXT-X-DEFINE:NAME=a,VALUE="x"',
        '#EXT-X-DEFINE:NAME="a.b",VALUE="x"',
        '#EXT-X-DEFINE:NAME="a",VALUE=x',
        '#EXT-X-DEFINE:IMPORT="a",VALUE="x"',
        '#EXT-X-DEFINE:QUERYPARAM="a",VALUE="x"',
        '#EXT-X-DEFINE:NAME="{$a}",VALUE="x"',
    ]) {
        expect(refused(`#EXTM3U\n${bad}`), bad).toEqual(['bad_define', 2]);
    }
    expect(
        refused('#EXTM3U\n#EXT-X-DEFINE:NAME="a",VALUE="1"\n#EXT-X-DEFINE:NAME="a",VALUE="2"'),
    ).toEqual(['repeated_variable', 3]);
    const other = read('#EXTM3U\n#EXT-X-DEFINE:NAME="a",VALUE="",X-OTHER=1');
    expect(other.variables.get('a')).toBe('');
    expect(other.kind).toBe('either');
});

test("an import reads the multivariant playlist's variables", () => {
    const imported = new Variables().with('token', 't1');
    const text = '#EXTM3U\n#EXT-X-DEFINE:IMPORT="token"\n#EXTINF:1,\ns.ts?t={$token}\n';
    const media = read(text, options(imported === undefined ? {} : { imported }));
    expect(media.addresses[0]?.reference).toBe('s.ts?t=t1');
    expect(refused(text)).toEqual(['unimported_variable', 2]);
    const other = new Variables().with('other', 'x');
    expect(refused(text, options(other === undefined ? {} : { imported: other }))).toEqual([
        'unimported_variable',
        2,
    ]);
    const multivariant =
        '#EXTM3U\n#EXT-X-DEFINE:IMPORT="token"\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8';
    expect(refused(multivariant, options(imported === undefined ? {} : { imported }))).toEqual([
        'bad_define',
        2,
    ]);
    // A playlist no line makes multivariant may import, and is of neither kind.
    const header = read(
        '#EXTM3U\n#EXT-X-DEFINE:IMPORT="token"\n',
        options(imported === undefined ? {} : { imported }),
    );
    expect([header.kind, header.variables.get('token')]).toEqual(['either', 't1']);
    const twice = new Variables().with('a', '1')?.with('b', '2');
    const first = thrown(() =>
        read(
            '#EXTM3U\n#EXT-X-DEFINE:IMPORT="a"\n#EXT-X-DEFINE:IMPORT="b"\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv',
            options(twice === undefined ? {} : { imported: twice }),
        ),
    );
    expect([first.kind, first.line]).toEqual(['bad_define', 2]);
});

test("a query parameter is read from the playlist's address", () => {
    const text = '#EXTM3U\n#EXT-X-DEFINE:QUERYPARAM="token"\n#EXTINF:1,\ns.ts?t={$token}\n';
    const at = new Options({ address: 'https://a.example/p/m.m3u8?token=a%2Fb' });
    expect(read(text, at).addresses[0]?.reference).toBe('s.ts?t=a/b');
    expect(refused(text)).toEqual(['missing_query_parameter', 2]);
    expect(refused(text, new Options())).toEqual(['missing_query_parameter', 2]);
    expect(refused(text, new Options({ address: 'https://a.example/m.m3u8?token=%22' }))).toEqual([
        'bad_query_parameter',
        2,
    ]);
});

test('without an address only an absolute reference is resolved', () => {
    const media = read(
        '#EXTM3U\n#EXTINF:1,\nrelative.ts\n#EXTINF:1,\nHTTPS://A.example/./b/../c.ts?x#y\n',
    );
    expect(resolved(media)).toEqual([undefined, 'HTTPS://A.example/c.ts?x#y']);
    expect(refused('#EXTM3U', new Options({ address: '/main.m3u8' }))).toEqual([
        'relative_base',
        1,
    ]);
    const secret = SecretText.of('https://a.example/m.m3u8?token=').andSecret(new Secret('hush'));
    const signed = read('#EXTM3U\n#EXTINF:1,\ns.ts', new Options({ address: secret }));
    expect(resolved(signed)).toEqual(['https://a.example/s.ts']);
});

test('an address line empty once replaced is refused', () => {
    expect(refused('#EXTM3U\n#EXT-X-DEFINE:NAME="e",VALUE=""\n#EXTINF:1,\n{$e}')).toEqual([
        'empty_address',
        4,
    ]);
});

test('a playlist is read within its limits', () => {
    const text = '#EXTM3U\n#EXTINF:1,\na.ts\n';
    const exact = new Limits().bytes(utf8(text).length).lines(3).expanded(0);
    expect(read(text, new Options({ limits: exact })).addresses).toHaveLength(1);
    const short = thrown(() =>
        read(text, new Options({ limits: exact.bytes(utf8(text).length - 1) })),
    );
    expect([short.kind, short.limit, short.at, short.message]).toEqual([
        'too_large',
        23,
        23,
        'line 3: the playlist is longer than 23 bytes',
    ]);
    const few = thrown(() =>
        read(text, new Options({ limits: new Limits().bytes(100).lines(2).expanded(0) })),
    );
    expect([few.kind, few.limit, few.line, few.at]).toEqual(['too_many_lines', 2, 3, 19]);
    const large = new Uint8Array([...utf8('#EXTM3U\n# '), 0xff]);
    expect(refused(large, new Options({ limits: new Limits().bytes(5) }))).toEqual([
        'too_large',
        1,
    ]);
    const cut = new Uint8Array([...utf8('#EXTM3U\n# '), 0xc3, 0xa9]);
    expect(refused(cut, new Options({ limits: new Limits().bytes(11) }))).toEqual(['too_large', 2]);
});

test('what variables add is held to its limit', () => {
    const text = '#EXTM3U\n#EXT-X-DEFINE:NAME="a",VALUE="1234"\n#EXTINF:1,\n{$a}{$a}\n';
    const enough = new Options({ limits: new Limits().expanded(8) });
    expect(read(text, enough).addresses[0]?.reference).toBe('12341234');
    const error = thrown(() => read(text, new Options({ limits: new Limits().expanded(7) })));
    expect([error.kind, error.limit, error.line, error.at]).toEqual(['too_expanded', 7, 4, 55]);
});

test('a playlist never shows what it says', () => {
    const media = read(
        '#EXTM3U\n#EXT-X-DEFINE:NAME="t",VALUE="hush"\n#EXT-X-KEY:METHOD=AES-128,URI="k?token=hush"\n#EXTINF:1,\ns.ts?token=hush\n# hush\n',
        options(),
    );
    const shown = [media, ...media.tags, ...media.addresses].map((one) => inspect(one)).join(' ');
    const written = JSON.stringify([media, media.tags, media.addresses]);
    for (const either of [shown, written]) {
        expect(either).not.toContain('hush');
    }
    expect(inspect(media)).toBe(
        "Playlist {\n  kind: 'media',\n  version: undefined,\n  tags: 4,\n  addresses: 2,\n  skipped: 1,\n  variables: 1\n}",
    );
    expect(inspect(media.tags[2])).toBe(
        "Tag { line: 3, name: 'EXT-X-KEY', attributes: [ 'METHOD', 'URI' ] }",
    );
    expect(inspect(media.addresses[0])).toBe(
        "Address { line: 3, role: 'attribute', tag: 'EXT-X-KEY', attribute: 'URI' }",
    );
    expect(JSON.stringify(read('#EXTM3U\n#EXT-X-VERSION:9'))).toBe(
        '{"kind":"multivariant","version":"9","tags":2,"addresses":0,"skipped":0,"variables":0}',
    );
    expect(inspect(new Options({ address: AT }))).not.toContain('door');
});

test('no walk of the properties of a playlist, a tag or an address reaches what it says', () => {
    const media = read(
        '#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="k?token=hush"\n#EXTINF:1,hush\ns.ts?token=hush\n',
        options(),
    );
    const [, key, inf] = media.tags;
    const [uri, segment] = media.addresses;
    for (const one of [media, key, inf, uri, segment]) {
        expect(walked(one ?? {})).not.toContain('hush');
    }
    expect([media.text.includes('hush'), inf?.value, uri?.reference, segment?.resolved]).toEqual([
        true,
        '1,hush',
        'k?token=hush',
        'https://door.home:8443/library/1/s.ts?token=hush',
    ]);
});

test('a tag answers its parts', () => {
    const media = read('#EXTM3U\n#EXTINF:6.006,title\n#EXT-X-MAP:URI="i"\nx');
    const inf = media.tags[1];
    expect([inf?.line, inf?.name, inf?.value]).toEqual([2, 'EXTINF', '6.006,title']);
    expect(inf?.attributes).toEqual([]);
    expect(inf?.attribute('URI')).toBeUndefined();
    const map = media.tags[2];
    expect(map?.attributes[0]?.name).toBe('URI');
    expect(map?.attributes[0]?.value.asQuoted()).toBe('i');
    expect(media.tags[0]?.value).toBeUndefined();
    expect(media.text).toBe('#EXTM3U\n#EXTINF:6.006,title\n#EXT-X-MAP:URI="i"\nx');
    expect(read('#EXTM3U\n \n').skipped[0]?.span).toEqual([8, 9]);
});
