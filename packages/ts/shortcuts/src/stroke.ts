// The keys of a shortcut: a stroke, and a sequence of them.

import { holdsControl, lower } from '@nightworksio/lunarlight-shared';

import { ShortcutError } from './error.ts';
import { PLATFORMS, type Platform } from './platform.ts';

/** The most strokes of a sequence: a longer one is remembered by nobody. */
export const MOST_STROKES = 4;

/**
 * A key held while another is pressed. `Primary` is the platform's own: Command on an Apple
 * keyboard, Control on any other. The others are named as the UI Events specification names their
 * keys.
 */
export type Modifier = 'Primary' | 'Control' | 'Alt' | 'Shift' | 'Meta';

/** Every modifier, in the order a stroke writes them. */
export const MODIFIERS: readonly Modifier[] = ['Primary', 'Control', 'Alt', 'Shift', 'Meta'];

/**
 * The key a stroke presses, and what it is known by: what it writes or is named, the values of
 * `KeyboardEvent.key` with `Space` for the space bar, or where it is, the values of
 * `KeyboardEvent.code`.
 *
 * A key that stands for a word is known by what it writes, wherever a keyboard has it. A key chosen
 * by where the fingers are is known by its place, and so is one for a keyboard that writes another
 * script.
 */
export type Key = { readonly written: string } | { readonly placed: string };

/** The space bar, whose own character is what parts a sequence's strokes. @internal */
export const SPACE = 'Space';

/** The keys, by either name, that no shortcut is matched by. @internal */
export const UNUSABLE: readonly string[] = [
    'Alt',
    'AltGraph',
    'AltLeft',
    'AltRight',
    'CapsLock',
    'Compose',
    'Control',
    'ControlLeft',
    'ControlRight',
    'Dead',
    'Fn',
    'FnLock',
    'Hyper',
    'Meta',
    'MetaLeft',
    'MetaRight',
    'NumLock',
    'OSLeft',
    'OSRight',
    'Process',
    'ScrollLock',
    'Shift',
    'ShiftLeft',
    'ShiftRight',
    'Super',
    'Symbol',
    'SymbolLock',
    'Unidentified',
];

/**
 * What the keys that write punctuation write on the keyboard of the United States, by their place,
 * and the second Enter, which is as the first. @internal
 */
export const PLACES: ReadonlyMap<string, string> = new Map([
    ['Backquote', '`'],
    ['Backslash', '\\'],
    ['BracketLeft', '['],
    ['BracketRight', ']'],
    ['Comma', ','],
    ['Equal', '='],
    ['Minus', '-'],
    ['NumpadEnter', 'Enter'],
    ['Period', '.'],
    ['Quote', "'"],
    ['Semicolon', ';'],
    ['Slash', '/'],
]);

/**
 * What the keys beside those write: the number pad's signs, whose digits are named as the others
 * are, and the keys the keyboard of the United States has not, by what a keyboard that has them
 * prints there. A person writes each by one press, so it is a character as a letter is. @internal
 */
export const BESIDE: ReadonlyMap<string, string> = new Map([
    ['IntlBackslash', '\\'],
    ['IntlRo', '\\'],
    ['IntlYen', '¥'],
    ['NumpadAdd', '+'],
    ['NumpadComma', ','],
    ['NumpadDecimal', '.'],
    ['NumpadDivide', '/'],
    ['NumpadEqual', '='],
    ['NumpadMultiply', '*'],
    ['NumpadSubtract', '-'],
]);

/** Whether `text` is one character. @internal */
export function isSingle(text: string): boolean {
    return Array.from(text).length === 1;
}

/**
 * Whether `text` is one character without a case of its own, by Unicode's: a keyboard writes the
 * letters of any script. @internal
 */
export function isSymbol(text: string): boolean {
    return isSingle(text) && text.toLowerCase() === text.toUpperCase();
}

/**
 * The key a press names `key`, as a stroke names it: a letter in lower case, of any script and so
 * as Unicode has it, whether Shift or a lock wrote it large, and the space bar by name. `İ` in
 * lower case is an `i` and its dot, and the key that writes it is the `i`'s. @internal
 */
export function settled(key: string): string {
    if (key === ' ') {
        return SPACE;
    }
    return isSingle(key) ? Array.from(key.toLowerCase()).slice(0, 1).toString() : key;
}

/** Whether `name` may be a key's name, or its place's. */
function isNamed(name: string): boolean {
    return /^[A-Z][A-Za-z\d]*$/.test(name) && !UNUSABLE.includes(name);
}

/** `key` as strokes compare it. */
function checked(key: Key): Key {
    if ('written' in key) {
        const { written } = key;
        if (isSingle(written) ? written !== ' ' && !holdsControl(written) : isNamed(written)) {
            return { written: settled(written) };
        }
    } else if (!isSingle(key.placed) && isNamed(key.placed)) {
        return { placed: key.placed };
    }
    throw new ShortcutError('key');
}

/** A key and the modifiers held with it. */
export class Stroke {
    readonly key: Key;
    readonly #held: ReadonlySet<Modifier>;

    /**
     * `key` pressed while each of `held` is down.
     *
     * @throws {ShortcutError} `key` where it is none, or one no shortcut is matched by, and
     * `shifted` where Shift is asked for beside a symbol: `?` is written with Shift on one keyboard
     * and without on another, so the symbol alone says it.
     */
    constructor(held: Iterable<Modifier>, key: Key) {
        this.key = checked(key);
        this.#held = new Set(held);
        if (this.#held.has('Shift') && 'written' in this.key && isSymbol(this.key.written)) {
            throw new ShortcutError('shifted');
        }
    }

