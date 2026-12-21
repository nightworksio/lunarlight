/* tslint:disable */
/* eslint-disable */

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
 * Whether the code `request` presents is the one kept, as JSON.
 *
 * # Errors
 *
 * An `Error` of the kind the engine refuses with, or of kind `request`.
 */
export function codeHolds(request: string, secrets: string[]): string;

/**
 * The kept form of the code `request` names, as JSON.
 *
 * # Errors
 *
 * An `Error` of the kind the engine refuses with, or of kind `request`.
 */
export function codeKept(request: string, secrets: string[]): string;

/**
 * A one-time code minted as `request` asks, drawn from `random`, and its
 * kept form, as JSON, the codes' key the value at its place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of the kind the engine refuses with, or of kind `request`.
 */
export function codeMint(request: string, random: Uint8Array | number[], secrets: string[]): string;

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
 * Where the request `request` describes was sent from, as JSON, its
 * form tokens the values at their places in `secrets`.
 *
 * # Errors
 *
 * An `Error` of kind `cross_origin`, `form_token`, `bad_origin` or
 * `request`.
 */
export function sessionCheck(request: string, secrets: string[]): string;

/**
 * A new session's id drawn from `random`, and its key, as JSON.
 *
 * # Errors
 *
 * An `Error` of kind `unrandom` where `random` holds fewer than 32 bytes.
 */
export function sessionDraw(random: Uint8Array | number[]): string;

/**
 * The key of the id `request` names, or of the key it writes, as JSON,
 * each secret the value at its place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of kind `bad_key`, or of kind `request`.
 */
export function sessionKey(request: string, secrets: string[]): string;

/**
 * Where the session `request` describes stands, as JSON.
 *
 * # Errors
 *
 * An `Error` of kind `request`.
 */
export function sessionStanding(request: string): string;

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
 * The hash of the token `request` names, or whether a kept hash holds it,
 * as JSON, the token the value at its place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of kind `bad_hash`, or of kind `request`.
 */
export function tokenHash(request: string, secrets: string[]): string;

/**
 * The token `request` asks for, its nonce drawn from `random`, as JSON,
 * its key the value at its place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of the kind the engine refuses with, or of kind `request`.
 */
export function tokenMint(request: string, random: Uint8Array | number[], secrets: string[]): string;

/**
 * A token of the bytes `random` alone, and its hash, as JSON.
 *
 * # Errors
 *
 * An `Error` of kind `unrandom`.
 */
export function tokenRandom(random: Uint8Array | number[]): string;

/**
 * The claims of the token `request` presents, as JSON, the keys and the
 * token the values at their places in `secrets`.
 *
 * # Errors
 *
 * An `Error` of the kind the token is refused with, or of kind `request`.
 */
export function tokenRead(request: string, secrets: string[]): string;

/**
 * The step the TOTP code `request` presents holds at, or `null`, as JSON.
 *
 * # Errors
 *
 * An `Error` of the kind the engine refuses with, or of kind `request`.
 */
export function totpCheck(request: string, secrets: string[]): string;

/**
 * The TOTP code of the step `request` names, as JSON, the secret the
 * value at its place in `secrets`.
 *
 * # Errors
 *
 * An `Error` of the kind the engine refuses with, or of kind `request`.
 */
export function totpCode(request: string, secrets: string[]): string;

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

/**
 * The authentication `request` describes begun, its challenge drawn from
 * `random`, as `{ "options", "ceremony" }` in JSON.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function webauthnBeginAuthentication(request: string, random: Uint8Array | number[]): string;

/**
 * The registration `request` describes begun, its challenge drawn from
 * `random`, as `{ "options", "ceremony" }` in JSON.
 *
 * # Errors
 *
 * An `Error` of the kind of the refusal, or of kind `request`.
 */
export function webauthnBeginRegistration(request: string, random: Uint8Array | number[]): string;

/**
 * The ceremony `json` writes, written again as the crate writes it.
 *
 * # Errors
 *
 * An `Error` of kind `ceremony` where it is not one.
 */
export function webauthnCeremony(json: string): string;

/**
 * Whether the configuration's JSON text describes a relying party that
 * can hold.
 *
 * # Errors
 *
 * An `Error` of the kind of the first setting that cannot hold.
 */
export function webauthnConfiguration(configuration: string): void;

/**
 * The browser's response to the authentication `request` names, checked,
 * as `{ "record", "user_verified", "counter_regressed", "extensions" }`
 * in JSON.
 *
 * # Errors
 *
 * An `Error` of the kind of the first check that fails, or of kind
 * `request`.
 */
export function webauthnFinishAuthentication(request: string): string;

/**
 * The browser's response to the registration `request` names, checked, as
 * `{ "record", "user_verified", "extensions" }` in JSON.
 *
 * # Errors
 *
 * An `Error` of the kind of the first check that fails, or of kind
 * `request`.
 */
export function webauthnFinishRegistration(request: string): string;

/**
 * The credential record `json` writes, written again as the crate writes
 * it.
 *
 * # Errors
 *
 * An `Error` of kind `record` where it is not one.
 */
export function webauthnRecord(json: string): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_verified_free: (a: number, b: number) => void;
    readonly codeHolds: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly codeKept: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly codeMint: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly once: (a: number, b: any, c: number, d: number) => any;
    readonly release: (a: number, b: any) => any;
    readonly sessionCheck: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly sessionDraw: (a: number, b: number) => [number, number, number, number];
    readonly sessionKey: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly sessionStanding: (a: number, b: number) => [number, number, number, number];
    readonly sign: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly tokenHash: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly tokenMint: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly tokenRandom: (a: number, b: number) => [number, number, number, number];
    readonly tokenRead: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly totpCheck: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly totpCode: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly vendors: () => [number, number];
    readonly verified_proven: (a: number) => [number, number];
    readonly verify: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly verifyToken: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly versions: () => [number, number];
    readonly webauthnBeginAuthentication: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly webauthnBeginRegistration: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly webauthnCeremony: (a: number, b: number) => [number, number, number, number];
    readonly webauthnConfiguration: (a: number, b: number) => [number, number];
    readonly webauthnFinishAuthentication: (a: number, b: number) => [number, number, number, number];
    readonly webauthnFinishRegistration: (a: number, b: number) => [number, number, number, number];
    readonly webauthnRecord: (a: number, b: number) => [number, number, number, number];
    readonly wasm_bindgen_846d7e8f46531ba6___convert__closures_____invoke___js_sys_6ece7d39e2d49f77___Function_fn_wasm_bindgen_846d7e8f46531ba6___JsValue_____wasm_bindgen_846d7e8f46531ba6___sys__Undefined___js_sys_6ece7d39e2d49f77___Function_fn_wasm_bindgen_846d7e8f46531ba6___JsValue_____wasm_bindgen_846d7e8f46531ba6___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_846d7e8f46531ba6___convert__closures_____invoke___wasm_bindgen_846d7e8f46531ba6___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_846d7e8f46531ba6___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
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
