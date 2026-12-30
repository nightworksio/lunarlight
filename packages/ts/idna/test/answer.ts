// What this package answers for a case, here and inside workerd: whether UTS #46 gives each name
// back as it is written, whether each label is a U-label, and the U-label each A-label writes.

import { points } from '@nightworksio/lunarlight-shared';

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { aLabel, keptAsAscii, uLabel } from '../src/index.ts';

/** What the package says of the `names`, the `labels` and the `written` of a case. */
export function answer(input: Fields): unknown {
    const { names, labels, written } = fields(input, ['names', 'labels', 'written']);
    return {
        kept: list(names).map((name) => keptAsAscii(text(name))),
        labels: list(labels).map((label) => uLabel(points(text(label)))),
        written: list(written).map((label) => {
            const read = aLabel(text(label));
            return read === undefined ? null : String.fromCodePoint(...read);
        }),
    };
}
