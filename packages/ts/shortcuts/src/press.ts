// A press of a key, as a browser tells of one.

import { CHOOSING, type Input } from './field.ts';
import type { Platform } from './platform.ts';
import { MODIFIERS, type Modifier, type Stroke, isSymbol, same, settled } from './stroke.ts';

/** What `KeyboardEvent.key` is while an input method has the key. @internal */
export const COMPOSING = 'Process';
/**
 * What `KeyboardEvent.keyCode` is for such a key, in browsers that send a press just before a
 * composition is said to begin, or just after it is said to end. @internal
 */
export const COMPOSING_CODE = 229;

/** The keys that only change what another writes, whose own press is never a stroke. @internal */
export const HELD: readonly string[] = [
    'Alt',
    'AltGraph',
    'CapsLock',
    'Control',
    'Fn',
    'FnLock',
    'Meta',
    'NumLock',
    'ScrollLock',
    'Shift',
];

/** One press of a key: what a `KeyboardEvent` holds that a shortcut is matched by. */
export interface Press {
    /** What the key writes or is named: the event's `key`. */
    readonly key: string;
    /** Where the key is: the event's `code`. */
    readonly code: string;
    /** The modifiers held: the event's `ctrlKey`, `altKey`, `shiftKey` and `metaKey`. */
    readonly held?: readonly Modifier[];
    /**
     * Whether `AltGr` is down, as `getModifierState('AltGraph')` answers. It says nothing on an Apple
     * keyboard, which has none: Firefox answers so for Option there.
     */
    readonly altGraph?: boolean;
    /** What it was pressed in, as `inputOf` says of the element, where that takes what is typed. */
    readonly typing?: Input | undefined;
    /** Whether the key was down already: the event's `repeat`. */
    readonly repeated?: boolean;
    /** Whether an input method has the key: the event's `isComposing`. */
    readonly composing?: boolean;
    /** The event's `keyCode`, which some browsers set to 229 alone for such a key. */
    readonly keyCode?: number;
}

/** Whether an input method has `press`. @internal */
export function isComposing(press: Press): boolean {
    return press.composing === true || press.keyCode === COMPOSING_CODE || press.key === COMPOSING;
}

/** Whether `press` is a `<select>`'s own, whatever is held with it. @internal */
export function isChoosing(press: Press): boolean {
    return press.typing === 'select' && CHOOSING.includes(press.key);
}

/**
 * Whether `press` is `stroke` on `platform`.
 *
 * The modifiers are the stroke's, no more and no fewer. A symbol is the exception, since a keyboard
 * may need Shift, `AltGr` or Option to write it: those are the symbol's own, and are passed over. A
 * key known by its place is none while `AltGr` is down, which Windows tells of as Control and Alt:
 * it writes a character there. Option writes one too, and is a modifier of a stroke all the same, as
 * Apple has it.
 * @internal
 */
export function isPress(press: Press, stroke: Stroke, platform: Platform): boolean {
    const altGraph = press.altGraph === true && platform === 'other';
    const wanted = stroke.held(platform);
    const held = MODIFIERS.filter((modifier) => press.held?.includes(modifier));
    if ('placed' in stroke.key) {
        return stroke.key.placed === press.code && same(wanted, held) && !altGraph;
    }
    const { written } = stroke.key;
    if (written !== settled(press.key)) {
        return false;
    }
    if (!isSymbol(written)) {
        return same(wanted, held);
    }
    const own: ReadonlySet<Modifier> = new Set<Modifier>([
        'Shift',
        ...(altGraph ? (['Control', 'Alt'] as const) : []),
        ...(platform === 'apple' && !wanted.includes('Alt') ? (['Alt'] as const) : []),
    ]);
    const rest = (modifiers: readonly Modifier[]): readonly Modifier[] =>
        modifiers.filter((modifier) => !own.has(modifier));
    return same(rest(wanted), rest(held));
}
