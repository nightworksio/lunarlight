// Keys as a platform writes them, and as a screen reader says them.

import type { Platform } from './platform.ts';
import { type Keys, type Modifier, PLACES, type Stroke, isSingle, isSymbol } from './stroke.ts';

/**
 * Each key and modifier that is not shown by its own character, each punctuation mark, which a
 * screen reader may pass over in silence, and the word between two strokes: the name, how an Apple
 * keyboard shows it, how any other does, and the word in English. @internal
 */
export const WORDS: readonly (readonly [string, string, string, string])[] = [
    ['Control', '⌃', 'Ctrl', 'Control'],
    ['Option', '⌥', 'Alt', 'Option'],
    ['Alt', '⌥', 'Alt', 'Alt'],
    ['Shift', '⇧', 'Shift', 'Shift'],
    ['Command', '⌘', '⌘', 'Command'],
    ['Meta', '⌘', 'Meta', 'Meta'],
    ['then', 'then', 'then', 'then'],
    ['ArrowDown', '↓', '↓', 'Down Arrow'],
    ['ArrowLeft', '←', '←', 'Left Arrow'],
    ['ArrowRight', '→', '→', 'Right Arrow'],
    ['ArrowUp', '↑', '↑', 'Up Arrow'],
    ['Backspace', '⌫', 'Backspace', 'Backspace'],
    ['Delete', '⌦', 'Del', 'Delete'],
    ['End', '↘', 'End', 'End'],
    ['Enter', '↩', 'Enter', 'Enter'],
    ['Escape', '⎋', 'Esc', 'Escape'],
    ['Home', '↖', 'Home', 'Home'],
    ['PageDown', '⇟', 'PgDn', 'Page Down'],
    ['PageUp', '⇞', 'PgUp', 'Page Up'],
    ['Space', 'Space', 'Space', 'Space'],
    ['!', '!', '!', 'Exclamation Mark'],
    ['"', '"', '"', 'Quotation Mark'],
    ['#', '#', '#', 'Number Sign'],
    ['$', '$', '$', 'Dollar Sign'],
    ['%', '%', '%', 'Percent Sign'],
    ['&', '&', '&', 'Ampersand'],
    ["'", "'", "'", 'Apostrophe'],
    ['(', '(', '(', 'Left Parenthesis'],
    [')', ')', ')', 'Right Parenthesis'],
    ['*', '*', '*', 'Asterisk'],
    ['+', '+', '+', 'Plus'],
    [',', ',', ',', 'Comma'],
    ['-', '-', '-', 'Minus'],
    ['.', '.', '.', 'Period'],
    ['/', '/', '/', 'Slash'],
    [':', ':', ':', 'Colon'],
    [';', ';', ';', 'Semicolon'],
    ['<', '<', '<', 'Less Than'],
    ['=', '=', '=', 'Equals'],
    ['>', '>', '>', 'Greater Than'],
    ['?', '?', '?', 'Question Mark'],
    ['@', '@', '@', 'At Sign'],
    ['[', '[', '[', 'Left Bracket'],
    ['\\', '\\', '\\', 'Backslash'],
    [']', ']', ']', 'Right Bracket'],
    ['^', '^', '^', 'Caret'],
    ['_', '_', '_', 'Underscore'],
    ['`', '`', '`', 'Backquote'],
    ['{', '{', '{', 'Left Brace'],
    ['|', '|', '|', 'Vertical Bar'],
    ['}', '}', '}', 'Right Brace'],
    ['~', '~', '~', 'Tilde'],
];

/** The order modifiers are shown and said in. @internal */
export const ORDER: readonly Modifier[] = ['Control', 'Alt', 'Shift', 'Meta'];

const BY_NAME: ReadonlyMap<string, readonly [string, string, string, string]> = new Map(
    WORDS.map((word) => [word[0], word]),
);

