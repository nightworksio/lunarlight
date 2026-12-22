/* tslint:disable */
/* eslint-disable */

/**
 * An ID token that was checked. What it says is asked for, and never
 * shown.
 */
export class IdToken {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Its claim `name` as text, where it carries one a pattern reads.
     */
    claim(name: string): string | undefined;
    /**
     * `{ "issuer", "subject", "proven" }`, as JSON.
     */
    said(): string;
    /**
     * What was proven, which `once` accepts once.
     */
    verified(): Verified;
}

/**
 * A delivery that is its vendor's.
 */
export class Verified {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * `{ "scheme", "proof", "id", "until" }`, as JSON.
     */
    proven(): string;
}

/**
 * The keys of the Bot Framework's key set `jwks`, as it publishes them,
 * endorsed for the channel `channel`, and the ids of those it publishes
 * for other channels alone: `{ "endorsed", "passed_over" }`, as JSON,
 * with the id of each endorsed key, or `null` for one with none. A token
 * signed with a key passed over is not one the framework has yet to
 * publish, so fetching the set again changes nothing.
 *
 * # Errors
 *
 * An `Error` of kind `unusable_key` where the set is not one.
 */
export function botFrameworkEndorsement(jwks: string, channel: string): string;

/**
 * Checks the token Microsoft's Bot Framework sent with the delivery
 * `request` describes, as JSON: `{ "headers", "jwks", "cloud",
 * "app_id", "channel", "now" }`, each secret of a header it names the
 * value at its place in `secrets`. It is held to the rules of its
 * cloud for its bot, with the keys of the set endorsed for its channel.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function checkBotFramework(request: string, secrets: string[]): IdToken;

/**
 * The ID token `request` presents, as JSON, checked against the rules
 * it states, the token and each value it is held to the value at its
 * place in `secrets`. A build with `webhook` alone has none, so a
 * Worker that verifies vendors' deliveries carries no check of an ID
 * token.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function checkIdToken(request: string, secrets: string[]): IdToken;

/**
 * A promise of `verified`, unless `seen` was told of it before. `seen` is
 * an object with `insert(id, until)`, which answers `true` for an id it
 * did not hold, and `until` is an instant in RFC 3339.
 *
 * `verified` is lent and not given: it is still the caller's after, as
 * a delivery may be accepted once and asked about again.
 *
 * # Errors
 *
 * The promise is rejected with an `Error` of kind `replayed`,
 * `unidentified` or `unkept`, or of kind `request` where `until` is no
 * instant.
 */
export function once(verified: Verified, seen: any, until: string): Promise<any>;

/**
 * A promise that `seen` forgot the delivery `verified`, which `once`
 * remembered, so that its sender's next attempt is accepted: for one
 * whose handling failed. `seen` is an object with `release(id)`, whose
 * promise settles once the id is forgotten. A delivery that names no id
 * was never remembered, and nothing is asked of `seen`.
 *
 * # Errors
 *
 * The promise is rejected with an `Error` of kind `unkept` where `seen`
 * failed.
 */
export function release(verified: Verified, seen: any): Promise<any>;

/**
 * The ID token `request` presents, as JSON with no keys, held to the
 * rules it states with no key, the token and each value it is held to
 * the value at its place in `secrets`: `{ "issuer", "key_id" }`, as
 * JSON, which says which keys check it. Nothing is proven by it.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function screenIdToken(request: string, secrets: string[]): string;

/**
 * The headers that sign the delivery `request`, as JSON, with the body
 * `body`, with the key it names the value at its place in `secrets`,
 * as a list of `[name, value]` in JSON. A build with `webhook` alone
 * has none, so a Worker that only verifies carries no signer.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal to sign, or of kind `request`.
 */
export function sign(request: string, body: Uint8Array | number[], secrets: string[]): string;

/**
 * The names of the vendors in the catalogue, as JSON.
 */
export function vendors(): string;

/**
 * The delivery `request`, as JSON, with the body `body`, verified,
 * each key and each secret of a header it names the value at its
 * place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function verify(request: string, body: Uint8Array | number[], secrets: string[]): Verified;

/**
 * The token pushed with the delivery `request`, as JSON, verified, each
 * secret of a header it names the value at its place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function verifyToken(request: string, secrets: string[]): Verified;

/**
 * The engines this build carries, each with its version, as JSON.
 */
export function versions(): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_idtoken_free: (a: number, b: number) => void;
    readonly __wbg_verified_free: (a: number, b: number) => void;
    readonly botFrameworkEndorsement: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly checkBotFramework: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly checkIdToken: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly idtoken_claim: (a: number, b: number, c: number) => [number, number];
    readonly idtoken_said: (a: number) => [number, number];
    readonly idtoken_verified: (a: number) => number;
    readonly once: (a: number, b: any, c: number, d: number) => any;
    readonly release: (a: number, b: any) => any;
    readonly screenIdToken: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly sign: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly vendors: () => [number, number];
    readonly verified_proven: (a: number) => [number, number];
    readonly verify: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly verifyToken: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly versions: () => [number, number];
    readonly wasm_bindgen_846d7e8f46531ba6___convert__closures_____invoke___js_sys_6ece7d39e2d49f77___Function_fn_wasm_bindgen_846d7e8f46531ba6___JsValue_____wasm_bindgen_846d7e8f46531ba6___sys__Undefined___js_sys_6ece7d39e2d49f77___Function_fn_wasm_bindgen_846d7e8f46531ba6___JsValue_____wasm_bindgen_846d7e8f46531ba6___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_846d7e8f46531ba6___convert__closures_____invoke___wasm_bindgen_846d7e8f46531ba6___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_846d7e8f46531ba6___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
