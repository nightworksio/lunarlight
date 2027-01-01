// What a parser holds of a line that is not whole yet, while its caller reads on into the same
// memory.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { type Event, Parser } from '../src/index.ts';

test('the start of a line is kept when the chunk it came in is filled again', () => {
    for (const chunk of [utf8('data: he'), Buffer.from('data: he')]) {
        const parser = new Parser();
        const events: Event[] = [];
        parser.feed(chunk, events);
        chunk.fill(0x78);
        parser.feed(new Uint8Array(), events);
        parser.feed(utf8('llo\n\n'), events);
        expect(events.map(({ data }) => data)).toEqual(['hello']);
    }
});

test('a line ends at the first of either of its ends, and at no other byte', () => {
    for (const end of ['\n', '\r', '\r\n']) {
        const parser = new Parser();
        const events: Event[] = [];
        parser.feed(utf8(`data: a\u000bb${end}data: c${end}${end}data: d`), events);
        expect(events.map(({ data }) => data)).toEqual(['a\u000bb\nc']);
    }
});
