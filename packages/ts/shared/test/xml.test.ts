// The XML the readers of a format written in it ask for, read as the Rust crate reads it.
import { expect, test } from 'vitest';

import {
    ENTITIES,
    type Element,
    type Event,
    Reader,
    Refusal,
    child,
    children,
    holds,
    ownText,
    path,
} from '../src/xml.ts';
import { quick } from '../../tools/quick.ts';

/** Every event of `text`, read at a depth of `depth`, to its end. */
function events(text: string, depth = 64, lenient?: boolean): Event[] {
    const reader = new Reader(text, depth, lenient);
    const read: Event[] = [];
    for (let event = reader.read(); !('eof' in event); event = reader.read()) {
        read.push(event);
    }
    return read;
}

/** The root element of `text`, read whole. */
function root(text: string): Element {
    const reader = new Reader(text, 64);
    for (let event = reader.read(); !('eof' in event); event = reader.read()) {
        if ('start' in event) {
            return reader.complete(event.start);
        }
    }
    throw new Error('no root');
}

/** What `text` is refused with, and where. */
function refused(text: string, depth = 64, lenient?: boolean): [Refusal['kind'], number] {
    try {
        events(text, depth, lenient);
    } catch (error) {
        if (error instanceof Refusal) {
            return [error.kind, error.at];
        }
        throw error;
    }
    throw new Error('it was read');
}

test('an element is read with its attributes, its text and what it holds', () => {
    const document = root(
        '<?xml version="1.0"?>\n<!-- a comment -->\n<a:Doc x:Ccy = "EUR" b=\'1\'>\r\n<B>one &amp; &lt;two&gt; &quot;&apos;&#65;&#x42;</B><![CDATA[<raw>\r]]><C/><B>2</B></a:Doc>\n',
    );
    expect(document.local).toBe('Doc');
    expect(document.attributes).toEqual([
        { name: 'x:Ccy', local: 'Ccy', value: 'EUR', from: 57, to: 60 },
        { name: 'b', local: 'b', value: '1', from: 65, to: 66 },
    ]);
    expect(document.name).toBe('a:Doc');
    expect(document.start).toBe(41);
    expect(ownText(document)).toBe('\n<raw>\n');
    expect(child(document, 'B')?.content).toEqual([{ said: 'one & <two> "\'AB', start: 73 }]);
    expect(children(document, 'B').map(ownText)).toEqual(['one & <two> "\'AB', '2']);
    expect(path(document, ['C'])?.content).toEqual([]);
    expect(path(document, ['D', 'E'])).toBeUndefined();
    expect(child(document, 'D')).toBeUndefined();
});

test('a value of an attribute has its line ends and tabs made spaces', () => {
    expect(root('<a b="1\r\n2\r3\n4\t5&#10;"/>').attributes).toEqual([
        { name: 'b', local: 'b', value: '1 2 3 4 5\n', from: 6, to: 21 },
    ]);
});

test('the events of a document are its tags, its text and what else it holds', () => {
    expect(events('<a>x<b/></a> ').map((event) => Object.keys(event)[0])).toEqual([
        'start',
        'text',
        'start',
        'end',
        'end',
        'other',
    ]);
});

test('a document type and an entity it would declare are refused where they stand', () => {
    expect(refused('<!DOCTYPE a [<!ENTITY e "x">]><a>&e;</a>')).toEqual(['doctype', 0]);
    expect(refused('<a>x&e;</a>')).toEqual(['entity', 4]);
    expect(refused('<a b="&e;"/>')).toEqual(['entity', 6]);
    // A name every object inherits is no entity either.
    expect(refused('<a>&constructor;</a>')).toEqual(['entity', 3]);
    expect(refused('<a b="&toString;"/>')).toEqual(['entity', 6]);
});

test('XML names five entities, and no other', () => {
    expect([...ENTITIES]).toEqual([
        ['amp', '&'],
        ['lt', '<'],
        ['gt', '>'],
        ['quot', '"'],
        ['apos', "'"],
    ]);
});

test('a document nests no deeper than it is let', () => {
    expect(events('<a><b/></a>', 2)).toHaveLength(4);
    expect(refused('<a><b><c/></b></a>', 2)).toEqual(['too_deep', 6]);
});

test('a document with no element has no root', () => {
    expect(refused('<?xml version="1.0"?>\n')).toEqual(['no_root', 22]);
    expect(refused('')).toEqual(['no_root', 0]);
});

