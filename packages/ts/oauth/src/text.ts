// Text as every implementation reads it.

/**
 * `text` without the run of `character` at its end, read a character at a time from the end, where
 * a pattern anchored at the end would be tried again from every character of a long run.
 */
export function trimmedEnd(text: string, character: string): string {
    let end = text.length;
    while (text.charAt(end - 1) === character) {
        end -= 1;
    }
    return text.slice(0, end);
}
