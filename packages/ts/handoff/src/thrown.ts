/**
 * What a module's error says beside its message, each text by its name, as `timing` names which
 * time of a delivery is refused. The module writes every value as a text.
 */
export type Detail = Readonly<Record<string, string>>;

/**
 * What a package throws for a module's error of `kind`, whose message is `said` and whose detail is
 * `detail`, or nothing where the kind is none of the package's.
 */
export type Own = (kind: string, said: string, detail: Detail) => unknown;

/**
 * What the package's own code throws for what the module threw.
 *
 * The module's errors carry the kind they have in every language, and a detail of what else they
 * say, by name. One of the kind `request` says that what was handed over could not be read, which
 * is the caller's mistake and a `TypeError`. Every other kind is the package's to name with `own`,
 * and what has no kind, or one the package does not know, is the error as it was thrown.
 */
export function translated(error: unknown, own: Own): unknown {
    // What was thrown may be anything, `null` among it, which has no kind.
    const { kind, message, detail } = Object(error) as {
        readonly kind?: unknown;
        readonly message?: unknown;
        readonly detail?: Detail;
    };
    if (typeof kind !== 'string') {
        return error;
    }
    const said = String(message);
    // An error with no detail says nothing beside its message.
    return kind === 'request' ? new TypeError(said) : (own(kind, said, { ...detail }) ?? error);
}

/** What `call` answers, or what the package's own code throws for what the module threw. */
export function through<T>(call: () => T, own: Own): T {
    try {
        return call();
    } catch (error) {
        throw translated(error, own);
    }
}
