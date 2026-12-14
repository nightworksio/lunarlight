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
    /** The module in use, or nothing where the package's own code answers. */
    readonly module: () => M | undefined;
    /** Why no module is in use, in words for a log, or nothing where one is. */
    readonly whyNot: () => string | undefined;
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
    let held: M | undefined;
    let why: string | undefined = 'no module was given';
    // The last call made: a call that finds another in its place knows a later one was made.
    let last: object | undefined;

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

    return {
        async use(given) {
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
                return false;
            }
            why = refused;
            held = refused === undefined ? (module as M) : undefined;
            return refused === undefined;
        },
        module: () => held,
        whyNot: () => why,
    };
}
