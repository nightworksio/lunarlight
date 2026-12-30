// A path written back from what a glob's wildcards took, some slots given new values: the file
// found as `docs/en/a/b.md` by `docs/{locale}/**`, written for another language as
// `docs/nl/a/b.md`.

import { byteLength, isWhite } from '@nightworksio/lunarlight-shared';

import type { Captures } from './captures.ts';
import { SLASH } from './class.ts';
import { GlobError } from './error.ts';
import { type Read, type Token, inWord } from './tokens.ts';

/**
 * `text`, where a wildcard within a segment may take it: over paths, it holds no `/`.
 *
 * @throws {GlobError} `slash` where it holds one over paths
 */
function within(text: string, segments: boolean): string {
    if (segments && text.includes(SLASH)) {
        throw new GlobError('slash');
    }
    return text;
}

/**
 * What a slot writes: `text`, which a slot is to take within its bound of `slot` bytes.
 *
 * @throws {GlobError} `slash` where it leaves its segment, and `slot_too_long` past its bound
 */
function slotWrites(text: string, segments: boolean, slot: number): string {
    const kept = within(text, segments);
    const length = byteLength(kept);
    if (length > slot) {
        throw new GlobError('slot_too_long', length, slot);
    }
    return kept;
}

/**
 * What a word writes: `value`, which a word is to take whole, a character at least and no white
 * space; whether it ends where it is written is asked once the whole path is.
 *
 * @throws {GlobError} `unfilled` where it has no value, `slash` where it leaves its segment, and
 * `untaken` where a word cannot take it
 */
function wordWrites(value: string | undefined, segments: boolean): string {
    if (value === undefined) {
        throw new GlobError('unfilled');
    }
    const text = within(value, segments);
    if (text === '' || Array.from(text).some((character) => isWhite(character))) {
        throw new GlobError('untaken');
    }
    return text;
}

/**
 * Holds `taken` to what a `?` or a class, `token`, takes: one character, which a class takes.
 *
 * @throws {GlobError} `unfilled` where it took nothing, `slash` where it leaves its segment, and
 * `untaken` where it is no one character the token takes
 */
function oneTakes(token: Token, taken: string | undefined, segments: boolean): void {
    if (taken === undefined) {
        throw new GlobError('unfilled');
    }
    const [one, ...more] = within(taken, segments);
    if (
        one === undefined ||
        more.length > 0 ||
        (token.kind === 'class' && !token.class.takes(one, segments))
    ) {
        throw new GlobError('untaken');
    }
}

/**
 * Holds each word of `written` to its end, where no character a word takes may follow it. Each
 * character that ends a word is one code unit, so the one after each of `words` says.
 *
 * @throws {GlobError} `untaken` where one does
 */
function wordsEnd(written: string, words: readonly number[], segments: boolean): void {
    for (const end of words) {
        const after = written[end];
        if (after !== undefined && inWord(after, segments)) {
            throw new GlobError('untaken');
        }
    }
}

/**
 * @internal The path `read` matches whose wildcards take what `captures` took, each slot named in
 * `values` taking its value instead, before it is held below its root.
 *
 * @throws {GlobError} at the first wildcard that cannot be written, as {@link Glob.fill} says
 */
export function filled(
    read: Read,
    captures: Captures,
    values: Readonly<Record<string, string>>,
): string {
    const { tokens, segments, slot } = read;
    const kept = Array.from(captures, ({ text }) => text);
    const given = new Map(Object.entries(values));
    let written = '';
    // Where each word ends in the path written, which no character a word takes may follow.
    const words: number[] = [];
    let wildcard = 0;
    let at = 0;
    for (let token = tokens[at]; token !== undefined; token = tokens[at]) {
        at += 1;
        if (token.kind === 'char') {
            written += token.character;
            continue;
        }
        const taken = kept[wildcard];
        wildcard += 1;
        let text = taken ?? '';
        switch (token.kind) {
            case 'slot':
                text = slotWrites(given.get(token.name) ?? text, segments, slot);
                break;
            case 'word':
                text = wordWrites(given.get(token.name) ?? taken, segments);
                words.push(written.length + text.length);
                break;
            case 'skip':
                if (text !== '' && !text.endsWith(SLASH)) {
                    throw new GlobError('untaken');
                }
                at = token.past;
                break;
            case 'star':
                within(text, segments);
                break;
            case 'one':
            case 'class':
                oneTakes(token, taken, segments);
                break;
            default:
        }
        written += text;
    }
    wordsEnd(written, words, segments);
    return written;
}
