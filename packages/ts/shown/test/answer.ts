import { type Fields, fields, hexBytes, list, number, text } from '../../tools/vectors.ts';
import {
    columns,
    isDefaultIgnorable,
    shown,
    shownBytes,
    shownLines,
    shownWithin,
    wrapped,
} from '../src/index.ts';

/** What writes each text of a vector that lists them alone, by the name it is asked by. */
const EACH: ReadonlyMap<string, (text: string) => unknown> = new Map<
    string,
    (text: string) => unknown
>([
    ['shown', shown],
    ['shown_lines', shownLines],
    ['shown_bytes', (hex) => shownBytes(hexBytes(hex))],
    ['columns', columns],
    ['default_ignorable', isDefaultIgnorable],
]);

/** What `show` answers of each of `texts`, under the text. */
function answers(texts: unknown, show: (text: string) => unknown): unknown {
    const listed = list(texts).map(text);
    return Object.fromEntries(listed.map((one) => [one, show(one)]));
}

/**
 * What a vector asks: how each of its texts is shown, under the text. A vector holds one name, of
 * what is asked, over the texts or, for what holds them to a width, over the columns and the texts.
 */
export function answer(input: Fields): unknown {
    const [asked = ''] = Object.keys(input);
    if (asked === 'within' || asked === 'wrapped') {
        const known = asked === 'within' ? ['middle', 'mark'] : ['whole'];
        const given = fields(fields(input, [asked])[asked], ['columns', 'texts', ...known]);
        const most = number(given['columns']);
        const mark = given['mark'];
        const cut = {
            middle: given['middle'] === true,
            ...(mark === undefined ? {} : { mark: text(mark) }),
        };
        const whole = given['whole'] === true;
        return answers(given['texts'], (one) =>
            asked === 'within' ? shownWithin(one, most, cut) : wrapped(one, most, { whole }),
        );
    }
    const show = EACH.get(asked);
    const given = fields(input, show === undefined ? [] : [asked]);
    return answers(given[asked], show ?? shown);
}