    /**
     * The stroke `text` writes: its modifiers and then its key, joined by `+`, as in
     * `Primary+Shift+s`. A key known by its place is written after `at:`, as in `Alt+at:KeyB`, and
     * `+` itself as `Plus`.
     *
     * @throws {ShortcutError} as the constructor, and `modifier` where what stands before the key
     * is no modifier, or is one twice.
     */
    static read(text: string): Stroke {
        const names = text.split('+');
        const key = String(names.pop());
        const held = MODIFIERS.filter((modifier) => names.includes(modifier));
        if (held.length !== names.length) {
            throw new ShortcutError('modifier');
        }
        if (key.startsWith('at:')) {
            return new Stroke(held, { placed: key.slice(3) });
        }
        return new Stroke(held, { written: key === 'Plus' ? '+' : key });
    }

    /**
     * The modifiers held on `platform`, with `Primary` as the one it stands for there, in the order
     * they are written.
     */
    held(platform: Platform): readonly Modifier[] {
        const primary = platform === 'apple' ? 'Meta' : 'Control';
        return MODIFIERS.filter(
            (modifier) =>
                modifier !== 'Primary' &&
                (this.#held.has(modifier) || (modifier === primary && this.#held.has('Primary'))),
        );
    }

    /**
     * What its key writes or is named: its own where it is known by that, and else what its place
     * writes on the keyboard of the United States.
     */
    usual(): string {
        if ('written' in this.key) {
            return this.key.written;
        }
        const code = this.key.placed;
        const character = /^(?:Key|Digit|Numpad)(.)$/.exec(code)?.[1];
        return character === undefined
            ? (PLACES.get(code) ?? BESIDE.get(code) ?? code)
            : lower(character);
    }

    /** Whether it holds nothing, or Shift alone. @internal */
    isBare(): boolean {
        return this.#held.size === (this.#held.has('Shift') ? 1 : 0);
    }

    /** Whether it is a character by itself, as WCAG 2.1.4 counts one. @internal */
    isCharacter(): boolean {
        const usual = this.usual();
        return this.isBare() && (isSingle(usual) || usual === SPACE);
    }

    /**
     * Whether it carries a modifier that keeps it from writing a character on `platform`. Shift
     * writes one on every keyboard, and Option on an Apple one with a key that writes, but not with
     * an arrow. @internal
     */
    isModified(platform: Platform): boolean {
        const usual = this.usual();
        // Space writes too, and with a modifier is the system's and no shortcut's.
        const writes = isSingle(usual) || usual === 'Enter';
        return this.held(platform).some(
            (held) => held !== 'Shift' && !(held === 'Alt' && platform === 'apple' && writes),
        );
    }

    /** Whether one press may be both it and `other` on `platform`. @internal */
    isAs(other: Stroke, platform: Platform): boolean {
        return this.usual() === other.usual() && same(this.held(platform), other.held(platform));
    }

    /** The stroke as `Stroke.read` reads it. */
    toString(): string {
        const key = 'written' in this.key ? this.key.written : `at:${this.key.placed}`;
        const held = MODIFIERS.filter((modifier) => this.#held.has(modifier));
        return [...held, key === '+' ? 'Plus' : key].join('+');
    }
}

/** Whether two lists of modifiers, each in the order they are written, are the same. @internal */
export function same(ours: readonly Modifier[], theirs: readonly Modifier[]): boolean {
    return ours.join() === theirs.join();
}

/** The keys of a shortcut: one stroke, or a few pressed one after another. */
export class Keys {
    readonly strokes: readonly Stroke[];

    /**
     * `strokes`, pressed in their order.
     *
     * @throws {ShortcutError} `empty` where there are none, and `long` where there are more than
     * {@link MOST_STROKES}.
     */
    constructor(strokes: readonly Stroke[]) {
        if (strokes.length === 0) {
            throw new ShortcutError('empty');
        }
        if (strokes.length > MOST_STROKES) {
            throw new ShortcutError('long');
        }
        this.strokes = [...strokes];
    }

    /**
     * The keys `text` writes: each stroke as {@link Stroke.read} reads one, with a space between
     * two: `Primary+k` or `g i`. It is what `toString` writes, so what a person chose is kept as a
     * text.
     *
     * @throws {ShortcutError} as the constructor and `Stroke.read`.
     */
    static read(text: string): Keys {
        return new Keys(text === '' ? [] : text.split(' ').map((stroke) => Stroke.read(stroke)));
    }

    /** Whether every stroke is a character by itself. @internal */
    isCharacter(): boolean {
        return this.strokes.every((stroke) => stroke.isCharacter());
    }

    /**
     * Whether they and `other` are the same on some platform, or one is the start of the other,
     * which would keep the longer from being reached. @internal
     */
    clashes(other: Keys): boolean {
        return PLATFORMS.some((platform) =>
            this.strokes.every((stroke, at) => {
                const theirs = other.strokes[at];
                return theirs === undefined || stroke.isAs(theirs, platform);
            }),
        );
    }

    /** The keys as `Keys.read` reads them. */
    toString(): string {
        return this.strokes.join(' ');
    }
}
