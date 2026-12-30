// A session's core, which the wasm module answers where it was given one that matches this package,
// and the package's own code otherwise. The two answer the same.
//
// Every request and answer is JSON. A session's id and its form tokens cross beside the request as
// secrets, named in its JSON by their place, and an id drawn comes back beside the answer the same
// way, so neither is written into JSON. The random bytes an id
// is drawn from are drawn here, from the caller's random or the host's, and handed beside the
// request, so the module draws nothing of its own. Every call answers at once.

import { HOST_RANDOM, type Random } from '@nightworksio/lunarlight-shared';
import { Fault, handoff, through } from '@nightworksio/lunarlight-handoff';

import { KINDS, type Kind, SessionError } from './error.ts';
import type { Standing } from './limits.ts';
import type { Carried, Sent } from './site.ts';

/**
 * The version of this package. A module is used only where it carries sessions at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/**
 * What the module answers where it drew an id: its JSON, which names the id by its place,
 * `{ "secret": n }`, and the id beside it, in `secrets`.
 */
export interface Holding {
    readonly json: string;
    readonly secrets: readonly string[];
}

/**
 * What this package asks of the module. Each request and each answer is JSON, and an id drawn is
 * answered beside its JSON, as a {@link Holding}.
 */
export interface Module {
    readonly versions: () => string;
    readonly sessionDraw: (random: Uint8Array) => Holding;
    readonly sessionKey: (request: string, secrets: string[]) => string;
    readonly sessionStanding: (request: string) => string;
    readonly sessionCheck: (request: string, secrets: string[]) => string;
}

const taken = handoff<Module>('session', VERSION, [
    'sessionDraw',
    'sessionKey',
    'sessionStanding',
    'sessionCheck',
]);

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
export async function useWasm(
    given: unknown,
    options?: { readonly required?: boolean },
): Promise<boolean> {
    if (options?.required === true) {
        await taken.require(given);
        return true;
    }
    return taken.use(given);
}

/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a `ModuleRequired`, and so does every later call that finds none in use, so
 * that the package's own code never answers in the module's place. The requirement stays for as
 * long as the package is loaded, whatever is given after.
 */
export async function requireWasm(given: unknown): Promise<void> {
    await taken.require(given);
}

/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export function whyNot(): string | undefined {
    return taken.whyNot();
}

/**
 * The module a session's core is handed to, or nothing where the package's own code answers.
 * @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use.
 */
export function handed(): Module | undefined {
    return taken.module();
}

/** The package's refusal for the module's of `kind`, or nothing where the kind is none of its own. */
function refusal(kind: string): SessionError | undefined {
    return KINDS.includes(kind as Kind) ? new SessionError(kind as Kind) : undefined;
}

/** What `call` answers, read as JSON, or the package's own refusal for what the module threw. */
function asking(call: () => string): unknown {
    return JSON.parse(through(call, refusal));
}

/** A new id's text drawn through the module, as `SessionId.draw` says. @internal */
export function drawn(asked: Module, count: number, random: Random = HOST_RANDOM): string {
    let bytes = new Uint8Array(count);
    try {
        random(bytes);
    } catch {
        // The module refuses what holds too few bytes as `unrandom`, as the package's own code does.
        bytes = new Uint8Array();
    }
    try {
        const holding = through(() => asked.sessionDraw(bytes), refusal);
        const { id } = JSON.parse(holding.json) as { readonly id: { readonly secret: number } };
        const text = holding.secrets[id.secret];
        // A place with nothing at it is the module's fault, never an id of no text.
        if (text === undefined) {
            throw new Fault();
        }
        return text;
    } finally {
        bytes.fill(0);
    }
}

/** The key of the id `presented`, or the one `written` names, through the module. @internal */
export function keyed(
    asked: Module,
    request: { readonly presented: string } | { readonly written: string },
): string {
    if ('presented' in request) {
        const secrets = [request.presented];
        const named = JSON.stringify({ presented: { secret: 0 } });
        return (asking(() => asked.sessionKey(named, secrets)) as { key: string }).key;
    }
    return (asking(() => asked.sessionKey(JSON.stringify(request), [])) as { key: string }).key;
}

/** Where a session stands, and how long it is kept, through the module. @internal */
export function stood(
    asked: Module,
    request: {
        readonly created: number;
        readonly seen: number;
        readonly now: number;
        readonly idle: number;
        readonly absolute: number;
    },
): { readonly standing: Standing; readonly left: number } {
    return asking(() => asked.sessionStanding(JSON.stringify(request))) as {
        readonly standing: Standing;
        readonly left: number;
    };
}

/** A header as the module reads one: `null` where it is carried none, else its text or values. */
function header(carried: Carried): string | readonly string[] | null {
    return carried ?? null;
}

/** Where a request was sent from, checked through the module, as `CrossSite.check` says. @internal */
export function checked(
    asked: Module,
    origins: readonly string[],
    method: string,
    site: Carried,
    origin: Carried,
    tokens: readonly [expected: string, presented: string | undefined] | undefined,
): Sent {
    const secrets: string[] = [];
    const form =
        tokens === undefined
            ? undefined
            : {
                  expected: { secret: secrets.push(tokens[0]) - 1 },
                  presented:
                      tokens[1] === undefined ? null : { secret: secrets.push(tokens[1]) - 1 },
              };
    const request = { origins, method, site: header(site), origin: header(origin), form };
    return (asking(() => asked.sessionCheck(JSON.stringify(request), secrets)) as { sent: Sent })
        .sent;
}
