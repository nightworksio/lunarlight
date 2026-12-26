import { describe, expect, test } from 'vitest';

import { BrowserError, cdp, read } from '../src/index.ts';

/** The kind and the offset `call` throws. */
function refused(call: () => unknown): unknown {
    try {
        return call();
    } catch (error) {
        return error instanceof BrowserError ? [error.kind, error.offset] : error;
    }
}

describe('a page tried as by a person', () => {
    const stroke = (written: string): unknown => {
        const read = cdp.keystroke(written);
        return read && [read.key, read.code, read.number, read.text, read.held];
    };

    test('a key is read with what it writes', () => {
        expect(['Tab', 'Enter', 'Space', 'j', 'J', '7', '?', 'é'].map(stroke)).toEqual([
            ['Tab', 'Tab', 9, undefined, 0],
            ['Enter', 'Enter', 13, '\r', 0],
            [' ', 'Space', 32, ' ', 0],
            ['j', 'KeyJ', 74, 'j', 0],
            ['J', 'KeyJ', 74, 'J', 0],
            ['7', 'Digit7', 55, '7', 0],
            ['?', '', 0, '?', 0],
            ['é', '', 0, 'é', 0],
        ]);
        const held = ['Shift+j', 'Shift+Tab', 'Control+s', 'Alt+Enter', 'Meta+Shift+s'];
        expect(held.map(stroke)).toEqual([
            ['J', 'KeyJ', 74, 'J', 8],
            ['Tab', 'Tab', 9, undefined, 8],
            ['s', 'KeyS', 83, undefined, 2],
            ['Enter', 'Enter', 13, undefined, 1],
            ['S', 'KeyS', 83, undefined, 12],
        ]);
        expect([stroke('Shift+Shift+a'), stroke('Shift+é')]).toEqual([
            ['A', 'KeyA', 65, 'A', 8],
            ['é', '', 0, 'é', 8],
        ]);
        const none = ['', '+', 'Shift+', '+a', 'Hyper+a', 'ab', 'tab', '\n'];
        expect(none.filter((written) => stroke(written) !== undefined)).toEqual([]);
    });

    test('a key goes down and comes up', () => {
        const pressed = (written: string): readonly string[] => {
            const read = cdp.keystroke(written);
            return read === undefined ? [] : cdp.press(4, 'S1', read);
        };
        const key = '"modifiers":8,"key":"A","code":"KeyA","windowsVirtualKeyCode":65';
        const method = '"method":"Input.dispatchKeyEvent"';
        expect(pressed('Shift+a')).toEqual([
            `{"id":4,${method},"params":{"type":"keyDown",${key},"text":"A"},"sessionId":"S1"}`,
            `{"id":5,${method},"params":{"type":"keyUp",${key}},"sessionId":"S1"}`,
        ]);
        const tab = '"modifiers":0,"key":"Tab","code":"Tab","windowsVirtualKeyCode":9';
        expect(pressed('Tab')[0]).toBe(
            `{"id":4,${method},"params":{"type":"rawKeyDown",${tab}},"sessionId":"S1"}`,
        );
    });

    test('a text is composed with its caret at its end and then written', () => {
        expect(cdp.compose(1, undefined, 'に😀')).toBe(
            '{"id":1,"method":"Input.imeSetComposition","params":' +
                '{"text":"に😀","selectionStart":3,"selectionEnd":3}}',
        );
        expect(cdp.insert(2, 'S1', '日本')).toBe(
            '{"id":2,"method":"Input.insertText","params":{"text":"日本"},"sessionId":"S1"}',
        );
    });

    test('an element is read with its name and its states', () => {
        expect(cdp.tree(9, 'S1')).toBe(
            '{"id":9,"method":"Accessibility.getFullAXTree","params":{},"sessionId":"S1"}',
        );
        const properties = [
            { name: 'focusable', value: { value: true } },
            { name: 'required', value: { value: false } },
            { name: 'focusable', value: { value: 'again' } },
            { name: 'valuemax', value: { value: 72 } },
            { name: 'labelledby', value: { relatedNodes: [] } },
            { value: { value: 'nameless' } },
            { name: 'orientation', value: { value: 'vertical' } },
        ];
        const slider = {
            ignored: false,
            role: { value: 'slider' },
            name: { value: 'Size' },
            description: { value: 'In points' },
            value: { value: 12.5 },
            properties,
        };
        const nodes = [{ ignored: true }, slider, { ignored: false }];
        const empty = { role: '', name: '', description: '', value: '', states: new Map() };
        expect(cdp.exposed(read(JSON.stringify({ nodes })))).toEqual([
            {
                role: 'slider',
                name: 'Size',
                description: 'In points',
                value: '12.5',
                states: new Map([
                    ['focusable', 'true'],
                    ['required', 'false'],
                    ['valuemax', '72'],
                    ['orientation', 'vertical'],
                ]),
            },
            empty,
        ]);
    });

    test('a tree that is none is refused where it is wrong', () => {
        const exposed = (result: string) => (): unknown => cdp.exposed(read(result));
        expect(refused(exposed('{}'))).toEqual(['malformed', 0]);
        expect(refused(exposed('{"nodes":{}}'))).toEqual(['malformed', 0]);
        expect(refused(exposed('{"nodes":[7]}'))).toEqual(['malformed', 10]);
        expect(refused(exposed('{"nodes":[{"ignored":0}]}'))).toEqual(['malformed', 10]);
        expect(exposed('{"nodes":[]}')()).toEqual([]);
    });
});
