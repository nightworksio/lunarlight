import { type Random } from '../../bytes/src/index.ts';
import type { Standing } from './limits.ts';
import type { Carried, Sent } from './site.ts';
/**
 * The version of this package. A module is used only where it carries sessions at this version,
 * since one of another version may answer otherwise.
 */
export declare const VERSION = "0.0.0";
/** What this package asks of the module. Each request and each answer is JSON. */
export interface Module {
    readonly versions: () => string;
    readonly sessionDraw: (random: Uint8Array) => string;
    readonly sessionKey: (request: string, secrets: string[]) => string;
    readonly sessionStanding: (request: string) => string;
    readonly sessionCheck: (request: string, secrets: string[]) => string;
}
/**
 * Makes every session id be drawn and keyed, every session's standing worked out and every request
 * checked through the wasm module from now on, where it carries sessions at this package's version,
 * and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them. A module that is
 * missing, not started, built without `session` or of another version is refused, and the package's
 * own code is used, which answers the same: {@link whyNot} says which of those it was. The call made
 * last decides, whichever settles first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}: a module that is refused rejects with a
 * `ModuleRequired`, and the package's own code never answers from then on.
 */
export declare function useWasm(given: unknown, options?: {
    readonly required?: boolean;
}): Promise<boolean>;
/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a `ModuleRequired`, and so does every later call that finds none in use, so
 * that the package's own code never answers in the module's place. The requirement stays for as
 * long as the package is loaded, whatever is given after.
 */
export declare function requireWasm(given: unknown): Promise<void>;
/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export declare function whyNot(): string | undefined;
/**
 * The module a session's core is handed to, or nothing where the package's own code answers.
 * @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use.
 */
export declare function handed(): Module | undefined;
/** A new id's text drawn through the module, as `SessionId.draw` says. @internal */
export declare function drawn(asked: Module, count: number, random?: Random): string;
/** The key of the id `presented`, or the one `written` names, through the module. @internal */
export declare function keyed(asked: Module, request: {
    readonly presented: string;
} | {
    readonly written: string;
}): string;
/** Where a session stands, and how long it is kept, through the module. @internal */
export declare function stood(asked: Module, request: {
    readonly created: number;
    readonly seen: number;
    readonly now: number;
    readonly idle: number;
    readonly absolute: number;
}): {
    readonly standing: Standing;
    readonly left: number;
};
/** Where a request was sent from, checked through the module, as `CrossSite.check` says. @internal */
export declare function checked(asked: Module, origins: readonly string[], method: string, site: Carried, origin: Carried, tokens: readonly [expected: string, presented: string | undefined] | undefined): Sent;
