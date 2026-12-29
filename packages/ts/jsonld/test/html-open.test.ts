// The elements open while a page is read, held to a walk back over them: each answer they keep is
// the one the walk finds, and a page of many tags under elements left open is read without one.
import { lower, utf8 } from '@nightworksio/lunarlight-bytes';
import { expect, test } from 'vitest';

import { type Space, folded, isBoundary, isSpecial } from '../src/html/names.ts';
import { type Open, Elements, modeOf } from '../src/html/open.ts';
import { HtmlReader } from '../src/html/tree.ts';
import { steps } from './html.ts';

/**
 * The names the elements here are opened with: some HTML treats apart, some it does not, one
 * written in two cases, and one too long to fold.
 */
const WRITTEN = [
    'p',
    'P',
    'b',
    'div',
    'address',
    'li',
    'dd',
    'ol',
    'button',
    'td',
    'tr',
    'table',
    'template',
    'html',
    'body',
    'head',
    'select',
    'colgroup',
    'mi',
    'annotation-xml',
    'foreignObject',
    'title',
    'x',
    'my-element-past-the-longest-name',
] as const;

const SPACES: readonly Space[] = ['html', 'svg', 'math'];

/** The elements open, as a walk would see them, the innermost last. */
type Walked = readonly Open[];

/** Where the innermost element `accepts` takes is open, walked back over, or -1. */
const walked = (open: Walked, accepts: (open: Open) => boolean): number =>
    open.findLastIndex(accepts);

const is = (open: Open, name: string): boolean => open.space === 'html' && open.name === name;

/** Each answer `elements` keeps, against a walk over `open`, which are the same elements. */
function agree(elements: Elements, open: Walked, step: number): void {
    const at = walked(open, (each) => each.space === 'html' && modeOf(each.name) !== undefined);
    const setter = open[at];
    expect(elements.mode(), `step ${String(step)}: the mode`).toEqual(
        setter === undefined ? undefined : [modeOf(setter.name), at],
    );
    expect(elements.html(), `step ${String(step)}: html`).toBe(
        walked(open, (each) => each.space === 'html'),
    );
    expect(elements.boundary(), `step ${String(step)}: boundary`).toBe(
        walked(open, (each) => isBoundary(each.name, each.space)),
    );
    expect(elements.special(), `step ${String(step)}: special`).toBe(
        walked(open, (each) => isSpecial(each.name, each.space)),
    );
    expect(elements.item(), `step ${String(step)}: item`).toBe(
        walked(
            open,
            (each) =>
                isSpecial(each.name, each.space) &&
                !(is(each, 'address') || is(each, 'div') || is(each, 'p')),
        ),
    );
    for (const space of SPACES) {
        for (const name of [...WRITTEN, 'Td', 'MY-ELEMENT-PAST-THE-LONGEST-NAME', 'y']) {
            expect(elements.named(space, name), `step ${String(step)}: ${space} ${name}`).toBe(
                walked(open, (each) => each.space === space && lower(each.written) === lower(name)),
            );
        }
    }
    for (const name of ['mi', 'title', 'x', 'P', 'y']) {
        // An end tag in SVG or `MathML` looks as far as the nearest HTML element.
        let found = -1;
        for (let index = open.length - 1; index >= 0; index -= 1) {
            const each = open[index];
            if (each === undefined || each.space === 'html') {
                break;
            }
            if (lower(each.written) === lower(name)) {
                found = index;
                break;
            }
        }
        expect(elements.foreign(name), `step ${String(step)}: foreign ${name}`).toBe(found);
    }
    expect(elements.anyNamed(['li', 'dd']), `step ${String(step)}: any`).toBe(
        walked(open, (each) => is(each, 'li') || is(each, 'dd')),
    );
    expect(elements.anyNamed([])).toBe(-1);
    expect(elements.length).toBe(open.length);
}

test('what the elements keep is what a walk over them finds', () => {
    const elements = new Elements();
    const open: Open[] = [];
    // A fixed sequence, from a linear congruential generator, of elements opened and closed, each
    // answer checked after each step.
    let state = 0x2545f491;
    const draw = (below: number): number => {
        state = (Math.imul(state, 1_103_515_245) + 12_345) >>> 0;
        return (state >>> 16) % below;
    };
    agree(elements, open, 0);
    let popped = 0;
    for (let step = 1; step < 3000; step += 1) {
        // Half the steps open an element, so the elements grow deep and fall back again more than
        // once.
        if (draw(2) === 0 || open.length === 0) {
            const written = WRITTEN[draw(WRITTEN.length)] ?? 'b';
            const space = SPACES[draw(SPACES.length)] ?? 'html';
            elements.push(written, folded(written, written.length), space, false);
            const last = elements.last();
            expect(last?.written).toBe(written);
            if (last !== undefined) {
                open.push(last);
            }
        } else {
            expect(elements.pop()).toBe(open.pop());
            popped += 1;
        }
        agree(elements, open, step);
    }
    expect(popped).toBeGreaterThan(1000);
    while (elements.pop() !== undefined) {
        open.pop();
    }
    agree(elements, open, 3000);
    expect(elements.pop()).toBeUndefined();
});

test('an element opened again is found until it closes, and then the one before', () => {
    const elements = new Elements();
    elements.push('p', 'p', 'html', false);
    elements.push('b', 'b', 'html', false);
    elements.push('P', 'p', 'html', false);
    expect(elements.named('html', 'p')).toBe(2);
    expect(elements.named('svg', 'p')).toBe(-1);
    elements.pop();
    expect(elements.named('html', 'P')).toBe(0);
    elements.pop();
    elements.pop();
    expect(elements.named('html', 'p')).toBe(-1);
    expect(elements.mode()).toBeUndefined();
});

test('the outermost element is found as any other', () => {
    expect(steps('<li>a<li>b')).toEqual(['<<li>', 'ta', '>@5', '<<li>', 'tb', '>@10', 'eof']);
    expect(steps('<b>a</b>')).toEqual(['<<b>', 'ta', '></b>', 'eof']);
    expect(steps('<svg><g></svg>')).toEqual(['<<svg>', '<<g>', '>@8', '></svg>', 'eof']);
});

test('tags that end nothing under elements left open cost no walk over them', () => {
    // 511 elements left open, none of which bounds a search, and then tags that each ask for an
    // element none of them is: each answer is a lookup, where a walk back over the elements open
    // for each would take tens of millions of steps.
    const times = 50_000;
    const page = '<b>'.repeat(511) + '</x><hr></p></div></h2><br>'.repeat(times);
    const reader = new HtmlReader(utf8(page), 512);
    const counted = { start: 0, end: 0, other: 0, text: 0 };
    for (;;) {
        const event = reader.next();
        if (event.kind === 'eof') {
            break;
        }
        counted[event.kind] += 1;
    }
    expect(counted).toEqual({
        start: 511 + 2 * times,
        end: 511 + 2 * times,
        other: 4 * times,
        text: 0,
    });
});
