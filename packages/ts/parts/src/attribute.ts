// What an element is to have, as values.

/**
 * The attributes a part has a say in: each with its value, or `undefined` where the element is not
 * to have it, so that whoever puts them on an element needs to remember nothing.
 */
export type Attributes = Readonly<Record<string, string | undefined>>;

/**
 * The `id` of what is known by `key` within the element `of`. A key may hold anything, and an `id`
 * no white space, so all but ASCII's letters and digits and `-` are written as their code point
 * between two `_`, and two keys never share an `id`.
 */
export function id(of: string, key: string): string {
    const escaped = Array.from(key, (one) =>
        /[A-Za-z\d-]/.test(one) ? one : `_${Number(one.codePointAt(0)).toString(16)}_`,
    );
    return `${of}-${escaped.join('')}`;
}
