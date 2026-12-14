// A path written back from what a glob's wildcards took, some slots given new values: the file
// found as `docs/en/a/b.md` by `docs/{locale}/**`, written for another language as
// `docs/nl/a/b.md`.

import { byteLength } from '@nightworksio/lunarlight-bytes';

import type { Captures } from './captures.ts';
import { SLASH } from './class.ts';
import { GlobError } from './error.ts';
import type { Read } from './tokens.ts';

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
    // `text`, where a wildcard within a segment may take it: over paths, it holds no `/`.
    const within = (text: string) => {
        if (segments && text.includes(SLASH)) {
            throw new GlobError('slash');
        }
        return text;
    };
    let written = '';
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
            case 'slot': {
                text = within(given.get(token.name) ?? text);
                const length = byteLength(text);
                if (length > slot) {
                    throw new GlobError('slot_too_long', length, slot);
                }
                break;
            }
            case 'skip':
                if (text !== '' && !text.endsWith(SLASH)) {
                    throw new GlobError('untaken');
                }
                at = token.past;
                break;
            case 'star':
                within(text);
                break;
            case 'one':
            case 'class': {
                if (taken === undefined) {
                    throw new GlobError('unfilled');
                }
                const [one, ...more] = within(text);
                if (
                    one === undefined ||
                    more.length > 0 ||
                    (token.kind === 'class' && !token.class.takes(one, segments))
                ) {
                    throw new GlobError('untaken');
                }
                break;
            }
            default:
        }
        written += text;
    }
    return written;
}
