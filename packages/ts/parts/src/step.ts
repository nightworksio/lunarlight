// The keys that walk through a part, and the step each is.

import type { Direction } from './writing.ts';

/** A key a part of a page answers, as `KeyboardEvent.key` names it. */
export type Key =
    | 'ArrowUp'
    | 'ArrowDown'
    | 'ArrowLeft'
    | 'ArrowRight'
    | 'Home'
    | 'End'
    | 'PageUp'
    | 'PageDown'
    | 'Enter'
    | ' ';

/** Every key. */
export const KEYS: readonly Key[] = [
    'ArrowUp',
    'ArrowDown',
    'ArrowLeft',
    'ArrowRight',
    'Home',
    'End',
    'PageUp',
    'PageDown',
    'Enter',
    ' ',
];

/** The line a part's elements are on: one below the other, or side by side. */
export type Axis = 'vertical' | 'horizontal';

/** Both lines. */
export const AXES: readonly Axis[] = ['vertical', 'horizontal'];

/** A step through a part. A page is as much as is in view. */
export type Step = 'previous' | 'next' | 'first' | 'last' | 'page_back' | 'page_on';

/** Every step. */
export const STEPS: readonly Step[] = ['previous', 'next', 'first', 'last', 'page_back', 'page_on'];

const EITHER: Partial<Readonly<Record<Key, Step>>> = {
    Home: 'first',
    End: 'last',
    PageUp: 'page_back',
    PageDown: 'page_on',
};

const ARROWS: Readonly<Record<'vertical' | Direction, Partial<Readonly<Record<Key, Step>>>>> = {
    vertical: { ArrowUp: 'previous', ArrowDown: 'next' },
    ltr: { ArrowLeft: 'previous', ArrowRight: 'next' },
    rtl: { ArrowLeft: 'next', ArrowRight: 'previous' },
};

/**
 * The step `key` is along `axis`, in a part shown in `direction`, where it is one. In a line that
 * runs from right to left the next is on the left, so the arrow to the left goes to it.
 */
export function stepOf(key: Key, axis: Axis, direction: Direction): Step | undefined {
    const arrows = ARROWS[axis === 'vertical' ? axis : direction];
    return arrows[key] ?? EITHER[key];
}
