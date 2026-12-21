import { type Verify } from '../../crypto/src/index.ts';
import { type Signed, type Statement, type Trust } from './attestation.ts';
import type { Attestation } from './record.ts';
/** The extension the nonce is written in, in this format and in App Attest's. @internal */
export declare const NONCE = "1.2.840.113635.100.8.2";
/** Checks an `apple` statement over `signed`, and its chain to `trust`. */
export declare function checkedApple(verify: Verify, statement: Statement, signed: Signed, trust: Trust): Promise<Attestation>;
/**
 * The nonce the extension's `value` names: a `SEQUENCE` holding an `OCTET STRING` written inside
 * the tag `[1]`, and nothing else. @internal
 */
export declare function nonce(value: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer> | undefined;
