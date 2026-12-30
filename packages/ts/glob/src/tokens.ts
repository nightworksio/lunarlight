// The steps a glob is read into, which a path is walked through a character at a time.

import { isWhite } from '@nightworksio/lunarlight-shared';

import { Class, SLASH } from './class.ts';

/**
 * What a step of a glob takes: `char` the character itself; `one` any one character but `/`, or
 * any at all over a name; `star` any run of characters without `/`, none included, or any run at
 * all over a name; `skip` nothing, or a leap past the tokens before the place it names, as a `**`
 * segment before more of the glob is this leap, then a `rest` and a `/`: no segment at all, or any
 * run of them, each with the `/` after it; `rest` anything at all, `/` included: `**` as the last
 * segment, and the segments of a `**` before more; `class` any one character, but `/` over paths,
 * that its class takes; `slot` a run of characters, as a `star` takes it, named; and `word` the
 * whole run of one or more characters up to white space, a `/` over paths, or the end, named.
 */
export type Step = 'char' | 'one' | 'star' | 'skip' | 'rest' | 'class' | 'slot' | 'word';

/**
 * One step of a glob. Every token has every field, those its step does not read left at nothing,
 * so that a walk over thousands of them reads each the same way.
 */
export interface Token {
    readonly kind: Step;
    /** Of a `char`, the character. */
    readonly character: string;
    /** Of a `skip`, the place it leaps to. */
    readonly past: number;
    /** Of a `class`, the class; of every other step, one that takes nothing. */
    readonly class: Class;
    /** Of a `slot` or a `word`, its name. */
    readonly name: string;
}

/** The class of a token that is no class, which takes nothing. */
const NONE = new Class(false, []);

/** A token of `kind`, with what it holds beside its kind. */
export function token(
    kind: Step,
    held: {
        readonly character?: string;
        readonly past?: number;
        readonly class?: Class;
        readonly name?: string;
    } = {},
): Token {
    return {
        kind,
        character: held.character ?? '',
        past: held.past ?? 0,
        class: held.class ?? NONE,
        name: held.name ?? '',
    };
}

/** What a glob is read into, which matching it and capturing with it walk. */
export interface Read {
    readonly tokens: readonly Token[];
    /** Whether it is read over segments, so that no wildcard takes a `/`. */
    readonly segments: boolean;
    /** Whether it matches no path that leaves its root. */
    readonly confined: boolean;
    /** The most bytes of a path a slot takes. */
    readonly slot: number;
}

/**
 * Whether `token` stays to take a run: a star, a rest and a slot, which may take nothing, and a
 * word, which to an overlap is a star.
 */
export function isRun(token: Token | undefined): boolean {
    return (
        token?.kind === 'star' ||
        token?.kind === 'rest' ||
        token?.kind === 'slot' ||
        token?.kind === 'word'
    );
}

/** Whether a word takes `character`: anything but white space, and over paths, but a `/`. */
export function inWord(character: string, segments: boolean): boolean {
    return !isWhite(character) && !(segments && character === SLASH);
}
