// A name of code, and the style it is written in.

import { words } from '@nightworksio/lunarlight-named';

import { ALNUM, LETTERS, LOWER, UPPER, among, holdsAny, madeOf } from './written.ts';

/**
 * The style an identifier is written in: `snake` (`user_id`), `screaming` (`USER_ID`), `kebab`
 * (`user-id`), `camel` (`userId`), `pascal` (`UserId`) or `dotted` (`auth.failed`, names with a
 * dot between them, as the key of a message or a setting is written).
 */
export type Style = 'snake' | 'screaming' | 'kebab' | 'camel' | 'pascal' | 'dotted';

/**
 * The style `text` is written in, where it is an identifier.
 *
 * An identifier is ASCII letters, digits, `_` and `-`, from a letter or an underscore, with a
 * letter in it; or two or more of those with a dot between each two. One word alone, `save`,
 * `Save` or `SAVE`, is a word: a style is told by what joins two words. So an underscore makes
 * snake or SCREAMING case, a hyphen kebab case, and a change of case camel or Pascal case, where
 * the named package finds two words or more.
 *
 * A brand written as an identifier is one here: `JavaScript` is Pascal case and `iPhone` is camel
 * case.
 */
export function style(text: string): Style | undefined {
    if (text.includes('.')) {
        return text.split('.').every(isSegment) ? 'dotted' : undefined;
    }
    if (!isSegment(text) || !holdsAny(LETTERS, text)) {
        return undefined;
    }
    const [capitals, smalls] = [holdsAny(UPPER, text), holdsAny(LOWER, text)];
    const [underscore, hyphen] = [text.includes('_'), text.includes('-')];
    if (underscore && !hyphen && !(capitals && smalls)) {
        return capitals ? 'screaming' : 'snake';
    }
    // No hyphen is first, as no segment starts with one, and none is last or beside another.
    if (hyphen && !underscore && !capitals && !text.split('-').includes('')) {
        return 'kebab';
    }
    if (underscore || hyphen || words(text).length < 2) {
        return undefined;
    }
    return among(LOWER, text[0]) ? 'camel' : 'pascal';
}

/**
 * Whether `segment` is a letter or an underscore, then letters, digits, underscores and hyphens,
 * all ASCII's.
 */
function isSegment(segment: string): boolean {
    return among(`${LETTERS}_`, segment[0]) && madeOf(`${ALNUM}_-`, segment);
}
