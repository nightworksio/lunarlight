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

/**
 * A key as it was pressed: alone, by its name, or with Shift, by which a person chooses the rows they
 * walk over. No part answers one with another modifier, which is a shortcut's or the browser's.
 */
export type Pressed = Key | { readonly key: Key; readonly shift: boolean };

/** `pressed` as its key, and whether Shift was held. @internal */
export function held(pressed: Pressed): { readonly key: Key; readonly shift: boolean } {
    return typeof pressed === 'string' ? { key: pressed, shift: false } : pressed;
}

/** The line a part's elements are on: one below the other, or side by side. */
export type Axis = 'vertical' | 'horizontal';

/** Both lines. */
export const AXES: readonly Axis[] = ['vertical', 'horizontal'];

/** A step through a part. A page is as much as is in view. */
export type Step = 'previous' | 'next' | 'first' | 'last' | 'page_back' | 'page_on';

/** Every step. */
export const STEPS: readonly Step[] = ['previous', 'next', 'first', 'last', 'page_back', 'page_on'];

/** An end of a list: before its first row, or after its last. */
export type Edge = 'start' | 'end';

/** Both ends. */
export const EDGES: readonly Edge[] = ['start', 'end'];

const TOWARDS: Readonly<Record<Step, Edge>> = {
    previous: 'start',
    next: 'end',
    first: 'start',
    last: 'end',
    page_back: 'start',
    page_on: 'end',
};

/** The end `step` goes towards. */
export function towards(step: Step): Edge {
    return TOWARDS[step];
}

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
