// How Node's inspector shows a type that holds what a text says.

/** What Node's inspector is handed to inspect what a hook answers. */
type Inspect = (value: unknown, options: object) => string;

/**
 * Makes what Node's inspector prints for an instance of `type` its `name` and its JSON, which says
 * where a value is and what kind it is, and never what it says: a text read as JSON may be a
 * token response, and a log of one would show the token.
 *
 * It is set on the prototype rather than written in the class, since a declaration file cannot
 * name a member whose name is a symbol made at run time.
 */
export function shownAsJson(
    type: { readonly prototype: { toJSON(): object } },
    name: string,
): void {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(
            this: { toJSON(): object },
            _depth: number,
            options: object,
            inspect: Inspect,
        ): string {
            return `${name} ${inspect(this.toJSON(), options)}`;
        },
    });
}
