// A block whose text holds no reference of HTML is not read as JSON to find out whether it is some:
// a page of many blocks is read as markup alone until its data is asked for.
import { expect, test, vi } from 'vitest';

const reader = vi.hoisted(() => ({ asked: 0 }));

vi.mock(import('@nightworksio/lunarlight-json'), async (original) => {
    const real = await original();
    return {
        ...real,
        parse: (...given) => {
            reader.asked += 1;
            return real.parse(...given);
        },
    };
});

const { read } = await import('../src/index.ts');

test('only a block that holds a reference is read for whether it is JSON as it is written', () => {
    const block = (text: string): string => `<script type="application/ld+json">${text}</script>`;
    const asked = (html: string): [number, string[]] => {
        reader.asked = 0;
        const { blocks } = read(html);
        return [reader.asked, blocks.map(({ text }) => text)];
    };
    expect(asked(block('{"a":"b"}'))).toEqual([0, ['{"a":"b"}']]);
    expect(asked(block('{"a":'))).toEqual([0, ['{"a":']]);
    expect(asked(block('{"a":"&amp;"}'))).toEqual([1, ['{"a":"&amp;"}']]);
    expect(asked(block('{&quot;a&quot;:1}'))).toEqual([1, ['{"a":1}']]);
});
