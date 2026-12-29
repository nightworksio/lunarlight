// A value at a path of an XML file: the cases of `vectors/config/`, by their names, and what the
// vectors leave to each language.
import { expect, test } from 'vitest';

import { dotted, get, Limits, set } from '../src/index.ts';
import { nested } from '../src/xml.ts';
import { refusal } from './refusal.ts';

test.each([
    [
        'an element',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'port'],
        '80',
    ],
    [
        'an element within',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', 'url'],
        'http://a',
    ],
    [
        'an attribute',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '@name'],
        'a',
    ],
    [
        'the first by its index',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '0', '@name'],
        'a',
    ],
    [
        'another by its index',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '1', '@name'],
        'b',
    ],
    [
        'an empty element',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '1'],
        '',
    ],
    [
        'the root by its index',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', '0', 'port'],
        '80',
    ],
    [
        'an element that holds elements is none',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server'],
        undefined,
    ],
    [
        'an index not there',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '2'],
        undefined,
    ],
    [
        'an index of an index',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '0', '0'],
        undefined,
    ],
    [
        'an index with a leading zero',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '00'],
        undefined,
    ],
    [
        'a root of another name',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['port'],
        undefined,
    ],
    [
        'an attribute not there',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', '@name'],
        undefined,
    ],
    [
        'an element not there',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '1', 'url'],
        undefined,
    ],
    [
        'an index alone',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['0'],
        undefined,
    ],
    [
        'text and cdata as they say',
        "<s:a x:b='1&#9;\t'> v<!-- c --><![CDATA[<w>]]>&amp; </s:a>",
        ['s:a'],
        ' v<w>& ',
    ],
    [
        'an attribute with its prefix',
        "<s:a x:b='1&#9;\t'> v<!-- c --><![CDATA[<w>]]>&amp; </s:a>",
        ['s:a', '@x:b'],
        '1\t ',
    ],
    [
        'a name without its prefix',
        "<s:a x:b='1&#9;\t'> v<!-- c --><![CDATA[<w>]]>&amp; </s:a>",
        ['a'],
        undefined,
    ],
    ['after a byte order mark', '\u{feff}<a>x</a>', ['a'], 'x'],
] as const)('a value is read: %s', (_, text, path, value) => {
    expect(get('xml', text, path)).toBe(value);
});

