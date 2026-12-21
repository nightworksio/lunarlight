/** The token at `at` of `text`, and where it ends; nothing where none is. */
export declare function tokenAt(text: string, at: number): readonly [string, number] | undefined;
/** Whether `text` is a token, whole. */
export declare function isToken(text: string): boolean;
/**
 * The first byte of `value` at which a header cannot carry it as it is written, or nothing where it
 * can: a byte that is not printable ASCII or a space, or a space at either end. A control character
 * would end the header early and start another, a byte past ASCII is read differently by each
 * stack, and a space at an end is trimmed by some and kept by others. Every character before the
 * first that is refused is one byte, so its place is its byte.
 */
export declare function unwrittenAt(value: string): number | undefined;
/**
 * The rest of a quoted string at `at` of `text`, after its opening quote, with each escaped
 * character taken as itself (section 5.6.4), and where its closing quote ends. Nothing where it is
 * not closed, or holds a control character other than a tab: what is not whole is not read. Its
 * closing quote is found a character at a time, an escape and the character it escapes as one,
 * where a pattern would be tried again from every character of a long string that is not closed.
 */
export declare function quotedAt(text: string, at: number): readonly [string, number] | undefined;
/**
 * The value of the parameter `name` among `parameters`, each a name in lower case and its value,
 * whatever the case of `name`, as the first that names it holds it.
 */
export declare function parameterIn<V>(parameters: readonly (readonly [string, V])[], name: string): V | undefined;
