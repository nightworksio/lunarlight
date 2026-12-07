// A structured field's dictionary (RFC 9651), as `Content-Digest` is written: read as
// `lunarlight-http` reads one, keeping of each member only whether it is a byte sequence, and its
// bytes.

import type { Bytes } from '@nightworksio/lunarlight-bytes';

/** A member of a dictionary: its bytes where it is a byte sequence, and nothing where it is anything else. */
export type Member = Bytes | undefined;

const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const KEY = /[a-z*][a-z0-9_\-.*]*/y;
const TOKEN = /[A-Za-z*][A-Za-z0-9!#$%&'*+\-.^_`|~:/]*/y;
const DIGITS = /\d*/y;
const WRITTEN = /[A-Za-z0-9+/=]*/y;

/** Why a field is not one: nothing is said of where. */
class Malformed extends Error {}

/** The members of the dictionary `text`, by their keys in the order each was first written, or nothing where it is no dictionary. */
export function dictionary(text: string): Map<string, Member> | undefined {
    const reader = new FieldReader(text.replace(/^ +| +$/g, ''));
    const members = new Map<string, Member>();
    try {
        while (!reader.done()) {
            const key = reader.key();
            let member: Member;
            if (reader.eat('=')) {
                member = reader.member();
            } else {
                reader.parameters();
            }
            members.set(key, member);
            if (reader.listEnds()) {
                break;
            }
        }
        return members;
    } catch {
        return undefined;
    }
}

class FieldReader {
    #at = 0;
    readonly #text: string;

    constructor(text: string) {
        this.#text = text;
    }

    done(): boolean {
        return this.#at >= this.#text.length;
    }

    #peek(): string {
        return this.#text.charAt(this.#at);
    }

    eat(character: string): boolean {
        const found = this.#peek() === character;
        this.#at += Number(found);
        return found;
    }

    #take(): string {
        if (this.done()) {
            throw new Malformed();
        }
        this.#at += 1;
        return this.#text.charAt(this.#at - 1);
    }

    #match(pattern: RegExp): string {
        pattern.lastIndex = this.#at;
        const found = pattern.exec(this.#text)?.[0] ?? '';
        this.#at += found.length;
        return found;
    }

    #spaces(): void {
        this.#match(/[ \t]*/y);
    }

    listEnds(): boolean {
        this.#spaces();
        if (this.done()) {
            return true;
        }
        if (!this.eat(',')) {
            throw new Malformed();
        }
        this.#spaces();
        if (this.done()) {
            throw new Malformed();
        }
        return false;
    }

    member(): Member {
        if (this.eat('(')) {
            for (;;) {
                this.#match(/ */y);
                if (this.eat(')')) {
                    this.parameters();
                    return undefined;
                }
                this.#item();
                if (this.#peek() !== ' ' && this.#peek() !== ')') {
                    throw new Malformed();
                }
            }
        }
        return this.#item();
    }

    #item(): Member {
        const bare = this.#bare();
        this.parameters();
        return bare;
    }

    parameters(): void {
        while (this.eat(';')) {
            this.#match(/ */y);
            this.key();
            if (this.eat('=')) {
                this.#bare();
            }
        }
    }

    key(): string {
        const key = this.#match(KEY);
        if (key === '') {
            throw new Malformed();
        }
        return key;
    }

    #bare(): Member {
        const first = this.#peek();
        if (first === '-' || /\d/.test(first)) {
            this.#number();
        } else if (first === '"') {
            this.#string();
        } else if (/[*A-Za-z]/.test(first)) {
            this.#match(TOKEN);
        } else if (first === ':') {
            return this.#bytes();
        } else if (first === '?') {
            this.#at += 1;
            if (!['0', '1'].includes(this.#take())) {
                throw new Malformed();
            }
        } else if (first === '@') {
            this.#at += 1;
            if (!this.#number()) {
                throw new Malformed();
            }
        } else if (first === '%') {
            this.#display();
        } else {
            throw new Malformed();
        }
        return undefined;
    }

    /** Reads a number, and says whether it is an integer. */
    #number(): boolean {
        this.eat('-');
        const whole = this.#match(DIGITS);
        if (whole === '') {
            throw new Malformed();
        }
        if (!this.eat('.')) {
            if (whole.length > 15) {
                throw new Malformed();
            }
            return true;
        }
        const fraction = this.#match(DIGITS);
        if (whole.length > 12 || fraction === '' || fraction.length > 3) {
            throw new Malformed();
        }
        return false;
    }

    #string(): void {
        this.#at += 1;
        for (;;) {
            const character = this.#take();
            if (character === '"') {
                return;
            }
            if (character === '\\') {
                if (!['"', '\\'].includes(this.#take())) {
                    throw new Malformed();
                }
            } else if (character < ' ' || character > '~') {
                throw new Malformed();
            }
        }
    }

    #bytes(): Bytes {
        this.#at += 1;
        const written = this.#match(WRITTEN);
        if (!this.eat(':')) {
            throw new Malformed();
        }
        const bytes = lenient(written);
        if (bytes === undefined) {
            throw new Malformed();
        }
        return bytes;
    }

    #display(): void {
        this.#at += 1;
        if (!this.eat('"')) {
            throw new Malformed();
        }
        const bytes: number[] = [];
        for (;;) {
            const character = this.#take();
            if (character === '"') {
                break;
            }
            if (character === '%') {
                const hex = this.#take() + this.#take();
                if (!/^[0-9a-f]{2}$/.test(hex)) {
                    throw new Malformed();
                }
                bytes.push(parseInt(hex, 16));
            } else if (character < ' ' || character > '~') {
                throw new Malformed();
            } else {
                bytes.push(character.charCodeAt(0));
            }
        }
        // What the escapes write must be UTF-8.
        new TextDecoder('utf-8', { fatal: true }).decode(Uint8Array.from(bytes));
    }
}

/**
 * The bytes the base64 `written` holds, read as a field's byte sequence is: padded or not, with
 * bits left over, and with padding only at the end of its last group.
 */
export function lenient(written: string): Bytes | undefined {
    const remainder = written.length % 4;
    const cut = remainder === 0 ? Math.max(written.length - 4, 0) : written.length - remainder;
    const last = written.slice(cut);
    const unpadded = last.replace(/=+$/, '');
    const sound =
        !written.slice(0, cut).includes('=') &&
        !unpadded.includes('=') &&
        (written === '' || unpadded.length >= 2);
    if (!sound) {
        return undefined;
    }
    const symbols = written.slice(0, cut) + unpadded;
    const out: number[] = [];
    let bits = 0;
    let held = 0;
    for (const symbol of symbols) {
        bits = ((bits << 6) | ALPHABET.indexOf(symbol)) & 0xffff;
        held += 6;
        if (held >= 8) {
            held -= 8;
            out.push((bits >> held) & 0xff);
        }
    }
    return Uint8Array.from(out);
}
