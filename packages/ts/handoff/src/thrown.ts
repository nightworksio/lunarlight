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
export const FAULT = 'fault';

/**
 * What a package throws for a fault of the module, a `fault` in every language. Its message quotes
 * nothing the panic said, as the other bindings' does not.
 */
export class Fault extends Error {
    readonly kind: typeof FAULT = FAULT;

    constructor() {
        super('the library broke off where it panicked');
        this.name = 'Fault';
    }
}

/** What every module exports: which engines it carries, each with its version, as JSON. */
export interface Exports {
    readonly versions: () => string;
}

/** Why a module that broke off answers nothing, in words for a log. */
export const BROKEN =
    'the module broke off where it panicked: it answers nothing until started anew';

/**
 * The modules that broke off, each by its `versions`, which one start of a module has one of: the
 * packages that were handed the same module each hold it, and some of them a copy of its exports.
 */
const broken = new WeakSet<Exports['versions']>();

/** Whether `module` broke off in a call of any package. */
export function isBroken(module: Exports): boolean {
    return broken.has(module.versions);
}

/**
 * Whether `error` is the trap of a WebAssembly module: what a panic of the module comes to, since
 * the module is built to abort rather than unwind, or a stack that ran out within it. Every runtime
 * names a trap's class `RuntimeError`, as `WebAssembly.RuntimeError` is. A stack that ran out is a
 * `RangeError` of V8's and JavaScriptCore's, told from any other by its words, and an
 * `InternalError` of SpiderMonkey's.
 */
function trapped(error: unknown): boolean {
    return (
        error instanceof Error &&
        (error.name === 'RuntimeError' ||
            error.name === 'InternalError' ||
            (error.name === 'RangeError' && error.message.includes('call stack size exceeded')))
    );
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
export function translated(error: unknown, own: Own): unknown {
    if (trapped(error) || error instanceof Fault) {
        const fault = new Fault();
        return own(FAULT, fault.message, {}) ?? fault;
    }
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

/**
 * What `call` asks of `module`, unless the module broke off before. A call that broke off left the
 * module's memory half written and its borrows taken, so what it answered next could be wrong with
 * nothing to show it: a redactor's among them, which lets a secret through.
 */
function asked<T>(module: Exports, call: () => T): T {
    if (isBroken(module)) {
        throw new Fault();
    }
    return call();
}

/** What the package's own code throws for `error`, which `module` threw, and is kept as broken by. */
function caught(module: Exports, error: unknown, own: Own): unknown {
    if (trapped(error)) {
        broken.add(module.versions);
    }
    return translated(error, own);
}

/**
 * What `call` asks of `module`, a function of it or a method of an object it gave, or what the
 * package's own code throws for what the module threw. Every call into a module goes through this or
 * {@link settled}: from the first that breaks off, each is a `fault` and reaches the module no more.
 */
export function through<T>(module: Exports, call: () => T, own: Own): T {
    try {
        return asked(module, call);
    } catch (error) {
        throw caught(module, error, own);
    }
}

/** As {@link through}, where the module may answer with a promise. */
export async function settled<T>(
    module: Exports,
    call: () => T | Promise<T>,
    own: Own,
): Promise<T> {
    try {
        return await asked(module, call);
    } catch (error) {
        throw caught(module, error, own);
    }
}
