// What CLDR calls a language, in English and in that language, and the language a name is of, from
// `names.txt` in `data.ts`, whose lines the data README describes. Each line is taken apart the
// first time it is asked for, and kept.
import { lower } from '@nightworksio/lunarlight-bytes';

import { line } from './cldr.ts';
import { NAMES } from './data.ts';
import type { Tag } from './tag.ts';

/** The lines of the names, each taken apart once it is asked for. */
const taken = new Map<string, readonly string[]>();

/** The words of the line `kind` of the names, split where `between` is. */
function words(kind: string, between: string): readonly string[] {
    let found = taken.get(kind);
    if (found === undefined) {
        found = line(NAMES, kind).split(between);
        taken.set(kind, found);
    }
    return found;
}

/** What each character but ASCII folds to, where that is other characters. */
let folding: ReadonlyMap<string, string> | undefined;

/** The key of each name, English and own, by the name as it is folded. */
let byName: ReadonlyMap<string, string> | undefined;

/**
 * The name of the kind of the longest form of `tag`, which is canonical, that has one: its
 * language with its script and region, with its region, with its script, and alone.
 */
export function nameOf(kind: 'english' | 'own', tag: Tag): string | undefined {
    const { language, script, region } = tag;
    if (language === undefined) {
        return undefined;
    }
    const keys = words('keys', ' ');
    const names = words(kind, '|');
    const forms = [
        [script, region],
        [undefined, region],
        [script, undefined],
        [undefined, undefined],
    ];
    for (const form of forms) {
        const key = [language, ...form].filter((part) => part !== undefined).join('-');
        const name = names[keys.indexOf(key)];
        if (name !== undefined && name !== '') {
            return name;
        }
    }
    return undefined;
}

/** The key of the language `name` is the English or the own name of, matched as it is folded. */
export function keyNamed(name: string): string | undefined {
    if (byName === undefined) {
        const keys = words('keys', ' ');
        const found = new Map<string, string>();
        for (const kind of ['english', 'own']) {
            words(kind, '|').forEach((held, at) => {
                if (held !== '') {
                    found.set(folded(held), String(keys[at]));
                }
            });
        }
        byName = found;
    }
    const wanted = folded(name);
    return wanted === '' ? undefined : byName.get(wanted);
}

/**
 * `text` with its ASCII capitals as small letters and every other character folded as the table
 * says, or kept where the table does not hold it. Half a character, which no name has, is kept,
 * and so matches nothing.
 */
function folded(text: string): string {
    folding ??= new Map(
        words('fold', ' ').map((word): [string, string] => {
            const equals = word.indexOf('=');
            return [word.slice(0, equals), word.slice(equals + 1)];
        }),
    );
    let found = '';
    for (const character of text) {
        found +=
            character >= 'A' && character <= 'Z'
                ? lower(character)
                : (folding.get(character) ?? character);
    }
    return found;
}
