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
export class ModuleRequired extends Error {
    readonly kind = 'module_required';
    /** The engine whose module is required. */
    readonly engine: string;

    constructor(engine: string, why: string) {
        super(`the module is required for ${engine}, and ${why}`);
        this.name = 'ModuleRequired';
        this.engine = engine;
    }
}

/**
 * The hand-off of the package that carries `engine` at `version`, which asks the module for the
 * functions `exported`.
 *
 * A module is used only where it carries the engine at the package's own version, since one of
 * another version may answer otherwise.
 */
export function handoff<M>(
    engine: string,
    version: string,
    exported: readonly string[],
): Handoff<M> {
    // The module in use, or why there is none: never both, and never neither.
    let state: { readonly held: M } | { readonly why: string } = { why: 'no module was given' };
    // The last call made: a call that finds another in its place knows a later one was made.
    let last: object | undefined;
    let required = false;

    const refusal = (given: unknown): string | undefined => {
        if ((typeof given !== 'object' && typeof given !== 'function') || given === null) {
            return 'what was given is no module';
        }
        const candidate = given as Readonly<Record<string, unknown>>;
        const missing = ['versions', ...exported].find(
            (name) => typeof candidate[name] !== 'function',
        );
        if (missing !== undefined) {
            return `the module exports no ${missing}: it is not started, or was built without ${engine}`;
        }
        const versions = JSON.parse((candidate['versions'] as () => string)()) as Readonly<
            Record<string, unknown>
        > | null;
        const theirs = versions?.[engine];
        if (typeof theirs !== 'string') {
            return `the module names no version of ${engine}`;
        }
        return theirs === version
            ? undefined
            : `the module carries ${engine} ${theirs}, and this package is ${version}`;
    };

    // Whether `given` is used, or nothing where a later call overtook this one.
    const taking = async (given: unknown): Promise<boolean | undefined> => {
        const call = {};
        last = call;
        let module: unknown;
        let refused: string | undefined;
        try {
            module = await given;
            refused = refusal(module);
        } catch {
            // What it failed with is not repeated: it is the caller's promise, to catch and to
            // log, and nobody knows what its error names.
            refused = 'the module could not be loaded, or could not say its versions';
        }
        if (call !== last) {
            return undefined;
        }
        state = refused === undefined ? { held: module as M } : { why: refused };
        return refused === undefined;
    };

    return {
        use: async (given) => (await taking(given)) ?? false,
        async require(given) {
            required = true;
            const used = await taking(given);
            if (used === undefined) {
                throw new ModuleRequired(engine, 'a later call was made in its place');
            }
            if ('why' in state) {
                throw new ModuleRequired(engine, state.why);
            }
        },
        module() {
            if ('held' in state) {
                return state.held;
            }
            if (required) {
                throw new ModuleRequired(engine, state.why);
            }
            return undefined;
        },
        required: () => required,
        whyNot: () => ('why' in state ? state.why : undefined),
    };
}
