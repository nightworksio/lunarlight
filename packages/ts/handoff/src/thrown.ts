/**
 * What a package throws for a module's error of `kind`, whose message is `said`, or nothing where
 * the kind is none of the package's.
 */
export type Own = (kind: string, said: string) => unknown;

/**
 * What the package's own code throws for what the module threw.
 *
 * The module's errors carry the kind they have in every language. One of the kind `request` says
 * that what was handed over could not be read, which is the caller's mistake and a `TypeError`.
 * Every other kind is the package's to name with `own`, and what has no kind, or one the package
 * does not know, is the error as it was thrown.
 */
export function translated(error: unknown, own: Own): unknown {
    const thrown = error as { readonly kind?: unknown; readonly message?: unknown } | null;
    const kind = thrown?.kind;
    if (typeof kind !== 'string') {
        return error;
    }
    const said = String(thrown?.message);
    return kind === 'request' ? new TypeError(said) : (own(kind, said) ?? error);
}

/** What `call` answers, or what the package's own code throws for what the module threw. */
export function through<T>(call: () => T, own: Own): T {
    try {
        return call();
    } catch (error) {
        throw translated(error, own);
    }
}
