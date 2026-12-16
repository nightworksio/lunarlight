// Why an offset or a position has no answer.

import { numbered } from '@nightworksio/lunarlight-bytes';

/** Each way an offset has no position, or a position no offset, by its name in every language. */
export type LinesKind = 'past_end' | 'inside_character' | 'no_line' | 'no_column';

/**
 * Why an offset has no position, or a position no offset: its kind, and a message that names the
 * numbers it is about and nothing of the text, so it may be printed.
 */
export class LinesError extends Error {
    override readonly name = 'LinesError';
    /** The kind, the same in every language. */
    readonly kind: LinesKind;

    private constructor(kind: LinesKind, message: string) {
        super(message);
        this.kind = kind;
    }

    /** The offset is past the end of the text, which is `length` bytes long. */
    static pastEnd(offset: number, length: number): LinesError {
        return new LinesError(
            'past_end',
            `byte ${offset} is past the end of a text of ${numbered(length, 'byte', 'bytes')}`,
        );
    }

    /**
     * The offset, or the column, falls inside the character that starts at the byte `start`, which a
     * column in characters or in UTF-16 cannot name.
     */
    static insideCharacter(start: number): LinesError {
        return new LinesError(
            'inside_character',
            `the place is inside the character at byte ${start}`,
        );
    }

    /** The text has no line `line`: lines count from 1 to `lines`. */
    static noLine(line: number, lines: number): LinesError {
        return new LinesError('no_line', `the text has no line ${line}, only ${lines}`);
    }

    /** The line `line` has no column `column`: columns count from 1, and end where the line does. */
    static noColumn(line: number, column: number): LinesError {
        return new LinesError('no_column', `line ${line} has no column ${column}`);
    }
}
