/** The module a package was given, and why it has none. */
export interface Handoff<M> {
    /**
     * Takes `given`, the module's exports or a promise of them, and answers whether the package
     * uses it from now on.
     *
     * The call made last decides, whichever settles first: a call that a later one overtook
     * answers `false` and changes nothing. Until the last call settles, the choice in place stays.
     * A module that is refused puts the package's own code back.
     */
    readonly use: (given: unknown) => Promise<boolean>;
    /**
     * Takes `given` as `use` does, and from now on requires a module: where it is refused, this
     * rejects with a {@link ModuleRequired}, and so does every later call of `module` that finds
     * none in use, so the package's own code never answers in its place. The requirement stays for
     * as long as the package is loaded, whatever is given after.
     */
    readonly require: (given: unknown) => Promise<void>;
    /**
     * The module in use, or nothing where the package's own code answers.
     *
     * @throws {@link ModuleRequired} where a module is required and none is in use.
     */
    readonly module: () => M | undefined;
    /** Whether a module is required, so that the package's own code never answers. */
    readonly required: () => boolean;
    /** Why no module is in use, in words for a log, or nothing where one is. */
    readonly whyNot: () => string | undefined;
}
/**
 * What a call of a package throws where it requires the module and has none in use: the package's
 * own code does not answer in its place. Its `kind` is `module_required`, and its message says
 * which engine and why no module is in use.
 */
export declare class ModuleRequired extends Error {
    readonly kind = "module_required";
    /** The engine whose module is required. */
    readonly engine: string;
    constructor(engine: string, why: string);
}
/**
 * The hand-off of the package that carries `engine` at `version`, which asks the module for the
 * functions `exported`.
 *
 * A module is used only where it carries the engine at the package's own version, since one of
 * another version may answer otherwise.
 */
export declare function handoff<M>(engine: string, version: string, exported: readonly string[]): Handoff<M>;
