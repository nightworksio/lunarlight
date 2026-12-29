// The bounds a message and a `Plural-Forms` header are held to, which an error names.

/** How many messages within each other are read. */
export const MOST_DEPTH = 32;

/**
 * How many times one message calls the application's functions, to format a value or to select by
 * one: a call past it is not made, and is an error of its own. No message a translator writes
 * calls them as often, and a host asked each call across a boundary that cannot call back writes
 * the message once for each one.
 */
export const MOST_CALLS = 64;

/**
 * The longest value of a `Plural-Forms` header that is read, in bytes: the room the largest
 * expression takes as it is written, so that what is read from a text without a space is written as
 * a text that is read too. No node is written in more than 20 bytes, the digits of the largest
 * number, which is 5120 for the most nodes, and `nplurals=N; plural=` with the `;` at the end is 20
 * more.
 */
export const MOST_FORMS_BYTES = 5140;
/** The most nodes an expression may have: each `n`, number and operator is one, and a parenthesis none. */
export const MOST_NODES = 256;
/** The most parentheses, `!` and `?` that may be open at once while an expression is read. */
export const MOST_OPEN = 32;
/** The most forms there may be: one for each category of CLDR. */
export const MOST_FORMS = 6;
/** How deep a node may be and still be evaluated, the root being 1 deep: gettext's own `EVAL_MAXDEPTH`. */
export const EVALUATED_DEPTH = 100;
