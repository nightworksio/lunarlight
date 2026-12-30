// A key pressed and a text composed, as a person's keyboard has a page told of them.
//
// An event a script makes moves no focus and presses no button. The browser does both for a key it
// was itself told of, by `Input.dispatchKeyEvent`, and has the page told of a composition by
// `Input.imeSetComposition`, so a page is tried by these as by a hand.

import { holdsControl, upper } from '@nightworksio/lunarlight-shared';

import { command } from './cdp.ts';
import { string } from './frame.ts';

/**
 * The keys that write no character, or one that has a name, each with the number Windows has for it,
 * which the browser acts by.
 */
export const KEYS: ReadonlyMap<string, number> = new Map([
    ['Backspace', 8],
    ['Tab', 9],
    ['Enter', 13],
    ['Escape', 27],
    ['Space', 32],
    ['PageUp', 33],
    ['PageDown', 34],
    ['End', 35],
    ['Home', 36],
    ['ArrowLeft', 37],
    ['ArrowUp', 38],
    ['ArrowRight', 39],
    ['ArrowDown', 40],
    ['Delete', 46],
]);

/** The modifiers a key is held with, each with the bit the protocol has for it. */
export const HELD: ReadonlyMap<string, number> = new Map([
    ['Alt', 1],
    ['Control', 2],
    ['Meta', 4],
    ['Shift', 8],
]);

/** What a key with a name writes, where it writes anything. */
const WRITES: ReadonlyMap<string, string> = new Map([
    ['Enter', '\r'],
    ['Space', ' '],
]);

/** A key, and the modifiers it is pressed with. */
export interface Keystroke {
    readonly key: string;
    readonly code: string;
    readonly number: number;
    /** What it writes, where it writes anything. */
    readonly text: string | undefined;
    /** The bits of its modifiers. */
    readonly held: number;
}

/** The key of {@link KEYS} called `name`. */
function named(name: string): Omit<Keystroke, 'held'> | undefined {
    const number = KEYS.get(name);
    const key = name === 'Space' ? ' ' : name;
    return number === undefined ? undefined : { key, code: name, number, text: WRITES.get(name) };
}

/**
 * The key that writes the one character `one` is. Only a letter and a digit are on a key every
 * keyboard has them on.
 */
function character(one: string, shifted: boolean): Omit<Keystroke, 'held'> | undefined {
    if (Array.from(one).length !== 1 || holdsControl(one)) {
        return undefined;
    }
    const letter = /[A-Za-z]/.test(one);
    const capital = letter ? upper(one) : one;
    const key = shifted ? capital : one;
    const place = letter ? 'Key' : 'Digit';
    return letter || /\d/.test(one)
        ? { key, code: place + capital, number: Number(capital.codePointAt(0)), text: key }
        : { key, code: '', number: 0, text: key };
}

/**
 * The key `written` names, after the modifiers it is held with, each with a `+` behind it: `j`,
 * `Enter`, `Shift+Tab`, `Control+s`. Nothing where it names none.
 *
 * A key is one of {@link KEYS}, or the one character it writes. Shift makes a letter a capital, and
 * any other character is named as it is written, `!` and not `Shift+1`, since which key writes it is
 * the keyboard's to say. A `+` is not named.
 */
export function keystroke(written: string): Keystroke | undefined {
    const last = written.lastIndexOf('+');
    const key = written.slice(last + 1);
    const names = last === -1 ? [] : written.slice(0, last).split('+');
    let held = 0;
    for (const bit of names.map((name) => HELD.get(name))) {
        if (bit === undefined) {
            return undefined;
        }
        held |= bit;
    }
    const stroke = named(key) ?? character(key, names.includes('Shift'));
    if (stroke === undefined) {
        return undefined;
    }
    // With any other modifier a key is a command and writes nothing.
    const writes = names.every((name) => name === 'Shift');
    return { ...stroke, held, text: writes ? stroke.text : undefined };
}

/**
 * The two commands that press `stroke` and let go of it, `id` and the one after it, in the tab
 * attached as `session`. What the page did at the key is done once the first is answered.
 */
export function press(
    id: number,
    session: string | undefined,
    stroke: Keystroke,
): [string, string] {
    const { key, code, number, text, held } = stroke;
    const about =
        `"modifiers":${held},"key":${string(key)},"code":${string(code)},` +
        `"windowsVirtualKeyCode":${number}`;
    // A key that writes is `keyDown`, which the browser follows with the character, and one that
    // does not is `rawKeyDown`.
    const down =
        text === undefined
            ? `{"type":"rawKeyDown",${about}}`
            : `{"type":"keyDown",${about},"text":${string(text)}}`;
    return [
        command(id, session, 'Input.dispatchKeyEvent', down),
        command(id + 1, session, 'Input.dispatchKeyEvent', `{"type":"keyUp",${about}}`),
    ];
}

/**
 * The command that has an input method hold `text` where the focus is, written and not settled, with
 * the caret at its end. Every key is part of the composition until {@link insert} ends it, or a
 * `text` of nothing.
 */
export function compose(id: number, session: string | undefined, text: string): string {
    const caret = `"selectionStart":${text.length},"selectionEnd":${text.length}`;
    return command(id, session, 'Input.imeSetComposition', `{"text":${string(text)},${caret}}`);
}

/**
 * The command that writes `text` where the focus is, in the place of what is composed there.
 */
export function insert(id: number, session: string | undefined, text: string): string {
    return command(id, session, 'Input.insertText', `{"text":${string(text)}}`);
}
