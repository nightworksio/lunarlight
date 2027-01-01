import { expect, test } from 'vitest';

import { Limits, Options, read, readEvery } from '../src/index.ts';
import { thrown } from './refused.ts';
import { walked } from './walked.ts';

/** What each address of `text` names, with what it is. */
function found(text: string, options?: Options): string[] {
    return readEvery(text, options).addresses.map((address) =>
        [address.line, address.role, address.tag, address.attribute, address.reference]
            .filter((part) => part !== undefined)
            .join(' '),
    );
}

test('each line that is no tag and no comment is an address', () => {
    expect(found('')).toEqual([]);
    expect(found('\n \t\n\uFEFF\n')).toEqual([]);
    expect(found('\uFEFFa.ts\n\t b c.ts \t\r\n# d.ts\n\uFEFF #e.ts\nf.ts\rg.ts')).toEqual([
        '1 segment a.ts',
        '2 segment b c.ts',
        '5 segment f.ts',
        '6 segment g.ts',
    ]);
});

test('a quoted URI of any tag is an address, and nothing else of one', () => {
    for (const [tag, one] of [
        ['#EXT-X-KEY:METHOD=AES-128,URI="k"', 'EXT-X-KEY URI k'],
        ['  #ext-x-new:uri="k"', 'EXT-X-NEW URI k'],
        ['#EXTINF\tURI="k"', 'EXTINF URI k'],
        ['#EXTINF:6.0 uri \t= "k",title"', 'EXTINF URI k'],
        ['#EXT-X-STEER:SERVER-URI="k"', 'EXT-X-STEER SERVER-URI k'],
        ['#EXT-X-A:X-Asset-List="k"', 'EXT-X-A X-ASSET-LIST k'],
        ['#EXT-X-A:"a=",="b",URI="k"', 'EXT-X-A URI k'],
    ] as const) {
        expect(found(tag), tag).toEqual([`1 attribute ${one}`]);
    }
    for (const none of [
        '#EXT-X-A:URI=k',
        '#EXT-X-A:URI=""',
        '#EXT-X-A:URI="k',
        '#EXT-X-A:URI"k"',
        '#EXT="k"',
        '#EXT-X-A:URI-X="k"',
        '#EX-X-A:URI="k"',
        '#URI="k"',
    ]) {
        expect(found(none), none).toEqual([]);
    }
});

test('an address of a tag is not found again where its text stands twice', () => {
    const every = readEvery('#EXT-X-A:URI="é",URI="é"\né\n');
    expect(every.addresses.map((address) => address.span)).toEqual([
        [14, 16],
        [23, 25],
        [27, 29],
    ]);
});

test('every address of a playlist is found as its reader finds it', () => {
    const text =
        '#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="key"\n#EXT-X-DATERANGE:ID="a",CLASS="com.apple.hls.preload",X-URI="next.m3u8"\n#EXTINF:6,\n  seg.ts \n';
    const options = new Options({ address: 'https://a.example/main.m3u8' });
    const shown = (addresses: ReturnType<typeof read>['addresses']) =>
        addresses.map((one) => [one.toJSON(), one.span, one.reference, one.resolved]);
    const playlist = read(text, options);
    expect(playlist.addresses).toHaveLength(3);
    expect(shown(readEvery(text, options).addresses)).toEqual(shown(playlist.addresses));
});

test('an address is written again and every other byte is kept', () => {
    const text = '\uFEFF#EXT-X-NEW:uri="a" ,x\t\r\n\u0001b\n#é\rc ';
    const every = readEvery(text);
    expect(every.text).toBe(text);
    expect(every.rewrite((address) => `/${address.line}`)).toBe(
        '\uFEFF#EXT-X-NEW:uri="/1" ,x\t\r\n/2\n#é\r/4 ',
    );
    expect(every.rewrite(() => undefined)).toBe(text);
    const refused = thrown(() => every.rewrite(() => '#x"'));
    expect([refused.kind, refused.line]).toEqual(['bad_replacement', 1]);
});

test('what bounds the work is refused where it is passed', () => {
    const limits = (lines: number, expanded: number) =>
        new Options({ limits: new Limits().bytes(200).lines(lines).expanded(expanded) });
    const refused = (text: string, options: Options) => {
        const refusal = thrown(() => readEvery(text, options));
        return [refusal.kind, refusal.at];
    };
    expect(refused('a'.repeat(201), limits(1, 0))).toEqual(['too_large', 200]);
    expect(refused('a\nb\n', limits(1, 0))).toEqual(['too_many_lines', 2]);
    const two = '#EXT:URI="a",URI="b"\n';
    expect(refused(two, limits(1, 0))).toEqual(['too_many_lines', 18]);
    expect(refused(`${two}c\n`, limits(2, 0))).toEqual(['too_many_lines', 21]);
    expect(found(`${two}c\n`, limits(3, 0))).toHaveLength(3);
    const defined = '#EXT-X-DEFINE:NAME="a",VALUE="xy"\n';
    expect(refused(`${defined}{$a}\n`, limits(9, 1))).toEqual(['too_expanded', 34]);
    expect(found(`${defined}{$a}\n`, limits(9, 2))).toHaveLength(1);
});

test('a line of many quotes is read in one pass', () => {
    expect(found(`#EXT:${'a " = '.repeat(200_000)}URI="k"`)).toEqual(['1 attribute EXT URI k']);
});

test('what walks its own properties sees no address', () => {
    const every = readEvery('https://a.example/?token=hush\n');
    expect(walked(every)).not.toContain('hush');
    expect(JSON.stringify(every)).toBe('{"addresses":1}');
});
