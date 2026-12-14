// Where the scanner is in a text, and the steps it takes through it.
// Part of the scanner written after that of `saphyr-parser`, whose licence is in
// `LICENSE-saphyr-parser.txt`.

import { BOM, Input, type Skipped } from './input.ts';
import { type Marker, ScanError } from './tokens.ts';

/** Whether a line just started holds only white space, as it holds nothing. A text starts as one. */
const LINE_START = true;

/**
 * The characters of a text and the place the scanner is at in them. Each step past a character
 * moves the place with it, and says whether all that is on the line so far is white space.
 */
export class Cursor {
    readonly input: Input;
    mark: Marker = { index: 0, line: 1, col: 0 };
    /** Whether all that is on the line so far is white space. */
    leadingWhitespace: boolean = LINE_START;

    constructor(chars: readonly string[]) {
        this.input = new Input(chars);
    }

    /** Moves the place on by `by` characters, to the start of the next line where `line` says. */
    moved(by: number, line = false): void {
        const { index, line: at, col } = this.mark;
        this.mark = line
            ? { index: index + by, line: at + 1, col: 0 }
            : { index: index + by, line: at, col: col + by };
    }

    skipBlank(): void {
        this.input.skip();
        this.moved(1);
    }

    skipNonBlank(): void {
        this.input.skip();
        this.moved(1);
        this.leadingWhitespace = false;
    }

    skipNNonBlank(count: number): void {
        for (let skipped = 0; skipped < count; skipped++) {
            this.skipNonBlank();
        }
    }

    skipNl(): void {
        this.input.skip();
        this.moved(1, true);
        this.leadingWhitespace = LINE_START;
    }

    skipLinebreak(): void {
        if (this.input.next2Are('\r', '\n')) {
            this.skipBlank();
            this.skipNl();
        } else if (this.input.nextIsBreak()) {
            this.skipNl();
        }
    }

    skipBreak(): void {
        if (this.input.peek() === '\r' && this.input.peekNth(1) === '\n') {
            this.skipBlank();
        }
        this.skipNl();
    }

    skipWsToEol(): Skipped {
        const [count, result] = this.input.skipWsToEol();
        this.moved(count);
        // Skipping stops at a byte order mark, which is inside a document here: a token or white
        // space is before it on its line, as every caller skips from one or from a tab.
        if (this.input.peek() === BOM) {
            // A byte order mark must not appear inside a document.
            throw new ScanError(this.mark);
        }
        if (result === undefined) {
            // Comments must be separated from other tokens by whitespace.
            throw new ScanError(this.mark);
        }
        return result;
    }
}
