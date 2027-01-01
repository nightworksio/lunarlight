import { BROKEN, type Exports, isBroken } from './thrown.ts';

/**
 * Takes `given`, the module's exports or a promise of them, and answers whether the package uses it
 * from now on.
 *
 * The call made last decides, whichever settles first: a call that a later one overtook answers
 * `false` and changes nothing. Until the last call settles, the choice in place stays. A module
 * that is refused puts the package's own code back.
 *
 * With `required`, it is a {@link RequireWasm}: a module that is refused rejects with a
 * {@link ModuleRequired}, and the package's own code never answers from then on.
 */
export type UseWasm = (
    given: unknown,
    options?: { readonly required?: boolean },
) => Promise<boolean>;

/**
 * Takes `given` as a {@link UseWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a {@link ModuleRequired}, and so does every later call that finds none in use,
 * so the package's own code never answers in its place. The requirement stays for as long as the
 * package is loaded, whatever is given after.
 */
export type RequireWasm = (given: unknown) => Promise<void>;

/**
 * Says why no module answers, in words for a log, or nothing where one does. A module that broke
 * off is in use and answers nothing, and this says so.
 */
export type WhyNot = () => string | undefined;

/** The module a package was given, and why it has none: the same few calls in every package. */
export interface Handoff<M extends Exports> {
    /** Takes a module. */
    readonly useWasm: UseWasm;
    /** Takes a module, and requires one from then on. */
    readonly requireWasm: RequireWasm;
    /** Why no module answers. */
    readonly whyNot: WhyNot;
    /**
     * The module in use, or nothing where the package's own code answers. One that broke off is in
     * use still, and what is asked of it through `through` or `settled` is a `Fault`.
     *
     * @throws {@link ModuleRequired} where a module is required and none is in use.
     */
    readonly module: () => M | undefined;
    /** Whether a module is required, so that the package's own code never answers. */
    readonly required: () => boolean;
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
 * another version may answer otherwise. One that broke off is refused, whoever asked it then: its
 * memory is as the panic left it.
 */
export function handoff<M extends Exports>(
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
        if (isBroken(candidate as unknown as Exports)) {
            return BROKEN;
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

    const requireWasm = async (given: unknown): Promise<void> => {
        required = true;
        const used = await taking(given);
        if (used === undefined) {
            throw new ModuleRequired(engine, 'a later call was made in its place');
        }
        if ('why' in state) {
            throw new ModuleRequired(engine, state.why);
        }
    };

    return {
        async useWasm(given, options) {
            if (options?.required === true) {
                await requireWasm(given);
                return true;
            }
            return (await taking(given)) ?? false;
        },
        requireWasm,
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
        whyNot() {
            if ('why' in state) {
                return state.why;
            }
            return isBroken(state.held) ? BROKEN : undefined;
        },
    };
}