test('XML that is not well-formed is malformed', () => {
    for (const [text, at] of [
        ['<a>', 3],
        ['<a></b>', 3],
        ['<a></a ', 3],
        ['<a></>', 3],
        ['<a/><b/>', 4],
        ['x<a/>', 0],
        ['<a/> x', 5],
        ['<![CDATA[x]]><a/>', 0],
        ['<a>]]></a>', 3],
        ['<a>x]]></a>', 4],
        ['<a>\u0001</a>', 3],
        ['<a/>\u0001', 4],
        // A character XML does not allow is refused where it stands, before what is wrong around
        // it, and in what is no text too.
        ['<a/>x\u0001', 5],
        ['<a>]]>\u0001</a>', 6],
        ['<a><!--\u0001--></a>', 7],
        ['<a>&amp</a>', 3],
        ['<a>x&amp</a>', 4],
        ['<a b="x&amp"/>', 7],
        ['<a>&#x41g;</a>', 3],
        ['<a>&#x41#x41;</a>', 3],
        ['<a>&#0;</a>', 3],
        ['<a>&#xD800;</a>', 3],
        ['<a>&#x110000;</a>', 3],
        ['<a>&;</a>', 3],
        ['<a>& b</a>', 3],
        ['<a>&#x;</a>', 3],
        ['<1/>', 0],
        ['<a b="1"c="2"/>', 8],
        ['<a b="1" b="2"/>', 9],
        ['<a b/>', 4],
        ['<a b=1/>', 5],
        ['<a b=1x1/>', 5],
        ['<a b=', 5],
        ['<a b="1/>', 5],
        ['<a b="<"/>', 5],
        ['<a b', 4],
        ['<a><!-- x</a>', 3],
        ['<a><?x</a>', 3],
        ['<a><![CDATA[x</a>', 3],
        ['<a><!-- x -- y --></a>', 10],
        ['<a><!--x---></a>', 8],
        ['\ufeff<!----x--><a/>', 5],
        // A character XML does not allow in it is refused before its dashes are.
        ['<a><!-- -- \u0001--></a>', 11],
        ['<a><!-- -- --></a>\u0001', 8],
        ['<a><!-- -- -->\u0001</a>', 8],
        ['<a><?xml version="1.0"?></a>', 3],
        ['<!-- c --><?xml version="1.0"?><a/>', 10],
        [' <?xml version="1.0"?><a/>', 1],
        ['<?XML version="1.0"?><a/>', 0],
        ['<a><??></a>', 3],
        ['<a><? x?></a>', 3],
        ['<a><?1 x?></a>', 3],
        ['<a><?b?c ?></a>', 3],
    ] as const) {
        expect(refused(text), text).toEqual(['malformed', at]);
    }
});

test('a comment and an instruction are read as XML writes them', () => {
    for (const text of [
        '<!----><a/>',
        '<!-- - - --><a/>',
        '<!---x--><a/>',
        '<?xml version="1.0"?><a/>',
        '\ufeff<?xml\nversion="1.0"?><a/>',
        '<?xml-stylesheet href="a"?><a/>',
        '<a><?xmlish?></a>',
        '<?p?><a/>',
    ]) {
        expect(
            events(text).some((event) => 'start' in event),
            text,
        ).toBe(true);
    }
});

test('a lenient reader takes white space before the declaration and dashes in a comment', () => {
    for (const text of [
        ' \t\r\n<?xml version="1.0"?><a/>',
        '\ufeff\n<?xml version="1.0"?><a/>',
        '<!-- x -- y --><a/>',
        '<!--x---><a/>',
    ]) {
        expect(
            events(text, 64, true).some((event) => 'start' in event),
            text,
        ).toBe(true);
    }
    for (const [text, at] of [
        ['<a/><!-- -- ', 4],
        ['<a/><?xml?>', 4],
        ['<!-- --><?xml?><a/>', 8],
        ['<?p?> <?xml?><a/>', 6],
        [' <?XML?><a/>', 1],
    ] as const) {
        expect(refused(text, 64, true), text).toEqual(['malformed', at]);
    }
});

test('a byte order mark is passed over and counted', () => {
    expect(events('\ufeff<a/>')[0]).toMatchObject({ start: { start: 1, inner: 5 } });
    expect(refused('\ufeff')).toEqual(['no_root', 1]);
    expect(refused('\ufeff\ufeff<a/>')).toEqual(['malformed', 1]);
});

