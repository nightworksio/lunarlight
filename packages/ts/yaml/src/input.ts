// The characters of a text, and what each one is, as the scanner asks.
// Part of the scanner written after that of `saphyr-parser`, whose licence is in
// `LICENSE-saphyr-parser.txt`.

/** Whether tabs are skipped as white space, and what skipping found. */
export type SkipTabs = 'yes' | 'no';

export interface Skipped {
    readonly tabs: boolean;
    readonly spaces: boolean;
}

export const BOM = '\uFEFF';

const isZ = (c: string): boolean => c === '\0';
export const isBreak = (c: string): boolean => c === '\n' || c === '\r';
export const isBreakz = (c: string): boolean => isBreak(c) || isZ(c);
const isBlank = (c: string): boolean => c === ' ' || c === '\t';
export const isBlankOrBreakz = (c: string): boolean => isBlank(c) || isBreakz(c);
export const isDigit = (c: string): boolean => c >= '0' && c <= '9';
const isAlpha = (c: string): boolean =>
    isDigit(c) || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c === '_' || c === '-';
export const isHex = (c: string): boolean =>
    isDigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
export const isFlow = (c: string): boolean =>
    c === ',' || c === '[' || c === ']' || c === '{' || c === '}';
export const isYamlNonBreak = (c: string): boolean => !isBreakz(c) && c !== BOM;
const isYamlNonSpace = (c: string): boolean => isYamlNonBreak(c) && !isBlank(c);
export const isAnchorChar = (c: string): boolean => isYamlNonSpace(c) && !isFlow(c);
const isWordChar = (c: string): boolean => isAlpha(c) && c !== '_';
export const isUriChar = (c: string): boolean =>
    isWordChar(c) || (c.length === 1 && "#;/?:@&=+$,_.!~*'()[]%".includes(c));
export const isTagChar = (c: string): boolean => isUriChar(c) && !isFlow(c) && c !== '!';

/** The value of the hexadecimal digit `c`. */
export const asHex = (c: string): number => Number.parseInt(c, 16);

/**
 * The characters of a text, read as the parser reads a `&str`: each a code point, and an unpaired
 * surrogate U+FFFD, which is what the text's UTF-8 holds in its place. Past the end, a character
 * reads as NUL.
 */
export class Input {
    readonly #chars: readonly string[];
    #at = 0;

    constructor(chars: readonly string[]) {
        this.#chars = chars;
    }

    peek(): string {
        return this.#chars[this.#at] ?? '\0';
    }

    peekNth(n: number): string {
        return this.#chars[this.#at + n] ?? '\0';
    }

    /** The next character, or nothing at the end: unlike {@link peek}, NUL is not the end. */
    peekOpt(): string | undefined {
        return this.#chars[this.#at];
    }

    skip(): void {
        this.#at = Math.min(this.#at + 1, this.#chars.length);
    }

    skipN(count: number): void {
        this.#at = Math.min(this.#at + count, this.#chars.length);
    }

    next2Are(c1: string, c2: string): boolean {
        return this.#chars[this.#at] === c1 && this.#chars[this.#at + 1] === c2;
    }

    #next3Are(c: string): boolean {
        return (
            this.#chars[this.#at] === c &&
            this.#chars[this.#at + 1] === c &&
            this.#chars[this.#at + 2] === c
        );
    }

    #endsIndicator(): boolean {
        const fourth = this.#chars[this.#at + 3];
        return fourth === undefined || isBlankOrBreakz(fourth);
    }

    nextIsDocumentIndicator(): boolean {
        return (this.#next3Are('.') || this.#next3Are('-')) && this.#endsIndicator();
    }

    nextIsDocumentStart(): boolean {
        return this.#next3Are('-') && this.#endsIndicator();
    }

    nextIsDocumentEnd(): boolean {
        return this.#next3Are('.') && this.#endsIndicator();
    }

    /**
     * Skips spaces, and tabs where `skipTabs` says, and a comment after them, up to the end of the
     * line. The count is of what it skipped, and the refusal is of a comment with nothing before
     * it to separate it from a token.
     */
    skipWsToEol(skipTabs: SkipTabs): [number, Skipped | string] {
        let spaces = false;
        let tabs = false;
        const start = this.#at;
        for (;;) {
            const c = this.peek();
            if (c === ' ') {
                spaces = true;
            } else if (c === '\t' && skipTabs === 'yes') {
                tabs = true;
            } else {
                break;
            }
            this.#at++;
        }
        let consumed = this.#at - start;
        if (this.peekOpt() === '#') {
            if (!tabs && !spaces) {
                return [consumed, 'comments must be separated from other tokens by whitespace'];
            }
            consumed += this.skipWhileNonBreakz();
        }
        return [consumed, { tabs, spaces }];
    }

    nextCanBePlainScalar(inFlow: boolean): boolean {
        const nc = this.peekNth(1);
        const c = this.peek();
        if (c === ':' && (isBlankOrBreakz(nc) || (inFlow && isFlow(nc)))) {
            return false;
        }
        return c !== BOM && !(inFlow && isFlow(c));
    }

    nextIsBlankOrBreak(): boolean {
        const c = this.peek();
        return isBlank(c) || isBreak(c);
    }

    nextIsBlankOrBreakz(): boolean {
        return isBlankOrBreakz(this.peek());
    }

    nextIsBlank(): boolean {
        return isBlank(this.peek());
    }

    nextIsBreak(): boolean {
        return isBreak(this.peek());
    }

    nextIsBreakz(): boolean {
        return isBreakz(this.peek());
    }

    nextIsZ(): boolean {
        return isZ(this.peek());
    }

    nextIsFlow(): boolean {
        return isFlow(this.peek());
    }

    nextIsDigit(): boolean {
        return isDigit(this.peek());
    }

    skipWhileNonBreakz(): number {
        let count = 0;
        while (isYamlNonBreak(this.peek())) {
            count++;
            this.#at++;
        }
        return count;
    }

    skipWhileBlank(): number {
        let count = 0;
        while (isBlank(this.peek())) {
            count++;
            this.#at++;
        }
        return count;
    }

    /** Takes the letters that follow; the count is of their bytes, which are as many. */
    fetchWhileIsAlpha(): [string, number] {
        let taken = '';
        while (isAlpha(this.peek())) {
            taken += this.peek();
            this.#at++;
        }
        return [taken, taken.length];
    }

    /**
     * Takes what follows up to a space or a line end, and counts its characters. The Rust crate's
     * parser counts these in bytes, in a directive's name and its words, and the crate maps its
     * places back to characters, so every place here is counted in characters alike.
     */
    fetchWhileIsYamlNonSpace(): [string, number] {
        let taken = '';
        let count = 0;
        while (isYamlNonSpace(this.peek())) {
            taken += this.peek();
            count++;
            this.#at++;
        }
        return [taken, count];
    }
}

/** How many bytes of UTF-8 the character `c` takes. */
export function utf8Length(c: string): number {
    // A character past the basic plane is two code units, and four bytes.
    if (c.length > 1) {
        return 4;
    }
    const unit = Number(c.codePointAt(0));
    if (unit < 0x80) {
        return 1;
    }
    return unit < 0x800 ? 2 : 3;
}