test.each([
    [
        'an element',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'port'],
        '8<1&',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>8&lt;1&amp;</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
    ],
    [
        'an attribute in its quotes',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '1', '@name'],
        'it\'s "x"',
        '<?xml version="1.0"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name=\'a\'>\n    <url>http://a</url>\n  </server>\n  <server name=\'it&apos;s "x"\'/>\n</config>\n',
    ],
    [
        'an empty element',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '1'],
        'x',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'>x</server>\n</config>\n",
    ],
    [
        'the elements on the way are added',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'user', 'name'],
        'x',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n  <user>\n    <name>x</name>\n  </user>\n</config>\n",
    ],
    [
        'an element in an empty one',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '1', 'url'],
        'x',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'>\n    <url>x</url>\n  </server>\n</config>\n",
    ],
    [
        'an attribute is added after the last',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'server', '@on'],
        'yes',
        '<?xml version="1.0"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name=\'a\' on="yes">\n    <url>http://a</url>\n  </server>\n  <server name=\'b\'/>\n</config>\n',
    ],
    [
        'an attribute of an element added',
        "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n",
        ['config', 'log', '@level'],
        'debug',
        '<?xml version="1.0"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name=\'a\'>\n    <url>http://a</url>\n  </server>\n  <server name=\'b\'/>\n  <log level="debug"/>\n</config>\n',
    ],
    ['a cdata section is written over', '<a><![CDATA[1]]></a>', ['a'], '2]]>', '<a>2]]&gt;</a>'],
    ['a line end is the file s', '<a>1</a>\r\n', ['a'], 'x\ny', '<a>x\r\ny</a>\r\n'],
    ['a return is a reference', '<a>1</a>\n', ['a'], 'x\ry', '<a>x&#13;y</a>\n'],
    ['white space in an attribute', '<a/>', ['a', '@b'], '\t\n\r', '<a b="&#9;&#10;&#13;"/>'],
    [
        'the same text stays as written',
        '<a><![CDATA[1]]><!-- c --></a>',
        ['a'],
        '1',
        '<a><![CDATA[1]]><!-- c --></a>',
    ],
    ['the same attribute stays as written', "<a b='&#49;'/>", ['a', '@b'], '1', "<a b='&#49;'/>"],
    ['nothing in an empty element', '<a />', ['a'], '', '<a />'],
    ['space before a closing slash', "<a b='1' />", ['a'], 'x', "<a b='1'>x</a>"],
    ['an attribute before space', '<a >x</a>', ['a', '@b'], '1', '<a b="1" >x</a>'],
    ['into a root alone', '<a/>', ['a', 'b'], 'v', '<a>\n  <b>v</b>\n</a>'],
    [
        'into a root after a byte order mark',
        '\u{feff}<a/>',
        ['a', 'b'],
        'v',
        '\u{feff}<a>\n  <b>v</b>\n</a>',
    ],
    ['into an element of spaces', '<a>  </a>', ['a', 'b'], 'v', '<a>\n  <b>v</b>\n</a>'],
    ['into an element of a line end', '<a>\r\n</a>', ['a', 'b'], 'v', '<a>\r\n  <b>v</b>\r\n</a>'],
    [
        'tabs as the file has them',
        '<a>\n\t<b/>\n</a>',
        ['a', 'b', 'c', 'd'],
        'v',
        '<a>\n\t<b>\n\t\t<c>\n\t\t\t<d>v</d>\n\t\t</c>\n\t</b>\n</a>',
    ],
    [
        'no indentation as the file has none',
        '<a>\n<b/>\n</a>',
        ['a', 'c'],
        'v',
        '<a>\n<b/>\n<c>v</c>\n</a>',
    ],
    [
        'on one line as the file is',
        '<a><b/></a>',
        ['a', 'c', 'd'],
        'v',
        '<a><b/><c><d>v</d></c></a>',
    ],
    [
        'before the space of an element with no line of its own',
        '<a><b> </b></a>',
        ['a', 'b', 'c'],
        'v',
        '<a><b><c>v</c> </b></a>',
    ],
    [
        'after the comment of the last',
        '<a>\n  <b/> <!-- b -->\n</a>',
        ['a', 'c'],
        'v',
        '<a>\n  <b/> <!-- b -->\n  <c>v</c>\n</a>',
    ],
    [
        'after a comment alone',
        '<a><!-- c --></a>',
        ['a', 'b'],
        'v',
        '<a><!-- c -->\n  <b>v</b>\n</a>',
    ],
    [
        'a name past ascii',
        '<a><b/></a>',
        ['a', '\u{e9}\u{10000}'],
        'v',
        '<a><b/><\u{e9}\u{10000}>v</\u{e9}\u{10000}></a>',
    ],
] as const)('a value is written: %s', (_, text, path, value, written) => {
    expect(set('xml', text, path, value)).toBe(written);
});

