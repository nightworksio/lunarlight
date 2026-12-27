// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A language tag, such as `nl-BE`, was longer than one is read.
 *
 * `locale.tag.too_long`
 */
export function tagTooLong(most: number | bigint): said.Message {
    return new said.Message('locale.tag.too_long', `the language tag is longer than ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/**
 * The bytes of a language tag were not text. UTF-8 is a name and stays as it is.
 *
 * `locale.tag.not_utf8`
 */
export function tagNotUtf8(): said.Message {
    return new said.Message('locale.tag.not_utf8', 'the language tag is not UTF-8');
}

/**
 * The subtag is a part of a language tag, such as `BE` of `nl-BE`, that stands where no such part may.
 *
 * `locale.tag.malformed`
 */
export function tagMalformed(subtag: string): said.Message {
    return new said.Message('locale.tag.malformed', `${said.quoted(subtag)} cannot be where it is in a language tag`, [
        said.privately('subtag', said.text(subtag)),
    ]);
}

/**
 * The subtag is a part of a language tag that is there two times.
 *
 * `locale.tag.repeated`
 */
export function tagRepeated(subtag: string): said.Message {
    return new said.Message('locale.tag.repeated', `${said.quoted(subtag)} is in the language tag twice`, [
        said.privately('subtag', said.text(subtag)),
    ]);
}

/**
 * The registry is the list of every part a language tag may have, kept by IANA.
 *
 * `locale.tag.unregistered`
 */
export function tagUnregistered(subtag: string): said.Message {
    return new said.Message('locale.tag.unregistered', `${said.quoted(subtag)} is not in the registry of language subtags`, [
        said.privately('subtag', said.text(subtag)),
    ]);
}

/**
 * A language was read or written as another system spells it, such as `de_DE@euro`, and the part has no place in one of the two.
 *
 * `locale.tag.unspellable`
 */
export function tagUnspellable(part: string): said.Message {
    return new said.Message('locale.tag.unspellable', `${said.quoted(part)} cannot be said both in a language tag and in that spelling`, [
        said.privately('part', said.text(part)),
    ]);
}

/**
 * A script is how a language is written, such as Latin, and a region where it is spoken.
 *
 * `locale.tag.no_likely_subtags`
 */
export function tagNoLikelySubtags(language: string): said.Message {
    return new said.Message('locale.tag.no_likely_subtags', `no script or region is known to be likely for ${said.quoted(language)}`, [
        said.privately('language', said.text(language)),
    ]);
}
