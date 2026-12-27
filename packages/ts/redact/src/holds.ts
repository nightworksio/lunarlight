// Whether a name alone says that what is under it is to be removed.

import { type Keys, listed, position } from './keys.ts';
import { holdsKeyBy } from './wasm.ts';

/**
 * Whether one of `keys` is `name`: whether that name alone says that what is under it is to be
 * removed, compared as a redactor of them compares a key of a document.
 *
 * For a program that decides by a name before it has a value: which field of a form is masked, which
 * setting a page does not show. The value is not asked, so a name a redactor sometimes leaves is held
 * all the same, as `PWD` is, which is also where a shell is.
 *
 * ```ts
 * holdsKey({ sets: ['credentials'] }, 'DB_PASSWORD'); // true
 * holdsKey({ sets: ['credentials'] }, 'max_tokens'); // false
 * ```
 */
export function holdsKey(keys: Keys, name: string): boolean {
    return holdsKeyBy(keys, name) ?? position(listed(keys), name) >= 0;
}
