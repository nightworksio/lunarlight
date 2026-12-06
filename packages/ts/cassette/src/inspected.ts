// How Node's inspector shows a type that holds what may be a credential.

/** What Node's inspector is handed to inspect what a hook answers. */
type Inspect = (value: unknown, options: object) => string;

/**
 * Makes what Node's inspector prints for an instance of `type` its `name` and what `view` makes of
 * it, in place of what it holds. A type here keeps its URL, its headers and its bytes in private
 * fields, which nothing that walks an object's properties reaches, the inspector told to pass over
 * the hook among them. So the hook is what decides what a log of one shows.
 *
 * It is set on the prototype rather than written in the class, since a declaration file cannot
 * name a member whose name is a symbol made at run time.
 */
export function inspectedAs<T>(
    type: { readonly prototype: T },
    name: string,
    view: (value: T) => object,
): void {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(this: T, _depth: number, options: object, inspect: Inspect): string {
            return `${name} ${inspect(view(this), options)}`;
        },
    });
}
