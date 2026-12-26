// The language a text is in, and the way it runs.

import type { Attributes } from './attribute.ts';

/** The way a line runs, as `dir` and CSS's `direction` name it. */
export type Direction = 'ltr' | 'rtl';

/** Both directions. */
export const DIRECTIONS: readonly Direction[] = ['ltr', 'rtl'];

/** The language of a text, a BCP 47 tag, and the way it runs, which `locale` answers for a tag. */
export interface Writing {
    readonly language: string;
    readonly direction: Direction;
}

/**
 * The `lang` and `dir` of an element that holds a text of its own language: a screen reader picks
 * its voice by it (WCAG 2.2, 3.1.2). Of a text nobody said anything of, a name or a message, the
 * browser tells the direction by its first letter, and an empty `lang` says it is not known.
 */
export function written(writing?: Writing): Attributes {
    return { lang: writing?.language ?? '', dir: writing?.direction ?? 'auto' };
}
