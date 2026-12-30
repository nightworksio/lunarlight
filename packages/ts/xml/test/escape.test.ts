// Text and values written for HTML, each method of an escape told apart from the others. The
// vectors of `vectors/xml/html` hold the escape to the Rust crate's; these hold each choice.
import { expect, test } from 'vitest';

import { CONTROLS, HtmlEscape } from '../src/index.ts';

test('a value escapes all five, and text only what ends it', () => {
    const escape = new HtmlEscape();
    expect(escape.escape(`a&b<c>d"e'f`)).toBe('a&amp;b&lt;c&gt;d&quot;e&#39;f');
    expect(escape.text(`a&b<c>d"e'f`)).toBe(`a&amp;b&lt;c>d"e'f`);
    expect(escape.quotes(false).escape(`<"'>`)).toBe(`&lt;"'&gt;`);
    expect(escape.quotes(false).quotes(true).escape(`"'`)).toBe('&quot;&#39;');
    expect(escape.escape('&amp;\t\n\r\u00e9\u{1f600}')).toBe('&amp;amp;\t\n\r\u00e9\u{1f600}');
});

test('a control character is kept or dropped, but for the space HTML reads as itself', () => {
    const controls = '\u0000\u0001\u0008\u000b\u000e\u001f\u007f\u0080\u009f';
    const space = '\t\n\u000c\r';
    const escape = new HtmlEscape();
    expect(CONTROLS).toEqual(['kept', 'dropped']);
    expect(escape.escape(`${controls}${space}`)).toBe(`${controls}${space}`);
    const dropped = escape.controls('dropped');
    expect(dropped.escape(`a${controls}${space}<`)).toBe(`a${space}&lt;`);
    expect(dropped.text(`a${controls}"b`)).toBe('a"b');
    expect(dropped.quotes(false).escape(`${controls}'`)).toBe("'");
    expect(dropped.controls('kept').escape('\u0000')).toBe('\u0000');
    expect(escape.quotes(false).controls('dropped').escape(`\u0000'`)).toBe("'");
    expect(dropped.escape(' \u00a0\u00a1~')).toBe(' \u00a0\u00a1~');
});
