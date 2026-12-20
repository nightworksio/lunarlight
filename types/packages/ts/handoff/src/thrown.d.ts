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
 * The kind of a call that broke off where the module panicked, which no engine does on purpose: a
 * fault of the library, never the caller's, as every language names it.
 */
export declare const FAULT = "fault";
/**
 * What a package throws for a fault of the module, a `fault` in every language. Its message quotes
 * nothing the panic said, as the other bindings' does not.
 */
export declare class Fault extends Error {
    readonly kind: typeof FAULT;
    constructor();
}
/**
 * What the package's own code throws for what the module threw.
 *
 * The module's errors carry the kind they have in every language, and a detail of what else they
 * say, by name. One of the kind `request` says that what was handed over could not be read, which
 * is the caller's mistake and a `TypeError`. Every other kind is the package's to name with `own`,
 * and what has no kind, or one the package does not know, is the error as it was thrown. A trap of
 * the module is a `fault`, which the package may name with `own` and is a `Fault` otherwise.
 */
export declare function translated(error: unknown, own: Own): unknown;
/** What `call` answers, or what the package's own code throws for what the module threw. */
export declare function through<T>(call: () => T, own: Own): T;
