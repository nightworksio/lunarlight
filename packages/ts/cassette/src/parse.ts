/**
 * The deepest a document nests, in lists and objects, that is read. JSON.parse has no limit of its
 * own, and the Rust reader stops before the 128th level.
 */
const DEEPEST = 127;

/** A lone surrogate, which a JSON string may escape and no text holds. */
const LONE = /\p{Cs}/u;

/**
 * The value the JSON `text` holds, or nothing where it is none: also where it nests deeper than
 * {@link DEEPEST}, holds a number no double holds, or escapes half of a character. Every reader of
 * the format refuses those alike.
 */
export function parsed(text: string): { readonly value: unknown } | undefined {
    try {
        const value: unknown = JSON.parse(text);
        return sound(value, 0) ? { value } : undefined;
    } catch {
        return undefined;
    }
}

function sound(value: unknown, depth: number): boolean {
    if (typeof value === 'string') {
        return !LONE.test(value);
    }
    if (typeof value === 'number') {
        return Number.isFinite(value);
    }
    if (typeof value !== 'object' || value === null) {
        return true;
    }
    const entries = Array.isArray(value) ? value.entries() : Object.entries(value);
    return (
        depth < DEEPEST &&
        [...entries].every(
            ([key, held]: [unknown, unknown]) => !LONE.test(String(key)) && sound(held, depth + 1),
        )
    );
}

/** A space JSON allows around a value. */
const SPACE = /[ \t\n\r]/u;

/**
 * `text` without the spaces JSON allows around a value. Each end is read a character at a time,
 * where a pattern anchored at the end would be tried again from every character of a long run.
 */
export function trimmed(text: string): string {
    let start = 0;
    while (SPACE.test(text.charAt(start))) {
        start += 1;
    }
    let end = text.length;
    while (SPACE.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(start, end);
}