test('a character is allowed where XML allows it, a pair of surrogates among them', () => {
    expect(ownText(root('<a>\t\u{1F600}\ue000\ufffd</a>'))).toBe('\t\u{1F600}\ue000\ufffd');
    expect(ownText(root('<a>&#x1F600;</a>'))).toBe('\u{1F600}');
    expect(refused('<a>\ufffe</a>')).toEqual(['malformed', 3]);
    expect(ownText(root('<a>&#xE000;&#xD7FF;</a>'))).toBe('\ue000\ud7ff');
});

test('a character XML does not allow is refused once the step that reads it is taken', () => {
    const reader = new Reader('<a>\u0001</a>', 64);
    expect(reader.read()).toEqual({
        start: {
            name: 'a',
            local: 'a',
            attributes: [],
            start: 0,
            inner: 3,
            end: 3,
            empty: false,
            marked: false,
            content: [],
        },
    });
    expect(() => reader.read()).toThrow(new Refusal('malformed', 3));
});

test('a refusal says what it is and where', () => {
    const refusal = new Refusal('doctype', 3);
    expect([refusal.name, refusal.message, refusal.kind, refusal.at]).toEqual([
        'Refusal',
        'the XML is refused as doctype at 3',
        'doctype',
        3,
    ]);
});

test('a line end in text is one line feed, and a tab stays', () => {
    expect(ownText(root('<a>1\r2\r\n3\n4\t5</a>'))).toBe('1\n2\n3\n4\t5');
});

test('a comment and an instruction within an element are no part of what it holds', () => {
    expect(root('<a><!--c-->x<?p q?></a>').content).toEqual([{ said: 'x', start: 11 }]);
});

test('an element says where its parts are written', () => {
    const document = root('<!-- c --><a b="1">x<c /><d><!--c--></d ></a >');
    const parts = ({ start, inner, end, empty, marked }: Element): unknown => [
        start,
        inner,
        end,
        empty,
        marked,
    ];
    expect(parts(document)).toEqual([10, 19, 41, false, false]);
    expect(children(document, 'c').map(parts)).toEqual([[20, 25, 25, true, false]]);
    expect(children(document, 'd').map(parts)).toEqual([[25, 28, 36, false, true]]);
    expect(events('<a><b/></a>').flatMap((event) => ('end' in event ? [event.end] : []))).toEqual([
        7, 7,
    ]);
});

test('a name starts with and holds the characters XML lists for it, and no other', () => {
    // The first and the last character of each range, and the ones beside it.
    const starts: readonly (readonly [number, number])[] = [
        [0x3a, 0x3a],
        [0x41, 0x5a],
        [0x5f, 0x5f],
        [0x61, 0x7a],
        [0xc0, 0xd6],
        [0xd8, 0xf6],
        [0xf8, 0x2ff],
        [0x370, 0x37d],
        [0x37f, 0x1fff],
        [0x200c, 0x200d],
        [0x2070, 0x218f],
        [0x2c00, 0x2fef],
        [0x3001, 0xd7ff],
        [0xf900, 0xfdcf],
        [0xfdf0, 0xfffd],
        [0x10000, 0xeffff],
    ];
    const rest: readonly (readonly [number, number])[] = [
        [0x2d, 0x2e],
        [0x30, 0x39],
        [0xb7, 0xb7],
        [0x300, 0x36f],
        [0x203f, 0x2040],
    ];
    const within = (ranges: typeof starts, point: number): boolean =>
        ranges.some(([first, last]) => first <= point && point <= last);
    const named = (name: string): boolean => {
        try {
            return root(`<${name}></${name}>`).name === name;
        } catch {
            return false;
        }
    };
    for (const [first, last] of [...starts, ...rest]) {
        for (const point of [first - 1, first, last, last + 1]) {
            // A half of a surrogate pair is no character, and what ends a name is no part of one.
            if ((point >= 0xd800 && point < 0xe000) || [0x20, 0x2f].includes(point)) {
                continue;
            }
            const character = String.fromCodePoint(point);
            const says = point.toString(16);
            expect(named(character), says).toBe(within(starts, point));
            expect(named(`a${character}`), says).toBe(within([...starts, ...rest], point));
        }
    }
});

test('XML holds every character but the controls and those that are none', () => {
    expect(holds('a\t\n\r \u{1F600}\ufffd')).toBe(true);
    for (const none of ['\u0000', 'a\u001f', '\ufffe', '\uffff']) {
        expect(holds(none)).toBe(false);
    }
});

test('a name of ten million characters is read without running out of stack', () => {
    const name = '\u4e00'.repeat(quick(10_000_000, 100_000));
    expect(new Reader(`<${name}/>`, 1).read()).toMatchObject({ start: { name } });
});
