import { type Fields, fields, optional, text } from '../../tools/vectors.ts';
import { type Format, type Options, StatementError, detect, read } from '../src/index.ts';

/**
 * What this package answers for the `input` of a vector, whose file was read beside it and handed in
 * as `bytes`, in base64, since a Worker reads no file. A file that reads as the format a vector names
 * is also detected as it.
 */
export function answer(input: Fields): unknown {
    const { op, format, bytes, year, ceilings } = fields(input, [
        'op',
        'format',
        'bytes',
        'year',
        'ceilings',
    ]);
    const options: Options = {
        // `null` is a format left out, as every language reads it.
        format: format === null ? null : (optional(format) as Format | undefined),
        year: (year ?? 0) as number,
        ceilings: ceilings as Options['ceilings'],
    };
    if (op === 'options') {
        return refusal(options);
    }
    const file = Uint8Array.from(atob(text(bytes)), (byte) => byte.charCodeAt(0));
    if (op === 'detect') {
        return detect(file);
    }
    const { statements, checks } = read(file, options);
    if (format !== undefined && format !== null && detect(file) !== format) {
        throw new Error(`a file that reads as ${text(format)} is not detected as it`);
    }
    return op === 'read' ? statements : checks;
}

/**
 * The message `options` are refused with, or `null` where they are taken: an empty file is read with
 * them, and what it is refused for is not the options' doing.
 */
function refusal(options: Options): string | null {
    try {
        read(new Uint8Array(), options);
    } catch (error) {
        if (error instanceof TypeError) {
            return error.message;
        }
        if (!(error instanceof StatementError)) {
            throw error;
        }
    }
    return null;
}
