// How Node's inspector shows a type that holds a credential.

/** What Node's inspector is handed to inspect what a hook answers. */
type Inspect = (value: unknown, options: object) => string;

/**
 * Makes what Node's inspector prints for an instance of `type` its `name` and its JSON, in which
 * every credential is a redaction. A type here holds its credentials as secrets, so its JSON is
 * what a log of it may show, and the inspector shows the same.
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
