import { type Bytes } from '../../bytes/src/index.ts';
import type { Algorithm } from './catalogue.ts';
/** Whether `signature` is what `key` makes of `content`. */
export declare function holds(algorithm: Algorithm, key: Bytes, content: Bytes, signature: Bytes): Promise<boolean>;
