// A page that starts with an element a browser would put an `html` around: each rule about what is
// open holds for the outermost element as for any other.
import { expect, test } from 'vitest';

import { steps } from './html.ts';

test('the end tag of any heading closes any other', () => {
    const headings = ['h1', 'h2', 'h3', 'h4', 'h5', 'h6'];
    for (const [at, open] of headings.entries()) {
        const other = headings[(at + 1) % headings.length] ?? '';
        expect(steps(`<${open}>a</${other}>b`)).toEqual([
            `<<${open}>`,
            'ta',
            `></${other}>`,
            'tb',
            'eof',
        ]);
    }
});

test('a second body is none where the first is outermost', () => {
    expect(steps('<body><body>a')).toEqual(['<<body>', '-<body>', 'ta', '>@13', 'eof']);
});

test('a form stands in a form within a template, and nowhere else', () => {
    expect(steps('<form><form>a')).toEqual(['<<form>', '-<form>', 'ta', '>@13', 'eof']);
    expect(steps('<template><form><form>a').slice(0, 3)).toEqual([
        '<<template>',
        '<<form>',
        '<<form>',
    ]);
});
