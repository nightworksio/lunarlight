/**
 * What `bytes` holds, in a list of one, as `jsonTree` reads it, where no object in it names a key
 * twice: `repeated` where one does, and nothing where it is no JSON. How many bytes are read is
 * the caller's to bound before; how deep is the json package's 128.
 */
export declare function uniqueTree(bytes: Uint8Array): [unknown] | 'repeated' | undefined;
/** What `bytes` holds, read as {@link uniqueTree} reads it, or nothing where it is not read. */
export declare function uniqueValue(bytes: Uint8Array): unknown;
