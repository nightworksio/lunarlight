import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';

import { Content, Contents, Prompted, ToolResult } from '../src/index.ts';
import { roleOf } from '../src/content.ts';

test('each block is written as the protocol writes it', () => {
    expect(Content.text('a "b"').value().compact()).toBe(
        String.raw`{"type":"text","text":"a \"b\""}`,
    );
    expect(Content.image(utf8('foo'), 'image/png').value().compact()).toBe(
        '{"type":"image","data":"Zm9v","mimeType":"image/png"}',
    );
    expect(Content.audio(utf8('fo'), 'audio/wav').value().compact()).toBe(
        '{"type":"audio","data":"Zm8=","mimeType":"audio/wav"}',
    );
    expect(Content.link('file:///a', 'a', 'text/plain').value().compact()).toBe(
        '{"type":"resource_link","uri":"file:///a","name":"a","mimeType":"text/plain"}',
    );
    expect(Content.link('file:///a', 'a').value().compact()).toBe(
        '{"type":"resource_link","uri":"file:///a","name":"a"}',
    );
    const embedded = Content.embedded(Contents.text('file:///a', 'text/plain', 'hi'));
    expect(embedded.value().compact()).toBe(
        '{"type":"resource","resource":{"uri":"file:///a","mimeType":"text/plain","text":"hi"}}',
    );
    expect(Contents.blob('file:///b', undefined, utf8('foo')).value().compact()).toBe(
        '{"uri":"file:///b","blob":"Zm9v"}',
    );
    expect(Contents.text('file:///c', undefined, '').value().compact()).toBe(
        '{"uri":"file:///c","text":""}',
    );
});

test('a link has a form from June 2025 on and every other block always', () => {
    const link = Content.link('file:///a', 'a');
    expect(link.fits('2025-03-26')).toBe(false);
    expect(link.fits('2025-06-18')).toBe(true);
    expect(link.fits('2025-11-25')).toBe(true);
    for (const block of [
        Content.text('a'),
        Content.image(utf8('a'), 'image/png'),
        Content.audio(utf8('a'), 'audio/wav'),
        Content.embedded(Contents.text('a', undefined, 'a')),
    ]) {
        expect(block.fits('2025-03-26')).toBe(true);
        expect(block.fits('2025-11-25')).toBe(true);
    }
});

test('nothing prints what it holds', () => {
    const secret = 'hunter2-hunter2';
    const held = [
        Content.text(secret),
        Content.image(utf8(secret), secret),
        Content.link(secret, secret, secret),
        Content.embedded(Contents.text(secret, secret, secret)),
        Contents.text(secret, secret, secret),
        Contents.blob(secret, secret, utf8(secret)),
        new ToolResult([Content.text(secret)]).structured(secret),
        new Prompted().description(secret).user(Content.text(secret)),
    ];
    for (const one of held) {
        const shown = `${inspect(one)} ${JSON.stringify(one)} ${inspect({ one }, { depth: 9 })}`;
        expect(shown).not.toContain('hunter2');
        expect(shown).not.toContain(base64(utf8(secret)));
    }
});

test('each shows its kind and how long it is', () => {
    expect(JSON.stringify(Content.text('abé'))).toBe('{"kind":"text","bytes":4}');
    expect(JSON.stringify(Content.image(utf8('foo'), 'image/png'))).toBe(
        '{"kind":"image","bytes":4}',
    );
    expect(JSON.stringify(Content.audio(utf8('fo'), 'audio/wav'))).toBe(
        '{"kind":"audio","bytes":4}',
    );
    expect(JSON.stringify(Content.link('file:///é', 'a'))).toBe(
        '{"kind":"resource_link","bytes":10}',
    );
    expect(JSON.stringify(Content.embedded(Contents.text('u', undefined, 'héllo')))).toBe(
        '{"kind":"resource","bytes":6}',
    );
    expect(JSON.stringify(Contents.blob('u', undefined, utf8('foo')))).toBe(
        '{"blob":true,"bytes":4}',
    );
    expect(JSON.stringify(Contents.text('u', undefined, 'foo'))).toBe('{"blob":false,"bytes":3}');
    expect(inspect(Content.text('abc'))).toBe("Content { kind: 'text', bytes: 3 }");
    expect(inspect(Contents.blob('u', undefined, utf8('foo')))).toBe(
        'Contents { blob: true, bytes: 4 }',
    );
    expect(JSON.stringify(new ToolResult([]).structured('{é}').failed())).toBe(
        '{"content":[],"structuredBytes":4,"failed":true}',
    );
    expect(JSON.stringify(new ToolResult([Content.text('a')]))).toBe(
        '{"content":[{"kind":"text","bytes":1}],"failed":false}',
    );
    const shown = inspect(new ToolResult([Content.text('a')]));
    expect(shown.startsWith('ToolResult {')).toBe(true);
    expect(shown).toContain("Content { kind: 'text', bytes: 1 }");
    const prompted = new Prompted().user(Content.text('u')).assistant(Content.text('as'));
    expect(JSON.stringify(prompted)).toBe(
        '{"described":false,"messages":[{"role":"user","content":{"kind":"text","bytes":1}},' +
            '{"role":"assistant","content":{"kind":"text","bytes":2}}]}',
    );
    expect(JSON.stringify(prompted.description('d'))).toContain('"described":true');
    expect(inspect(new Prompted())).toBe('Prompted { described: false, messages: [] }');
});

test('a result and a prompt keep what they were given', () => {
    const content = [Content.text('a')];
    const result = new ToolResult(content);
    content.push(Content.text('b'));
    expect(result.parts().content).toHaveLength(1);
    expect(result.parts().structured).toBeUndefined();
    expect(result.parts().failed).toBe(false);
    const structured = result.structured('{"a": 1}');
    expect(structured.parts()).toEqual({
        content: result.parts().content,
        structured: '{"a": 1}',
        failed: false,
    });
    expect(structured.failed().parts().structured).toBe('{"a": 1}');
    expect(structured.failed().parts().failed).toBe(true);
    expect(result.failed().structured('{}').parts().failed).toBe(true);
    expect(result.failed().structured('{}').parts().content).toHaveLength(1);
    expect(result.parts().failed).toBe(false);

    const [user, assistant] = [Content.text('u'), Content.text('a')];
    const prompted = new Prompted().description('A review.').user(user).assistant(assistant);
    expect(prompted.parts()).toEqual({
        description: 'A review.',
        messages: [
            [false, user],
            [true, assistant],
        ],
    });
    expect(new Prompted().user(user).description('late').parts().messages).toHaveLength(1);
    expect(new Prompted().parts()).toEqual({ description: undefined, messages: [] });
    expect([roleOf(false), roleOf(true)]).toEqual(['user', 'assistant']);
});
