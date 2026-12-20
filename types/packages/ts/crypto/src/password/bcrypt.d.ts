/**
 * The 23 bytes bcrypt writes of `password` at `cost` under the 16 bytes of `salt`: the key is the
 * password's first 72 bytes and the NUL that ends it where there is room for one; it is set up
 * with the salt, then again with the key and the salt in turn 2^cost times, and the text is
 * encrypted 64 times under it, of which the first 23 bytes are kept. The caller has held the cost
 * to 4 to 31 and the salt to 16 bytes.
 */
export declare function bcrypt(cost: number, salt: Uint8Array, password: Uint8Array): Uint8Array;
