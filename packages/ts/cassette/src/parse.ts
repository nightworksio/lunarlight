import { jsonTree } from '@nightworksio/lunarlight-shared';

/**
 * The value the JSON `text` holds, or nothing where it is none: also where it nests deeper than
 * the Rust reader reads, holds a number no double holds, or escapes half of a character. Every
 * reader of the format refuses those alike.
 */
export function parsed(text: string): { readonly value: unknown } | undefined {
    const read = jsonTree(text);
    return read === undefined ? undefined : { value: read[0] };
}
