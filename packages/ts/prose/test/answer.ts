import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import { type Kind, THRESHOLDS, type Thresholds, kind } from '../src/index.ts';

/** What `kind` is, as a vector writes it: its name, with its style or what it writes after a colon. */
export function written(kind: Kind): string {
    if (kind.name === 'identifier') {
        return `${kind.name}:${kind.style}`;
    }
    return kind.name === 'pattern' ? `${kind.name}:${kind.pattern}` : kind.name;
}

/** The default thresholds, with those a vector sets. */
function thresholdsOf(given: unknown): Thresholds {
    const set = fields(given ?? {}, ['least_letters', 'least_words', 'least_letter_share']);
    return {
        leastLetters: number(set['least_letters'] ?? THRESHOLDS.leastLetters),
        leastWords: number(set['least_words'] ?? THRESHOLDS.leastWords),
        leastLetterShare: number(set['least_letter_share'] ?? THRESHOLDS.leastLetterShare),
    };
}

/** The text a vector builds: every piece, `[piece, times]`, that many times over, in order. */
function builtOf(pieces: unknown): string {
    return list(pieces)
        .map((piece) => {
            const [repeated, times] = list(piece);
            return text(repeated).repeat(number(times));
        })
        .join('');
}

/**
 * What a vector asks: what each of its texts is. A vector holds `texts`, answered under each
 * text, or `built`, texts written as their pieces and answered in their order, and may set
 * `thresholds` beside either.
 */
export function answer(input: Fields): unknown {
    const asked = fields(input, ['texts', 'built', 'thresholds']);
    const thresholds = thresholdsOf(asked['thresholds']);
    const is = (one: string): string => written(kind(one, thresholds));
    if ((asked['texts'] === undefined) === (asked['built'] === undefined)) {
        throw new TypeError('a vector holds `texts` or `built`, and not both');
    }
    if (asked['built'] !== undefined) {
        return list(asked['built']).map((pieces) => is(builtOf(pieces)));
    }
    return Object.fromEntries(
        list(asked['texts'])
            .map(text)
            .map((one) => [one, is(one)]),
    );
}
