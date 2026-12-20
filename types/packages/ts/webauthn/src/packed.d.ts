import type { Verify } from '../../crypto/src/index.ts';
import { type Signed, type Statement, type Trust } from './attestation.ts';
import type { Attestation } from './record.ts';
/** Checks a `packed` statement over `signed`, and its chain to `trust`. */
export declare function checkedPacked(verify: Verify, statement: Statement, signed: Signed, trust: Trust): Promise<Attestation>;
