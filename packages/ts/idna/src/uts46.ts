// A name of ASCII as UTS #46 reads it, where its reading maps nothing: what the Rust crate's
// `to_ascii` checks of a name that is written as DNS writes one already.

import { fromPunycode, points, punycode } from '@nightworksio/lunarlight-bytes';

import { ACE, ascii, bidiDomain, joiners } from './label.ts';
import { normalized } from './normal.ts';
import { Tables } from './table.ts';

/**
 * Whether UTS #46 gives `name` back as it is written, read as a browser reads a URL's host, which
 * is the Rust crate's `to_ascii` by `Options::new()`: nontransitional, the Bidi rule and the
 * joiners' rules checked, and no rule of hyphens, of STD3's characters or of DNS's lengths.
 *
 * `name` is a host name as DNS writes it, in lower case and without the dot of its root: letters,
 * digits and hyphens in labels parted by dots. The mapping changes nothing of such a name, so what
 * is left of the reading is asked here: each label that starts with `xn--` writes, in Punycode, a
 * label UTS #46 takes and writes back the same, and the labels together meet the Bidi rule. A name
 * that holds anything else is one the mapping may change, which this does not read.
 */
export function keptAsAscii(name: string): boolean {
    const tables = Tables.get();
    const labels: number[][] = [];
    for (const label of name.split('.')) {
        if (!label.startsWith(ACE)) {
            labels.push(points(label));
            continue;
        }
        const encoded = label.slice(ACE.length);
        const written = fromPunycode(encoded);
        if (written === undefined || !valid(tables, written) || punycode(written) !== encoded) {
            return false;
        }
        labels.push(written);
    }
    return bidiDomain(labels);
}

/**
 * Whether `label`, which an A-label wrote, is one UTS #46 takes (section 4.1): it holds a
 * character past ASCII, is in Normalization Form C, does not itself start with `xn--`, begins with
 * no combining mark, holds only characters the mapping keeps, a deviation among them, and each
 * joiner where its rule takes it.
 */
function valid(tables: Tables, label: readonly number[]): boolean {
    const text = String.fromCodePoint(...label);
    return (
        !ascii(text) &&
        normalized(tables, label) &&
        !text.startsWith(ACE) &&
        !tables.marks.has(Number(label[0])) &&
        label.every((code) => tables.valid.has(code) || tables.deviations.has(code)) &&
        joiners(tables, label)
    );
}
