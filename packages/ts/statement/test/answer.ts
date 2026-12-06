import { type Fields, fields, optional, text } from '../../tools/vectors.ts';
import { type Format, type Options, detect, read } from '../src/index.ts';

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
    const file = Uint8Array.from(atob(text(bytes)), (byte) => byte.charCodeAt(0));
    if (op === 'detect') {
        return detect(file);
    }
    const options: Options = {
        format: optional(format) as Format | undefined,
        year: (year ?? 0) as number,
        ceilings: ceilings as Options['ceilings'],
    };
    const { statements, checks } = read(file, options);
    if (format !== undefined && detect(file) !== format) {
        throw new Error(`a file that reads as ${text(format)} is not detected as it`);
    }
    return op === 'read' ? statements : checks;
}
