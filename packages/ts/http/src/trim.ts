// A text without the characters around it, read a character at a time from each end: a pattern
// anchored at the end, such as `/[ \t]+$/`, would be tried again from every character of a long
// run, and a header is a stranger's text.

/**
 * `text` without the characters `one` matches at either end. `one` matches a single character,
 * and is neither global nor sticky.
 */
export function trimmed(text: string, one: RegExp): string {
    let start = 0;
    while (one.test(text.charAt(start))) {
        start += 1;
    }
    return trimmedEnd(text.slice(start), one);
}

/** `text` without the characters `one` matches at its end, as {@link trimmed} reads them. */
export function trimmedEnd(text: string, one: RegExp): string {
    let end = text.length;
    while (one.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(0, end);
}
