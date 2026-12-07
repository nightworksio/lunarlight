import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { shown, shownLines } from '../src/index.ts';

/**
 * What a vector asks: how each of its texts is shown, under the text. A vector holds `shown`,
 * texts written as {@link shown} writes a value, or `shown_lines`, written as {@link shownLines}
 * writes them.
 */
export function answer(input: Fields): unknown {
    const asked = 'shown' in input ? 'shown' : 'shown_lines';
    const show = asked === 'shown' ? shown : shownLines;
    const texts = list(fields(input, [asked])[asked]).map(text);
    return Object.fromEntries(texts.map((one) => [one, show(one)]));
}
