// An R2 bucket as a Worker's code is handed it, kept in memory, so the crate's suites run in Node
// as they do inside workerd: its objects tagged by the MD5 of what they hold, listed in the order of
// their keys' bytes, read by a range where one is asked for, put and read only where the condition
// of `onlyIf` holds, and put in parts as R2 takes them, each but the last of 5 MiB at least. What it
// throws is worded as R2 words it, with R2's code last. The file is one expression, which `eval`
// answers: what makes a bucket.
(() => {
  const { createHash, randomUUID } = process.getBuiltinModule("node:crypto");

  // The least bytes of a part that is not the last, as R2 takes them.
  const LEAST_PART = 5 << 20;

  const md5 = (bytes) => createHash("md5").update(bytes).digest("hex");

  // What R2 throws for `call`, in its words, with its code last.
  const refused = (call, words, code) => new Error(`${call}: ${words} (${code})`);

  // What a condition `onlyIf` asks, of its headers, about `held`, the object there or none.
  const holds = (onlyIf, held) => {
    const absent = onlyIf?.get?.("If-None-Match");
    if (absent === "*" && held) return false;
    const tagged = onlyIf?.get?.("If-Match");
    if (tagged !== null && tagged !== undefined) {
      return held !== undefined && (tagged === held.httpEtag || tagged === held.etag);
    }
    return true;
  };

  // What R2 tells of `held`, without what it holds.
  const told = (held) => ({
    key: held.key,
    size: held.bytes.length,
    etag: held.etag,
    httpEtag: held.httpEtag,
    uploaded: new Date(held.uploaded),
    checksums: {},
    customMetadata: {},
    httpMetadata: {},
  });

  // An object at `key` that holds `bytes`, tagged `etag`, put now.
  const kept = (key, bytes, etag) => ({ key, bytes, etag, httpEtag: `"${etag}"`, uploaded: Date.now() });

  return () => {
    const objects = new Map();
    const uploads = new Map();

    // The upload `id` of `key`, as `resumeMultipartUpload` hands it out, whether or not R2 knows it.
    const upload = (key, uploadId) => ({
      key,
      uploadId,
      uploadPart: async (partNumber, value) => {
        await null;
        const parts = uploads.get(uploadId);
        if (!parts || parts.key !== key) {
          throw refused("uploadPart", "The specified multipart upload does not exist.", 10024);
        }
        const bytes = new Uint8Array(value);
        const etag = md5(bytes);
        parts.held.set(partNumber, { bytes, etag });
        return { partNumber, etag };
      },
      complete: async (listed) => {
        await null;
        const parts = uploads.get(uploadId);
        if (!parts || parts.key !== key) {
          throw refused("complete", "The specified multipart upload does not exist.", 10024);
        }
        const joined = listed.map(({ partNumber, etag }) => {
          const part = parts.held.get(partNumber);
          if (!part || part.etag !== etag)
            throw refused("complete", "One or more of the specified parts could not be found.", 10025);
          return part.bytes;
        });
        if (joined.slice(0, -1).some((bytes) => bytes.length < LEAST_PART)) {
          throw refused(
            "complete",
            "Your proposed upload is smaller than the minimum allowed object size.",
            10011,
          );
        }
        const bytes = new Uint8Array(joined.reduce((length, part) => length + part.length, 0));
        joined.reduce((at, part) => (bytes.set(part, at), at + part.length), 0);
        const etag = `${md5(Buffer.from(joined.map((part) => md5(part)).join(""), "hex"))}-${joined.length}`;
        uploads.delete(uploadId);
        const held = kept(key, bytes, etag);
        objects.set(key, held);
        return told(held);
      },
      abort: async () => {
        await null;
        uploads.delete(uploadId);
      },
    });

    // What R2 hands out of `held`: what it tells, and what it holds from `offset`, `length` bytes.
    const body = (held, offset = 0, length = held.bytes.length) => {
      const bytes = held.bytes.slice(offset, offset + length);
      return {
        ...told(held),
        body: { cancel: () => Promise.resolve() },
        bodyUsed: false,
        range: { offset, length: bytes.length },
        arrayBuffer: async () => bytes.slice().buffer,
      };
    };

    return {
      get: async (key, options = {}) => {
        await null;
        const held = objects.get(key);
        if (!held) return null;
        // An object whose condition does not hold is told without what it holds.
        if (!holds(options.onlyIf, held)) return told(held);
        const { offset, length } = options.range ?? {};
        return body(held, offset, length);
      },
      head: async (key) => {
        await null;
        const held = objects.get(key);
        return held ? told(held) : null;
      },
      put: async (key, value, options = {}) => {
        await null;
        if (!holds(options.onlyIf, objects.get(key))) return null;
        const bytes = new Uint8Array(value);
        const held = kept(key, bytes, md5(bytes));
        objects.set(key, held);
        return told(held);
      },
      delete: async (keys) => {
        await null;
        for (const key of [keys].flat()) objects.delete(key);
      },
      createMultipartUpload: async (key) => {
        await null;
        const uploadId = randomUUID();
        uploads.set(uploadId, { key, held: new Map() });
        return upload(key, uploadId);
      },
      resumeMultipartUpload: (key, uploadId) => upload(key, uploadId),
      // The keys after `startAfter` that begin with `prefix`, in the order of their bytes, at most
      // `limit` of them with the prefixes they are rolled up into where a `delimiter` is given: a
      // prefix stands for every key below it, and is named once, where it is after `startAfter`.
      list: async ({ prefix = "", limit = 1000, startAfter = "", delimiter } = {}) => {
        await null;
        const order = (one, other) => Buffer.compare(Buffer.from(one), Buffer.from(other));
        const keys = [...objects.keys()].filter((key) => key.startsWith(prefix)).sort(order);
        const named = [];
        const rolled = new Set();
        for (const key of keys) {
          const below = delimiter ? key.indexOf(delimiter, prefix.length) : -1;
          const name = below === -1 ? key : key.slice(0, below + delimiter.length);
          if (order(name, startAfter) <= 0 || rolled.has(name)) continue;
          if (below !== -1) rolled.add(name);
          named.push({ name, rolled: below !== -1 });
        }
        const page = named.slice(0, limit);
        const truncated = named.length > limit;
        return {
          objects: page.filter((one) => !one.rolled).map((one) => told(objects.get(one.name))),
          delimitedPrefixes: page.filter((one) => one.rolled).map((one) => one.name),
          truncated,
          ...(truncated ? { cursor: page.at(-1).name } : {}),
        };
      },
    };
  };
})();
