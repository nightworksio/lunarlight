// Who else uses a stroke: the system, a screen reader or the browser.

import type { Platform } from './platform.ts';
import { SPACE, type Stroke, isSingle } from './stroke.ts';

/**
 * Who uses a stroke already.
 *
 * - `system`: the system, or a browser that never hands it to a page.
 * - `assistive`: a screen reader, whose own commands it begins.
 * - `browser`: a browser or another, which hands it to the page first: what it does there is lost to
 *   the person where a page takes it.
 */
export type Keeper = 'system' | 'assistive' | 'browser';

/** Every keeper, the one who gives least first. */
export const KEEPERS: readonly Keeper[] = ['system', 'assistive', 'browser'];

/**
 * The letters that with the platform's modifier, Shift held or not, open and close windows, tabs
 * and the browser itself. @internal
 */
export const CLOSING: readonly string[] = ['n', 'q', 't', 'w'];

/** The keys that move, scroll, press and delete by themselves. @internal */
export const MOVING: readonly string[] = [
    'ArrowDown',
    'ArrowLeft',
    'ArrowRight',
    'ArrowUp',
    'Backspace',
    'End',
    'Enter',
    'Home',
    'PageDown',
    'PageUp',
    'Space',
];

/** The keys that open a browser's quick search of a page by themselves. @internal */
export const FINDING: readonly string[] = ["'", '/'];

/** The function keys a browser or a system gives work to. @internal */
export const FUNCTIONS: readonly string[] = [
    'F1',
    'F2',
    'F3',
    'F4',
    'F5',
    'F6',
    'F7',
    'F8',
    'F9',
    'F10',
    'F11',
    'F12',
];

/** Whether the system keeps `stroke` on `platform`, or a browser never hands it over. */
function isSystem(stroke: Stroke, platform: Platform): boolean {
    const usual = stroke.usual();
    const held = stroke.held(platform);
    if (usual === 'Tab') {
        return true;
    }
    if (!stroke.isBare() && (usual === SPACE || usual === 'Escape')) {
        return true;
    }
    if (platform === 'apple') {
        return held.includes('Meta') && CLOSING.includes(usual);
    }
    return (
        held.includes('Meta') ||
        (held.includes('Alt') && FUNCTIONS.includes(usual)) ||
        (held.includes('Control') && CLOSING.includes(usual))
    );
}

/** Whether a screen reader keeps `stroke` on `platform`. */
function isAssistive(stroke: Stroke, platform: Platform): boolean {
    const held = stroke.held(platform);
    return (
        stroke.usual() === 'Insert' ||
        (platform === 'apple' && held.includes('Control') && held.includes('Alt'))
    );
}

/** Whether a browser does something of its own for `stroke`. */
function isBrowser(stroke: Stroke): boolean {
    const usual = stroke.usual();
    return (
        FUNCTIONS.includes(usual) ||
        MOVING.includes(usual) ||
        (stroke.isBare() ? FINDING.includes(usual) : isSingle(usual))
    );
}

/**
 * Who uses `stroke` already on `platform`, where anyone does: the one who gives least of those who
 * do.
 *
 * - The system: Tab, whatever is held; Space and Escape with a modifier other than Shift; the
 *   Windows key with anything; Alt with a function key; and what opens or closes a window or a tab.
 * - A screen reader: Insert, and Control with Option on an Apple keyboard.
 * - A browser: a character with any modifier but Shift, since every letter and digit is a command of
 *   one of them; the keys that move and scroll; the function keys; and `/` and `'`, which search the
 *   page.
 */
export function keeper(stroke: Stroke, platform: Platform): Keeper | undefined {
    if (isSystem(stroke, platform)) {
        return 'system';
    }
    if (isAssistive(stroke, platform)) {
        return 'assistive';
    }
    return isBrowser(stroke) ? 'browser' : undefined;
}