test.each([
    [
        'a document type',
        '<!DOCTYPE a>\n<a/>',
        ['a'],
        undefined,
        'xml_doctype',
        [0, 1, 1],
        false,
        undefined,
    ],
    [
        'an entity',
        '<a>\n\u{e9}&e;</a>',
        ['a'],
        undefined,
        'xml_entity',
        [6, 2, 2],
        false,
        undefined,
    ],
    ['no element', '<!-- c -->\n', ['a'], undefined, 'xml_no_root', [11, 2, 1], false, undefined],
    ['a second root', '\u{feff}<a/>\n<b/>', ['a'], undefined, 'xml', [8, 2, 1], false, undefined],
    [
        'past the bytes',
        '<a>1</a>',
        ['a'],
        undefined,
        'too_large',
        [7, 1, 8],
        false,
        new Limits().bytes(7),
    ],
    [
        'an attribute alone',
        '<a/>',
        ['@a'],
        undefined,
        'path',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'an attribute with no name',
        '<a/>',
        ['a', '@'],
        undefined,
        'path',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'an attribute on the way',
        '<a/>',
        ['a', '@b', 'c'],
        undefined,
        'path',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'an empty step',
        '<a/>',
        ['a', ''],
        undefined,
        'path',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    ['no steps', '<a/>', [], undefined, 'path', [undefined, undefined, undefined], true, undefined],
    [
        'an element that holds elements',
        '\n<a><b/></a>',
        ['a'],
        'v',
        'not_scalar',
        [1, 2, 1],
        true,
        undefined,
    ],
    [
        'an element that holds a comment',
        '<a>1<!-- c --></a>',
        ['a'],
        'v',
        'not_scalar',
        [0, 1, 1],
        true,
        undefined,
    ],
    [
        'an element that holds an instruction',
        '<a>1<?p?></a>',
        ['a'],
        'v',
        'not_scalar',
        [0, 1, 1],
        true,
        undefined,
    ],
    [
        'a root of another name',
        '<!-- \u{e9} -->\n<a/>',
        ['b'],
        'v',
        'no_path',
        [12, 2, 1],
        true,
        undefined,
    ],
    [
        'an index not there',
        '<a><b/></a>',
        ['a', 'b', '1'],
        'v',
        'no_path',
        [3, 1, 4],
        true,
        undefined,
    ],
    [
        'an index of what is added',
        '<a><b/></a>',
        ['a', 'b', 'c', '0'],
        'v',
        'no_path',
        [3, 1, 4],
        true,
        undefined,
    ],
    [
        'an element beside words',
        '<a><b>x</b></a>',
        ['a', 'b', 'c'],
        'v',
        'mismatch',
        [3, 1, 4],
        true,
        undefined,
    ],
    [
        'a step with a space',
        '<a/>',
        ['a', 'b c'],
        'v',
        'key',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'a step that closes its tag',
        '<a/>',
        ['a', 'b><c/><b'],
        'v',
        'key',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'a step that starts with a dash',
        '<a/>',
        ['a', '-b'],
        'v',
        'key',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'a step that holds a sign no name has',
        '<a/>',
        ['a', '\u{d7}'],
        'v',
        'key',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'an attribute that ends its value',
        '<a/>',
        ['a', "@b='1' c"],
        'v',
        'key',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
    [
        'a value xml cannot hold',
        '<a/>',
        ['a'],
        'x\u0001',
        'xml_unwritable',
        [undefined, undefined, undefined],
        true,
        undefined,
    ],
] as const)(
    'a refusal says why and where: %s',
    (_, text, path, value, kind, place, named, limits) => {
        const error = refusal(() =>
            value === undefined
                ? get('xml', text, path, limits)
                : set('xml', text, path, value, limits),
        );
        expect([error.kind, error.at, error.line, error.column]).toEqual([kind, ...place]);
        expect(error.path).toEqual(named ? path : undefined);
    },
);

test('a refusal says what it means', () => {
    for (const [text, kind, says] of [
        ['<!DOCTYPE a><a/>', 'xml_doctype', 'a document type is not read'],
        ['<a>&e;</a>', 'xml_entity', 'an entity is not one of the five XML defines'],
        ['', 'xml_no_root', 'the file has no element'],
        ['<a>', 'xml', 'the file is not XML'],
    ] as const) {
        const error = refusal(() => get('xml', text, ['a']));
        expect([error.reason, error.kind]).toEqual(['xml', kind]);
        expect(error.message.endsWith(`: ${says}`)).toBe(true);
        expect(refusal(() => set('xml', text, ['a'], 'x')).kind).toBe(kind);
    }
    // Elements nested past the depth are a bound, as in every format.
    const deep = refusal(() => get('xml', '<a>'.repeat(129), ['a']));
    expect([deep.reason, deep.kind, deep.limit, deep.at, deep.isBound()]).toEqual([
        'too_deep',
        'too_deep',
        128,
        384,
        true,
    ]);
    expect(deep.message).toBe('line 1, column 385: the file is nested more than 128 levels deep');
    expect(refusal(() => set('xml', '<a/>', ['a'], '\u0001')).isBound()).toBe(false);
    const unwritable = refusal(() => set('xml', '<a/>', ['a'], '\u0001'));
    expect([unwritable.reason, unwritable.message]).toEqual([
        'xml',
        'the value holds a character XML cannot hold',
    ]);
    for (const path of ['a.@b', 'a.c', 'a.c.@d']) {
        const error = refusal(() => set('xml', '<a/>', dotted(path), 'x\u0001'));
        expect([error.kind, error.path]).toEqual(['xml_unwritable', dotted(path)]);
    }
    const held = refusal(() => set('xml', '<a><b/></a>', ['a'], 'x'));
    expect([held.reason, held.message]).toEqual([
        'not_scalar',
        'line 1, column 1: the path names what is no single value',
    ]);
});

test('a file is held to the limits as it is read and as it is written', () => {
    const limits = new Limits().bytes(9);
    const kind = (path: string, within: Limits): string =>
        refusal(() => set('xml', '<a>1</a>', dotted(path), '12', within)).kind;
    expect(set('xml', '<a>1</a>', ['a'], '12', limits)).toBe('<a>12</a>');
    expect(kind('a', limits.bytes(8))).toBe('too_large');
    expect(kind('a', limits.bytes(7))).toBe('too_large');
    const added = (lines: number): string =>
        set('xml', '<a/>', ['a', 'b'], '1', new Limits().lines(lines));
    expect(added(3)).toBe('<a>\n  <b>1</b>\n</a>');
    expect(refusal(() => added(2)).kind).toBe('too_many_lines');
    // Elements as deep as they are read, and one deeper.
    const deep = (names: number): string =>
        set('xml', '<a><b/></a>', ['a', ...Array.from({ length: names }, () => 'c')], '1');
    expect(deep(127)).toContain('<c>1</c>');
    expect(refusal(() => deep(128)).kind).toBe('too_deep');
});

test('a path far past the depth is refused before its elements are built', () => {
    const path = Array.from({ length: 100_000 }, () => 'a');
    const refused = refusal(() => set('xml', '<a/>', path, '1'));
    expect([refused.kind, refused.at, refused.path?.length]).toEqual([
        'too_deep',
        undefined,
        100_000,
    ]);
    // An index names an element beside another, so it is no level deeper.
    const indexed = ['a', '0', ...Array.from({ length: 127 }, () => 'a')];
    expect(set('xml', '<a/>', indexed, '1')).toContain('<a>1</a>');
});

test('elements added under a wide indentation stop at the bytes', () => {
    // The file indents by half its bytes, so each element added is indented as wide as the file,
    // and wider: what is written stops once it passes the bytes, and is refused for them at the
    // byte the whole would be.
    const text = `<r>\n${' '.repeat(500_000)}<a/>\n</r>\n`;
    const path = ['r', ...Array.from({ length: 60 }, (_, name) => `e${name}`)];
    const refused = refusal(() => set('xml', text, path, '1'));
    const limit = new Limits().mostBytes();
    // The file's first two lines, and the first element's, end before that byte, and the second
    // element's indentation holds it.
    expect([refused.kind, refused.at, refused.line]).toEqual(['too_large', limit, 4]);
});

test('a byte order mark is one at the start alone', () => {
    expect(get('xml', '\ufeff<a>\ufeffx</a>', ['a'])).toBe('\ufeffx');
    expect(get('xml', '<a>\ufeffx</a>', ['a'])).toBe('\ufeffx');
});

test('a value is escaped for its place alone', () => {
    const value = `&<>"']]>\t\n`;
    expect(set('xml', '<a/>', ['a'], value)).toBe(`<a>&amp;&lt;>"']]&gt;\t\n</a>`);
    expect(set('xml', '<a b=""/>', ['a', '@b'], value)).toBe(
        `<a b="&amp;&lt;>&quot;']]>&#9;&#10;"/>`,
    );
    expect(set('xml', "<a b=''/>", ['a', '@b'], value)).toBe(
        `<a b='&amp;&lt;>"&apos;]]>&#9;&#10;'/>`,
    );
    // An attribute the file does not have yet is written between double quotes.
    expect(set('xml', '<a/>', ['a', '@b'], value)).toBe(`<a b="&amp;&lt;>&quot;']]>&#9;&#10;"/>`);
    expect(set('xml', '<a></a>', ['a', 'c', '@b'], value)).toBe(
        `<a>\n  <c b="&amp;&lt;>&quot;']]>&#9;&#10;"/>\n</a>`,
    );
    // Half a surrogate pair is the U+FFFD that UTF-8 holds in its place.
    expect(set('xml', '<a/>', ['a'], '\ud800')).toBe('<a>\ufffd</a>');
    expect(set('xml', '<a>\ufffd<!-- c --></a>', ['a'], '\ud800')).toBe('<a>\ufffd<!-- c --></a>');
});

test('an element stands on a line of its own after white space alone', () => {
    for (const [text, path, written] of [
        // After a comment, or after another element, it has none.
        ['<a><!-- c --> <b/></a>', 'a.c', '<a><!-- c --> <b/><c>v</c></a>'],
        ['<a>\n  <!-- c --><b/>\n</a>', 'a.c', '<a>\n  <!-- c --><b/><c>v</c>\n</a>'],
        ['<a>\n <b/>\n <c></c></a>', 'a.c.d', '<a>\n <b/>\n <c>\n  <d>v</d>\n </c></a>'],
        // One with no indentation of its own is a level above what it holds.
        ['<a>\n<b/>\n</a>', 'a.b.c', '<a>\n<b>\n  <c>v</c>\n</b>\n</a>'],
        // A lone return ends a line of it, and what is added ends as the file's first line does.
        ['<a>\r <b/>\r</a>', 'a.c', '<a>\r <b/>\n <c>v</c>\r</a>'],
        ['<a>\r</a>', 'a.b', '<a>\n  <b>v</b>\r</a>'],
        ['<a>\t \n</a>', 'a.b', '<a>\n  <b>v</b>\t \n</a>'],
        // The last of several, whatever its name.
        ['<a>\n <b/>\n <c/><d/>\n</a>', 'a.b.e', '<a>\n <b>\n  <e>v</e>\n </b>\n <c/><d/>\n</a>'],
        ['<a>\n <b/>\n <c/><d/>\n</a>', 'a.e', '<a>\n <b/>\n <c/><d/><e>v</e>\n</a>'],
        // Where the first element has no line, a level is two spaces.
        ['<a><b/>\n\t<c/>\n</a>', 'a.c.d', '<a><b/>\n\t<c>\n\t  <d>v</d>\n\t</c>\n</a>'],
    ] as const) {
        expect(set('xml', text, dotted(path), 'v'), text).toBe(written);
    }
});

test('elements added are written only until they pass the bytes', () => {
    // An element is opened while what is written is no longer than the bytes, as long as them
    // included.
    const written = (most: number): string => nested(['b', 'c'], '<d>1</d>', ['\n  ', '  '], most);
    expect(written(2)).toBe('\n  <d>1</d>');
    expect(written(3)).toBe('\n  <b>\n    <d>1</d>\n  </b>');
    expect(written(11)).toBe('\n  <b>\n    <c>\n      <d>1</d>\n    </c>\n  </b>');
});