/**
 * What `name` is called in English: `Question Mark` for `?`, `Up Arrow` for `ArrowUp`, and the name
 * itself for what is said as it is written. An application whose pages are in another language hands
 * its own words, by the same names.
 */
export function english(name: string): string {
    return BY_NAME.get(name)?.[3] ?? name;
}

/** The modifiers of `stroke` on `platform`, in the order they are shown. */
function heldIn(stroke: Stroke, platform: Platform): readonly Modifier[] {
    const held = stroke.held(platform);
    return ORDER.filter((modifier) => held.includes(modifier));
}

/**
 * The key `usual` as it is printed on a keyboard: a letter large, of any script and so as Unicode
 * has it. `ß` in capitals is two letters, and its key shows the one.
 */
function large(usual: string): string {
    const capital = usual.toUpperCase();
    return isSingle(usual) && isSingle(capital) ? capital : usual;
}

/** What Apple calls two of the modifiers. */
const APPLE_NAMES: Partial<Readonly<Record<Modifier, string>>> = { Alt: 'Option', Meta: 'Command' };

/** The names of `stroke`'s modifiers and of its key on `platform`, in the order they are shown. */
function names(stroke: Stroke, platform: Platform): readonly string[] {
    const called: Partial<Readonly<Record<Modifier, string>>> =
        platform === 'apple' ? APPLE_NAMES : {};
    return [
        ...heldIn(stroke, platform).map((modifier) => called[modifier] ?? modifier),
        large(stroke.usual()),
    ];
}

/** `stroke` as `platform` shows it: Apple's symbols side by side, any other's names joined by `+`. */
function shown(stroke: Stroke, platform: Platform): string {
    const [column, between] = platform === 'apple' ? ([1, ''] as const) : ([2, '+'] as const);
    return names(stroke, platform)
        .map((name) => BY_NAME.get(name)?.[column] ?? name)
        .join(between);
}

/**
 * `stroke` as `aria-keyshortcuts` writes it on `platform`, where it can. ARIA asks for the keys that
 * are pressed and not for what they write, so a symbol that a keyboard may write with Shift or
 * `AltGr`, such as `?`, has none. The number pad's `+` is named, since that sign joins the keys.
 */
function aria(stroke: Stroke, platform: Platform): string | undefined {
    const usual = stroke.usual();
    const printed = /\d/.test(usual) || Array.from(PLACES.values()).includes(usual);
    if ('written' in stroke.key && isSymbol(usual) && !printed) {
        return undefined;
    }
    return [...heldIn(stroke, platform), usual === '+' ? 'Plus' : large(usual)].join('+');
}

/** Keys written out. */
export interface Written {
    /** As the platform shows them: `⇧⌘K`, `Ctrl+Shift+K`, `G H`. */
    readonly shown: string;
    /**
     * As they are said, for the accessible name of what shows them, since a screen reader says `⌘`
     * in many ways or not at all: `Shift Command K`, `G then H`.
     */
    readonly spoken: string;
    /**
     * The value of `aria-keyshortcuts`, for the element that does the same when it is pressed. ARIA
     * has no way to write a sequence, or a symbol whose keys differ from one keyboard to the next.
     */
    readonly aria: string | undefined;
}

/**
 * `keys` as `platform` writes them, each word by `words`: the English ones are {@link english}'s.
 *
 * A key known by its place is written as the keyboard of the United States shows it. No browser but
 * Chromium's tells what another keyboard has there.
 */
export function written(keys: Keys, platform: Platform, words: (name: string) => string): Written {
    const { strokes } = keys;
    const [first] = strokes;
    return {
        shown: strokes.map((stroke) => shown(stroke, platform)).join(' '),
        spoken: strokes
            .map((stroke) =>
                names(stroke, platform)
                    .map((name) => words(name))
                    .join(' '),
            )
            .join(` ${words('then')} `),
        aria: first !== undefined && strokes.length === 1 ? aria(first, platform) : undefined,
    };
}
