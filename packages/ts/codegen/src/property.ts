// A property's name, as TypeScript and JavaScript write one, as the Rust crate writes it.

import { literal, type Style } from './literal.ts';
import { isReserved } from './reserved.ts';

/** A name written bare: ASCII letters, digits, `_` and `$`, of which the first is no digit. */
const BARE = /^[A-Za-z_$][A-Za-z0-9_$]*$/u;

/**
 * `name` as the name of a property of TypeScript or JavaScript, where an object, an interface, a
 * type or a class names a member: bare where the name is one both read as itself, and otherwise as
 * a string literal in `style`, which is the same name.
 *
 * - A name of ASCII letters, digits, `_` and `$` that no digit starts is written bare. A word the
 *   language keeps is too: a property may be named by any `IdentifierName`, so `class`, `default`
 *   and `new` are names here.
 * - A name beyond ASCII is quoted, though the grammar would read many bare. Which letters it reads
 *   depends on the version of Unicode a compiler was built with, and it reads a zero-width joiner
 *   in a name, which nobody sees.
 * - A name of digits is quoted. Bare it is a number, and a number names the property its value is
 *   spelled as: `1.0` is `1`, `0x10` is `16`, and `9007199254740993` is the number beside it.
 * - `__proto__`, `constructor` and `prototype` are written as a computed name, `["__proto__"]`. In
 *   an object literal `__proto__: v` sets the prototype and makes no property, quoted or not
 *   (ECMAScript, Annex B.3.1), and in a class `constructor` is the constructor either way; between
 *   brackets each is the name alone. A class has no static member called `prototype`, however it
 *   is written.
 *
 * ```ts
 * property('userId'); // 'userId'
 * property('class'); // 'class'
 * property('user-id'); // '"user-id"'
 * property('__proto__'); // '["__proto__"]'
 * ```
 */
export function property(name: string, style: Style = {}): string {
    const quoted = literal('typescript', name, style);
    if (isReserved('typescript', name, 'member')) {
        return `[${quoted}]`;
    }
    return BARE.test(name) ? name : quoted;
}
