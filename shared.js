var __defProp = Object.defineProperty;
var __export = (target, all2) => {
  for (var name3 in all2)
    __defProp(target, name3, { get: all2[name3], enumerable: true });
};

// packages/ts/bytes/src/index.ts
var src_exports = {};
__export(src_exports, {
  BASE64URL_ALPHABET: () => BASE64URL_ALPHABET,
  BASE64_ALPHABET: () => BASE64_ALPHABET,
  ByteReader: () => ByteReader,
  EARLIEST_TIMESTAMP: () => EARLIEST_TIMESTAMP,
  EARLIEST_TIMESTAMP_MILLIS: () => EARLIEST_TIMESTAMP_MILLIS,
  HOST_RANDOM: () => HOST_RANDOM,
  JSON_DEPTH: () => JSON_DEPTH,
  LATEST_INSTANT: () => LATEST_INSTANT,
  LATEST_TIMESTAMP: () => LATEST_TIMESTAMP,
  LATEST_TIMESTAMP_MILLIS: () => LATEST_TIMESTAMP_MILLIS,
  LEAST_I64: () => LEAST_I64,
  Limits: () => Limits,
  MOST_HOST_BYTES: () => MOST_HOST_BYTES,
  MOST_HOST_LABEL_BYTES: () => MOST_HOST_LABEL_BYTES,
  MOST_I64: () => MOST_I64,
  MOST_U64: () => MOST_U64,
  Numbers: () => Numbers,
  RefusedAt: () => RefusedAt,
  RefusedOnLine: () => RefusedOnLine,
  Sha256: () => Sha256,
  XML_ENTITIES: () => ENTITIES,
  XmlReader: () => Reader,
  XmlRefusal: () => Refusal,
  asSecond: () => asSecond,
  base64: () => base64,
  byBytes: () => byBytes,
  byUnits: () => byUnits,
  byteLength: () => byteLength,
  bytewise: () => bytewise,
  counted: () => counted,
  counts: () => counts,
  cut: () => cut,
  dateAt: () => dateAt,
  debugQuoted: () => debugQuoted,
  decoderOf: () => decoderOf,
  draw: () => draw,
  epochNanos: () => epochNanos,
  first: () => first,
  fromBase64: () => fromBase64,
  fromHex: () => fromHex,
  fromLenientBase64: () => fromLenientBase64,
  halves: () => halves,
  hex: () => hex,
  holdsControl: () => holdsControl,
  hostNameFault: () => hostNameFault,
  isControl: () => isControl,
  isDigit: () => isDigit,
  isHostName: () => isHostName,
  isList: () => isList,
  isLowerHex: () => isLowerHex,
  isNumberLabel: () => isNumberLabel,
  isWhite: () => isWhite,
  joined: () => joined,
  jsonMembers: () => jsonMembers,
  jsonObject: () => jsonObject,
  jsonTree: () => jsonTree,
  least: () => least,
  lineAt: () => lineAt,
  longerThan: () => longerThan,
  lossy: () => lossy,
  lower: () => lower,
  nanosAt: () => nanosAt,
  nanosPast: () => nanosPast,
  numbered: () => numbered,
  points: () => points,
  same: () => same,
  sameAscii: () => sameAscii,
  secondBefore: () => secondBefore,
  secondIn: () => secondIn,
  secondInDate: () => secondInDate,
  secondsOf: () => secondsOf,
  sha256: () => sha256,
  textOf: () => textOf,
  trimmed: () => trimmed,
  trimmedAscii: () => trimmedAscii,
  trimmedEnd: () => trimmedEnd,
  trimmedWhite: () => trimmedWhite,
  trimmedWhiteEnd: () => trimmedWhiteEnd,
  trimmedWhiteStart: () => trimmedWhiteStart,
  turned32: () => turned32,
  turned64: () => turned64,
  upper: () => upper,
  upperHex: () => upperHex,
  utf8: () => utf8,
  uuidBytes: () => uuidBytes,
  uuidText: () => uuidText,
  validUpTo: () => validUpTo,
  wellFormed: () => wellFormed,
  wholeWithin: () => wholeWithin,
  widthOf: () => widthOf,
  xmlChild: () => child,
  xmlChildren: () => children,
  xmlOwnText: () => ownText,
  xmlPath: () => path
});

// packages/ts/bytes/src/base64.ts
var BASE64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
var BASE64URL_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
var VALUES = new Map(Array.from(BASE64_ALPHABET, (character, value) => [character, value]));
function base64(bytes4, padded = true) {
  let written6 = "";
  for (let at3 = 0; at3 < bytes4.length; at3 += 3) {
    const [a = 0, b = 0, c = 0] = bytes4.subarray(at3, at3 + 3);
    const group = a << 16 | b << 8 | c;
    const characters = Math.min(bytes4.length - at3, 3) + 1;
    for (let index = 0; index < 4; index += 1) {
      written6 += index < characters ? BASE64_ALPHABET.charAt(group >> 18 - 6 * index & 63) : "=";
    }
  }
  return padded ? written6 : written6.replaceAll("=", "");
}
function fromBase64(text2) {
  const decoded5 = decode(text2);
  return base64(decoded5) === text2 ? decoded5 : void 0;
}
function fromLenientBase64(text2) {
  return decode(text2);
}
function decode(text2) {
  const out = [];
  let bits2 = 0;
  let held3 = 0;
  for (const character of text2) {
    const value = VALUES.get(character);
    if (value !== void 0) {
      bits2 = bits2 << 6 | value;
      held3 += 6;
      if (held3 >= 8) {
        held3 -= 8;
        out.push(bits2 >> held3 & 255);
      }
      bits2 &= (1 << held3) - 1;
    }
  }
  return Uint8Array.from(out);
}

// packages/ts/bytes/src/bounds.ts
var MOST_U64 = 2n ** 64n - 1n;
var LEAST_I64 = -(2n ** 63n);
var MOST_I64 = 2n ** 63n - 1n;
function least(a, b) {
  const difference = a - b;
  return b + (difference & difference >> 128n);
}
function counted(value, what, most) {
  if (!Number.isSafeInteger(value) || value < 0 || value > (most ?? Number.MAX_SAFE_INTEGER)) {
    const bound = most === void 0 ? "" : ` from 0 to ${String(most)}`;
    throw new RangeError(`${what} is a count${bound}, not ${String(value)}`);
  }
  return value;
}
function numbered(count2, one2, ones) {
  return `${count2} ${count2 === 1 ? one2 : ones}`;
}
function wholeWithin(value, least2, most) {
  return Number.isInteger(value) && value >= least2 && value <= most;
}
function counts(...bounds) {
  for (const bound of bounds) {
    counted(bound, "a limit");
  }
  return bounds;
}

// packages/ts/bytes/src/text.ts
var ENCODER = new TextEncoder();
var STRICT = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
var LOSSY = new TextDecoder("utf-8", { ignoreBOM: true });
var DECODERS = /* @__PURE__ */ new Map();
function decoderOf(encoding2) {
  if (!DECODERS.has(encoding2)) {
    let made = null;
    try {
      made = new TextDecoder(encoding2, { fatal: true, ignoreBOM: true });
    } catch {
    }
    DECODERS.set(encoding2, made);
  }
  return DECODERS.get(encoding2) ?? void 0;
}
function utf8(text2) {
  return ENCODER.encode(text2);
}
function points(text2) {
  return Array.from(text2, (character) => Number(character.codePointAt(0)));
}
function byteLength(text2) {
  return utf8(text2).length;
}
function longerThan(text2, most) {
  return utf8(text2.slice(0, most + 1)).length > most;
}
var HALVES = /[\uD800-\uDFFF]/gu;
function wellFormed(text2) {
  return text2.replace(HALVES, "\uFFFD");
}
function endOf(text2, taken5) {
  let end2 = text2.length;
  while (end2 > 0 && taken5(text2.charAt(end2 - 1))) {
    end2 -= 1;
  }
  return end2;
}
function startOf(text2, taken5) {
  let start = 0;
  for (let unit = text2[start]; unit !== void 0 && taken5(unit); unit = text2[start]) {
    start += 1;
  }
  return start;
}
function around(text2, taken5) {
  return text2.slice(startOf(text2, taken5), endOf(text2, taken5));
}
function trimmed(text2, characters) {
  return around(text2, (unit) => characters.includes(unit));
}
function trimmedEnd(text2, characters) {
  return text2.slice(
    0,
    endOf(text2, (unit) => characters.includes(unit))
  );
}
function cut(text2, separator) {
  const at3 = text2.indexOf(separator);
  return at3 < 0 ? void 0 : [text2.slice(0, at3), text2.slice(at3 + separator.length)];
}
var WHITE = new Set(
  "	\n\v\f\r \x85\xA0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000"
);
function isWhite(character) {
  return WHITE.has(character);
}
function isDigit(code) {
  return code !== void 0 && code >= 48 && code <= 57;
}
function isControl(code) {
  return code <= 31 || code >= 127 && code <= 159;
}
function holdsControl(text2) {
  return Array.from(text2).some((character) => isControl(Number(character.codePointAt(0))));
}
function trimmedWhiteEnd(text2) {
  return text2.slice(0, endOf(text2, isWhite));
}
function trimmedWhiteStart(text2) {
  return text2.slice(startOf(text2, isWhite));
}
function trimmedWhite(text2) {
  return around(text2, isWhite);
}
function widthOf(point) {
  if (point < 128) {
    return 1;
  }
  if (point < 2048) {
    return 2;
  }
  return point < 65536 ? 3 : 4;
}
function trimmedAscii(text2) {
  return trimmed(text2, " 	\n\f\r");
}
function first(text2, most) {
  let [end2, count2] = [0, 0];
  for (const character of text2) {
    if (count2 >= most) {
      break;
    }
    end2 += character.length;
    count2 += 1;
  }
  return text2.slice(0, end2);
}
function textOf(bytes4) {
  try {
    return STRICT.decode(bytes4);
  } catch {
    return void 0;
  }
}
function lossy(bytes4) {
  return LOSSY.decode(bytes4);
}
function validUpTo(bytes4) {
  let at3 = 0;
  for (const character of lossy(bytes4)) {
    const written6 = utf8(character);
    if (!same(written6, bytes4.subarray(at3, at3 + written6.length))) {
      break;
    }
    at3 += written6.length;
  }
  return at3;
}
function joined(parts2) {
  const all2 = new Uint8Array(parts2.reduce((length, part) => length + part.length, 0));
  let at3 = 0;
  for (const part of parts2) {
    all2.set(part, at3);
    at3 += part.length;
  }
  return all2;
}
function bytewise(one2, other) {
  const at3 = one2.findIndex((byte, index) => byte !== other[index]);
  if (at3 < 0) {
    return one2.length - other.length;
  }
  return Number(one2[at3]) - (other[at3] ?? -1);
}
function byBytes(one2, other) {
  for (let at3 = 0; at3 < one2.length && at3 < other.length; at3++) {
    const [a, b] = [one2.charCodeAt(at3), other.charCodeAt(at3)];
    if (a !== b) {
      return placed(a) - placed(b);
    }
  }
  return one2.length - other.length;
}
function byUnits(one2, other) {
  return Number(one2 > other) - Number(one2 < other);
}
function placed(unit) {
  if (unit < 55296) {
    return unit;
  }
  return unit < 57344 ? unit + 8192 : unit - 2048;
}
function same(one2, other) {
  return one2.length === other.length && one2.every((byte, at3) => byte === other[at3]);
}
function lower(text2) {
  return text2.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
}
function upper(text2) {
  return text2.replace(/[a-z]/g, (small) => small.toUpperCase());
}
function upperHex(value, width) {
  return upper(value.toString(16)).padStart(width, "0");
}
function sameAscii(one2, other) {
  return lower(one2) === lower(other);
}
var ESCAPED = /["\\\p{Cc}\p{Cf}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Grapheme_Extend}]|(?! )\p{Zs}/gu;
var HALF = /\p{Cs}/gu;
function debugQuoted(text2) {
  return `"${text2.replace(HALF, "\uFFFD").replace(ESCAPED, escape)}"`;
}
function escape(character) {
  switch (character) {
    case '"':
      return String.raw`\"`;
    case "\\":
      return "\\\\";
    case "	":
      return String.raw`\t`;
    case "\n":
      return String.raw`\n`;
    case "\r":
      return String.raw`\r`;
    case "\0":
      return String.raw`\0`;
    default:
      return String.raw`\u{${Number(character.codePointAt(0)).toString(16)}}`;
  }
}

// packages/ts/bytes/src/host.ts
var MOST_HOST_BYTES = 253;
var MOST_HOST_LABEL_BYTES = 63;
function hostNameFault(text2, rules = {}) {
  const name3 = rules.rooted === true && text2.endsWith(".") ? text2.slice(0, -1) : text2;
  if (longerThan(name3, MOST_HOST_BYTES)) {
    return ["too_long", MOST_HOST_BYTES];
  }
  if (name3 === "") {
    return ["empty", 0];
  }
  let start = 0;
  const labels = name3.split(".");
  for (const [place2, label] of labels.entries()) {
    const wild = rules.wildcard === true && place2 === 0 && label === "*" && labels.length > 1;
    const fault = wild ? void 0 : labelFault(label);
    if (fault !== void 0) {
      return [fault[0], start + fault[1]];
    }
    start += label.length + 1;
  }
  const last = name3.slice(name3.lastIndexOf(".") + 1);
  return isNumberLabel(last) ? ["numeric", name3.length - last.length] : void 0;
}
function isHostName(text2) {
  return hostNameFault(text2) === void 0;
}
function isNumberLabel(label) {
  return /^(?:\d*|0[xX][\da-fA-F]*)$/.test(label);
}
function labelFault(label) {
  if (label === "") {
    return ["empty_label", 0];
  }
  if (label.startsWith("-")) {
    return ["hyphen", 0];
  }
  const run = label.search(/[^A-Za-z0-9-]|$/);
  if (run < label.length && run < MOST_HOST_LABEL_BYTES) {
    return ["character", run];
  }
  if (label.length > MOST_HOST_LABEL_BYTES) {
    return ["label_too_long", MOST_HOST_LABEL_BYTES];
  }
  return label.endsWith("-") ? ["hyphen", label.length - 1] : void 0;
}

// packages/ts/bytes/src/json.ts
var JSON_DEPTH = 127;
var HALF2 = /\p{Cs}/u;
var Refused = class extends Error {
};
function jsonTree(json, exact = false) {
  const text2 = typeof json === "string" ? wellFormed(json) : textOf(json);
  if (text2 === void 0 || tooDeep(text2)) {
    return void 0;
  }
  try {
    return [
      JSON.parse(text2, (name3, value, context = {}) => {
        if (HALF2.test(name3) || typeof value === "string" && HALF2.test(value) || value === Infinity || value === -Infinity) {
          throw new Refused();
        }
        const source = String(context.source);
        return exact && INTEGER.test(source) ? BigInt(source) : value;
      })
    ];
  } catch {
    return void 0;
  }
}
var INTEGER = /^(?:0|-?[1-9]\d*)$/u;
function jsonObject(json, exact = false) {
  return jsonMembers(jsonTree(json, exact)?.[0]);
}
function jsonMembers(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : void 0;
}
function isList(value) {
  return Array.isArray(value);
}
function tooDeep(text2) {
  let depth = 0;
  let within2 = false;
  let escaped = false;
  for (const character of text2) {
    if (within2) {
      within2 = escaped || character !== '"';
      escaped = !escaped && character === "\\";
    } else if (character === '"') {
      within2 = true;
    } else if (character === "[" || character === "{") {
      depth++;
      if (depth > JSON_DEPTH) {
        return true;
      }
    } else if (character === "]" || character === "}") {
      depth--;
    }
  }
  return false;
}

// packages/ts/bytes/src/limits.ts
var Limits = class {
  #bytes;
  #depth;
  /** At most `bytes` bytes, at most `depth` deep: a `RangeError` where either is no count. */
  constructor(bytes4, depth) {
    [this.#bytes, this.#depth] = counts(bytes4, depth);
  }
  /** The same limits, reading at most `bytes` bytes: a `RangeError` where it is no count. */
  bytes(bytes4) {
    return this.#with(bytes4, this.#depth);
  }
  /** The same limits, reading at most `depth` deep: a `RangeError` where it is no count. */
  depth(depth) {
    return this.#with(this.#bytes, depth);
  }
  /** The most bytes read. */
  mostBytes() {
    return this.#bytes;
  }
  /** The deepest read. */
  mostDepth() {
    return this.#depth;
  }
  /** Limits of this one's class, at most `bytes` bytes and `depth` deep. */
  #with(bytes4, depth) {
    const Reader4 = this.constructor;
    return new Reader4(bytes4, depth);
  }
};

// packages/ts/bytes/src/timestamp.ts
var EARLIEST_TIMESTAMP = -377705023201;
var LATEST_TIMESTAMP = 253402207200;
var EARLIEST_TIMESTAMP_MILLIS = EARLIEST_TIMESTAMP * 1e3;
var LATEST_TIMESTAMP_MILLIS = LATEST_TIMESTAMP * 1e3 + 999;
function secondsOf(date) {
  const at3 = date.getTime();
  return at3 >= EARLIEST_TIMESTAMP_MILLIS && at3 <= LATEST_TIMESTAMP_MILLIS ? Math.trunc(at3 / 1e3) : void 0;
}

// packages/ts/bytes/src/instant.ts
var NANOS_PER_SECOND = 1000000000n;
var NANOS_PER_MILLISECOND = 1000000n;
var LATEST_INSTANT = (BigInt(LATEST_TIMESTAMP) + 1n) * NANOS_PER_SECOND - 1n;
function epochNanos(at3) {
  return BigInt(at3.getTime()) * NANOS_PER_MILLISECOND;
}
function nanosAt(second2) {
  return BigInt(second2) * NANOS_PER_SECOND;
}
function asSecond(at3) {
  return Number(at3 / NANOS_PER_SECOND);
}
function secondIn(at3) {
  const toward = at3 / NANOS_PER_SECOND;
  return Number(toward * NANOS_PER_SECOND > at3 ? toward - 1n : toward);
}
function secondInDate(date) {
  return Number.isNaN(date.getTime()) ? Number.NaN : secondIn(epochNanos(date));
}
function nanosPast(at3) {
  return Number(at3 - nanosAt(secondIn(at3)));
}
function secondBefore(at3) {
  return secondIn(at3 - 1n);
}
function dateAt(at3) {
  const millis3 = at3 / NANOS_PER_MILLISECOND;
  return new Date(Number(millis3 * NANOS_PER_MILLISECOND > at3 ? millis3 - 1n : millis3));
}

// packages/ts/bytes/src/numbers.ts
var Numbers = class {
  #view;
  constructor(length) {
    this.#view = new DataView(new ArrayBuffer(length * 8));
  }
  /** How many places it has. */
  get length() {
    return this.#view.byteLength / 8;
  }
  /** The number at `place`. */
  at(place2) {
    return this.#view.getFloat64(place2 * 8);
  }
  /** Sets the number at `place` to `value`. */
  set(place2, value) {
    this.#view.setFloat64(place2 * 8, value);
  }
};

// packages/ts/bytes/src/random.ts
var HOST_RANDOM = (bytes4) => {
  crypto.getRandomValues(bytes4);
};
function draw(random = HOST_RANDOM) {
  const bytes4 = new Uint8Array(2);
  try {
    random(bytes4);
  } catch {
    return void 0;
  }
  return new DataView(bytes4.buffer).getUint16(0);
}

// packages/ts/bytes/src/reader.ts
var ByteReader = class {
  #rest;
  #refused;
  /** A reader of `bytes`, which refuses through `refused`. */
  constructor(bytes4, refused6) {
    this.#rest = bytes4;
    this.#refused = refused6;
  }
  /**
   * The next `length` bytes. A length that is not a whole number of at least zero is refused as
   * one too long: no structure holds it, as the crate's `usize` holds none, and `subarray` would
   * read a negative one from the end and cut a fraction down.
   */
  take(length) {
    if (!Number.isInteger(length) || length < 0 || length > this.#rest.length) {
      return this.refuse();
    }
    const taken5 = this.#rest.subarray(0, length);
    this.#rest = this.#rest.subarray(length);
    return taken5;
  }
  /** The next byte. */
  byte() {
    return this.#view(1).getUint8(0);
  }
  /** The next two bytes, as a number. */
  u16() {
    return this.#view(2).getUint16(0);
  }
  /** The next four bytes, as a number. */
  u32() {
    return this.#view(4).getUint32(0);
  }
  /** The next eight bytes, as a number, held whole in a `bigint` as a double does not hold it. */
  u64() {
    return this.#view(8).getBigUint64(0);
  }
  /**
   * The bytes of a field one byte counts, as a coded body's key id is written: one byte of
   * length, then that many. Where they are not all left, not even the length is taken.
   */
  countedU8() {
    return this.#counted(1, this.#rest[0] ?? this.refuse());
  }
  /**
   * The bytes of a field two bytes count, as a TPM writes a sized buffer (`TPM2B_`) and the
   * authenticator data a credential's id: two bytes of length, big-endian, then that many.
   * Where they are not all left, not even the length is taken.
   */
  countedU16() {
    if (this.#rest.length < 2) {
      return this.refuse();
    }
    return this.#counted(
      2,
      new DataView(this.#rest.buffer, this.#rest.byteOffset).getUint16(0)
    );
  }
  /** The bytes not read yet, which are left where they are. */
  left() {
    return this.#rest;
  }
  /** Refuses where a byte is left: nothing may follow a structure. */
  end() {
    if (this.#rest.length > 0) {
      this.refuse();
    }
  }
  /** Refuses the structure, for a check of what was read. */
  refuse() {
    return this.#refused();
  }
  /** The `length` bytes after a field's length of `counted` bytes: both are taken, or neither. */
  #counted(counted2, length) {
    if (counted2 + length > this.#rest.length) {
      return this.refuse();
    }
    this.#rest = this.#rest.subarray(counted2);
    return this.take(length);
  }
  /** The next `length` bytes, to read a number of them. */
  #view(length) {
    const bytes4 = this.take(length);
    return new DataView(bytes4.buffer, bytes4.byteOffset, length);
  }
};

// packages/ts/bytes/src/refused.ts
var RefusedAt = class extends Error {
  /** The kind's name, the same in every language. */
  kind;
  /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
  at;
  /** The refusal of the kind `kind`, said by `says`, at the byte `at`. */
  constructor(kind, says4, at3) {
    super(`${says4}, at byte ${at3}`);
    this.kind = kind;
    this.at = at3;
  }
};
var RefusedOnLine = class extends Error {
  /** The kind's name, the same in every language. */
  kind;
  /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
  at;
  /** The line the byte is on, from 1. */
  line;
  /**
   * The refusal of the kind `kind`, said by `says`, at the byte `at` of `text`, on the line
   * `ends` counts it on, or, where a reader knows that line already, on the line `text`.
   */
  constructor(kind, says4, text2, at3, ends) {
    const line2 = typeof text2 === "number" ? text2 : lineAt(text2, at3, ends === "all");
    super(`line ${line2}: ${says4}`);
    this.kind = kind;
    this.at = at3;
    this.line = line2;
  }
};
function lineAt(bytes4, at3, lone = true) {
  let line2 = 1;
  const end2 = Math.min(at3, bytes4.length);
  for (let index = 0; index < end2; index++) {
    const byte = bytes4[index];
    if (byte === 10 || lone && byte === 13 && bytes4[index + 1] !== 10) {
      line2++;
    }
  }
  return line2;
}

// packages/ts/bytes/src/hex.ts
function hex(bytes4) {
  return Array.from(bytes4, (byte) => byte.toString(16).padStart(2, "0")).join("");
}
function fromHex(text2) {
  if (text2.length % 2 !== 0 || !/^[0-9A-Fa-f]*$/u.test(text2)) {
    return void 0;
  }
  return Uint8Array.from(
    { length: text2.length / 2 },
    (_, at3) => Number.parseInt(text2.slice(2 * at3, 2 * at3 + 2), 16)
  );
}
function isLowerHex(text2) {
  return /^[0-9a-f]*$/u.test(text2);
}

// packages/ts/bytes/src/words.ts
var HALF3 = 4294967296;
function turned32(word2, by) {
  return (word2 << by | word2 >>> 32 - by) >>> 0;
}
function turned64(high2, low2, by) {
  const swapped = (by & 32) !== 0;
  const top = swapped ? low2 : high2;
  const bottom = swapped ? high2 : low2;
  const left = by & 31;
  if (left === 0) {
    return [top >>> 0, bottom >>> 0];
  }
  return [
    (top << left | bottom >>> 32 - left) >>> 0,
    (bottom << left | top >>> 32 - left) >>> 0
  ];
}
function halves(value) {
  return [Math.floor(value / HALF3), value % HALF3];
}

// packages/ts/bytes/src/sha256.ts
var K = Uint32Array.from([
  1116352408,
  1899447441,
  3049323471,
  3921009573,
  961987163,
  1508970993,
  2453635748,
  2870763221,
  3624381080,
  310598401,
  607225278,
  1426881987,
  1925078388,
  2162078206,
  2614888103,
  3248222580,
  3835390401,
  4022224774,
  264347078,
  604807628,
  770255983,
  1249150122,
  1555081692,
  1996064986,
  2554220882,
  2821834349,
  2952996808,
  3210313671,
  3336571891,
  3584528711,
  113926993,
  338241895,
  666307205,
  773529912,
  1294757372,
  1396182291,
  1695183700,
  1986661051,
  2177026350,
  2456956037,
  2730485921,
  2820302411,
  3259730800,
  3345764771,
  3516065817,
  3600352804,
  4094571909,
  275423344,
  430227734,
  506948616,
  659060556,
  883997877,
  958139571,
  1322822218,
  1537002063,
  1747873779,
  1955562222,
  2024104815,
  2227730452,
  2361852424,
  2428436474,
  2756734187,
  3204031479,
  3329325298
]);
var INITIAL = Uint32Array.from([
  1779033703,
  3144134277,
  1013904242,
  2773480762,
  1359893119,
  2600822924,
  528734635,
  1541459225
]);
function sha256(bytes4) {
  return new Sha256().update(bytes4).digest();
}
var Sha256 = class {
  /** The hash so far, of every whole block handed over, as big-endian words. */
  #hash = new DataView(new ArrayBuffer(32));
  /** The bytes of the block not yet whole. */
  #block = new Uint8Array(64);
  #filled = 0;
  /** How many bytes were handed over. */
  #length = 0;
  constructor() {
    INITIAL.forEach((word2, at3) => {
      this.#hash.setUint32(at3 * 4, word2);
    });
  }
  /** Adds `bytes` after those before them, and answers this hash for the next. */
  update(bytes4) {
    this.#length += bytes4.length;
    for (let at3 = 0; at3 < bytes4.length; ) {
      const taken5 = Math.min(64 - this.#filled, bytes4.length - at3);
      this.#block.set(bytes4.subarray(at3, at3 + taken5), this.#filled);
      this.#filled += taken5;
      at3 += taken5;
      if (this.#filled === 64) {
        compress(this.#hash, this.#block, 0);
        this.#filled = 0;
      }
    }
    return this;
  }
  /** The SHA-256 of every byte handed over, its 32 bytes, in memory of their own. */
  digest() {
    const tail = new Uint8Array(this.#filled + 9 > 64 ? 128 : 64);
    tail.set(this.#block.subarray(0, this.#filled));
    tail[this.#filled] = 128;
    const view = new DataView(tail.buffer);
    view.setUint32(tail.length - 8, Math.floor(this.#length / 536870912));
    view.setUint32(tail.length - 4, this.#length * 8 >>> 0);
    const digest = new Uint8Array(this.#hash.buffer.slice(0));
    const hash = new DataView(digest.buffer);
    for (let block2 = 0; block2 < tail.length; block2 += 64) {
      compress(hash, tail, block2);
    }
    return digest;
  }
};
var SCHEDULE = new DataView(new ArrayBuffer(64 * 4));
function compress(hash, bytes4, block2) {
  const view = new DataView(bytes4.buffer, bytes4.byteOffset + block2, 64);
  const w = SCHEDULE;
  const word2 = (t) => w.getUint32(t * 4);
  for (let t = 0; t < 64; t++) {
    if (t < 16) {
      w.setUint32(t * 4, view.getUint32(t * 4));
    } else {
      const [early, late] = [word2(t - 15), word2(t - 2)];
      const s0 = turned32(early, 32 - 7) ^ turned32(early, 32 - 18) ^ early >>> 3;
      const s1 = turned32(late, 32 - 17) ^ turned32(late, 32 - 19) ^ late >>> 10;
      w.setUint32(t * 4, word2(t - 16) + s0 + word2(t - 7) + s1);
    }
  }
  let [a, b, c, d, e, f, g, h] = Array.from(
    { length: 8 },
    (_, at3) => hash.getUint32(at3 * 4)
  );
  for (const [t, k] of K.entries()) {
    const s1 = turned32(e, 32 - 6) ^ turned32(e, 32 - 11) ^ turned32(e, 32 - 25);
    const choice = e & f ^ ~e & g;
    const first2 = h + s1 + choice + k + word2(t) >>> 0;
    const s0 = turned32(a, 32 - 2) ^ turned32(a, 32 - 13) ^ turned32(a, 32 - 22);
    const majority = a & b ^ a & c ^ b & c;
    [h, g, f, e, d, c, b, a] = [
      g,
      f,
      e,
      d + first2 >>> 0,
      c,
      b,
      a,
      first2 + s0 + majority >>> 0
    ];
  }
  [a, b, c, d, e, f, g, h].forEach((added, at3) => {
    hash.setUint32(at3 * 4, hash.getUint32(at3 * 4) + added);
  });
}

// packages/ts/bytes/src/uuid.ts
var UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu;
function uuidText(bytes4) {
  if (bytes4.length !== 16) {
    throw new RangeError(`a UUID is 16 bytes, and ${String(bytes4.length)} are none`);
  }
  const digits = hex(bytes4);
  return `${digits.slice(0, 8)}-${digits.slice(8, 12)}-${digits.slice(12, 16)}-${digits.slice(16, 20)}-${digits.slice(20)}`;
}
function uuidBytes(text2) {
  if (!UUID.test(text2)) {
    return void 0;
  }
  return fromHex(text2.replaceAll("-", ""));
}

// packages/ts/bytes/src/xml.ts
var Refusal = class extends Error {
  name = "Refusal";
  kind;
  /** The unit of the text where what is refused starts. */
  at;
  constructor(kind, at3) {
    super(`the XML is refused as ${kind} at ${String(at3)}`);
    this.kind = kind;
    this.at = at3;
  }
};
var UNALLOWED = /[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\ud800-\udfff]/;
var SPACE = /[ \t\n\r]/;
var NAME = /[A-Za-z_:\u00c0-\ud7ff\uf900-\ufffd\ud800-\udfff][-A-Za-z0-9_:.\u00b7\u00c0-\ud7ff\uf900-\ufffd\ud800-\udfff]*/y;
var ENTITIES = /* @__PURE__ */ new Map([
  ["amp", "&"],
  ["lt", "<"],
  ["gt", ">"],
  ["quot", '"'],
  ["apos", "'"]
]);
function nameAt(text2, at3) {
  NAME.lastIndex = at3;
  return NAME.exec(text2)?.[0];
}
function local(name3) {
  return name3.slice(name3.indexOf(":") + 1);
}
var Reader = class {
  #at = 0;
  #open = [];
  #rooted = false;
  #closing = false;
  /** Where the first character XML does not allow is, if anywhere. */
  #unallowed;
  text;
  depth;
  constructor(text2, depth) {
    this.text = text2;
    this.depth = depth;
    const found = UNALLOWED.exec(text2);
    this.#unallowed = found === null ? Infinity : found.index;
  }
  /** The next event of the document. */
  read() {
    const event = this.#step();
    if (this.#unallowed < this.#at) {
      throw new Refusal("malformed", this.#unallowed);
    }
    return event;
  }
  /** `element`, which was just read, with everything in it, read to its end. */
  complete(element) {
    const open = [element];
    for (let inner = open.at(-1); inner !== void 0; inner = open.at(-1)) {
      const event = this.read();
      if ("start" in event) {
        inner.content.push(event.start);
        open.push(event.start);
      } else if ("end" in event) {
        open.pop();
      } else if ("text" in event) {
        inner.content.push(event.text);
      }
    }
    return element;
  }
  #step() {
    const { text: text2 } = this;
    if (this.#closing) {
      this.#closing = false;
      this.#open.pop();
      return { end: true };
    }
    const at3 = this.#at;
    if (at3 >= text2.length) {
      if (this.#open.length > 0) {
        throw new Refusal("malformed", text2.length);
      }
      if (!this.#rooted) {
        throw new Refusal("no_root", text2.length);
      }
      return { eof: true };
    }
    if (text2[at3] !== "<") {
      return this.#characters(at3);
    }
    if (text2.startsWith("<?", at3)) {
      this.#at = this.#past(at3, 2, "?>");
      return { other: true };
    }
    if (text2.startsWith("<!--", at3)) {
      this.#at = this.#past(at3, 4, "-->");
      return { other: true };
    }
    if (text2.startsWith("<![CDATA[", at3)) {
      const end2 = this.#past(at3, 9, "]]>");
      if (this.#open.length === 0) {
        throw new Refusal("malformed", at3);
      }
      this.#at = end2;
      const said = text2.slice(at3 + 9, end2 - 3).replace(/\r\n?/g, "\n");
      return { text: { said, start: at3 } };
    }
    if (text2.startsWith("<!DOCTYPE", at3)) {
      throw new Refusal("doctype", at3);
    }
    if (text2.startsWith("</", at3)) {
      return this.#close(at3);
    }
    return this.#opening(at3);
  }
  /** Where the first `close` ends that is past the `opened` units that open what starts at `at`. */
  #past(at3, opened, close) {
    const end2 = this.text.indexOf(close, at3 + opened);
    if (end2 === -1) {
      throw new Refusal("malformed", at3);
    }
    return end2 + close.length;
  }
  #characters(at3) {
    const { text: text2 } = this;
    let end2 = text2.indexOf("<", at3);
    if (end2 === -1) {
      end2 = text2.length;
    }
    const raw = text2.slice(at3, end2);
    if (UNALLOWED.test(raw)) {
      throw new Refusal("malformed", this.#unallowed);
    }
    this.#at = end2;
    if (this.#open.length === 0) {
      const written6 = raw.search(/[^ \t\n\r]/);
      if (written6 >= 0) {
        throw new Refusal("malformed", at3 + written6);
      }
      return { other: true };
    }
    const close = raw.indexOf("]]>");
    if (close >= 0) {
      throw new Refusal("malformed", at3 + close);
    }
    return { text: { said: decoded(raw, at3, false), start: at3 } };
  }
  #close(at3) {
    const { text: text2 } = this;
    const name3 = nameAt(text2, at3 + 2);
    const end2 = text2.indexOf(">", at3);
    if (name3 === void 0 || end2 === -1 || !/^[ \t\n\r]*$/.test(text2.slice(at3 + 2 + name3.length, end2))) {
      throw new Refusal("malformed", at3);
    }
    if (this.#open.at(-1) !== name3) {
      throw new Refusal("malformed", at3);
    }
    this.#open.pop();
    this.#at = end2 + 1;
    return { end: true };
  }
  #opening(at3) {
    const { text: text2 } = this;
    if (this.#open.length === 0 && this.#rooted) {
      throw new Refusal("malformed", at3);
    }
    if (this.#open.length >= this.depth) {
      throw new Refusal("too_deep", at3);
    }
    const name3 = nameAt(text2, at3 + 1);
    if (name3 === void 0) {
      throw new Refusal("malformed", at3);
    }
    let place2 = at3 + 1 + name3.length;
    const attributes2 = [];
    const names2 = /* @__PURE__ */ new Set();
    for (; ; ) {
      const spaced = SPACE.test(text2.charAt(place2));
      place2 = spaceEnd(text2, place2);
      if (text2.startsWith("/>", place2) || text2.charAt(place2) === ">") {
        break;
      }
      const [attribute, next] = attributeAt(text2, place2, spaced, names2);
      attributes2.push(attribute);
      place2 = next;
    }
    const empty = text2.startsWith("/>", place2);
    this.#at = place2 + (empty ? 2 : 1);
    this.#open.push(name3);
    this.#rooted = true;
    this.#closing = empty;
    return { start: { local: local(name3), attributes: attributes2, start: at3, content: [] } };
  }
};
function spaceEnd(text2, place2) {
  let end2 = place2;
  while (SPACE.test(text2.charAt(end2))) {
    end2++;
  }
  return end2;
}
function attributeAt(text2, start, spaced, names2) {
  const name3 = spaced ? nameAt(text2, start) : void 0;
  if (name3 === void 0 || names2.has(name3)) {
    throw new Refusal("malformed", start);
  }
  names2.add(name3);
  let place2 = spaceEnd(text2, start + name3.length);
  if (text2.charAt(place2) !== "=") {
    throw new Refusal("malformed", place2);
  }
  place2 = spaceEnd(text2, place2 + 1);
  const quote = text2.charAt(place2);
  const closing = quote === '"' || quote === "'" ? text2.indexOf(quote, place2 + 1) : -1;
  const raw = closing === -1 ? "<" : text2.slice(place2 + 1, closing);
  if (raw.includes("<")) {
    throw new Refusal("malformed", place2);
  }
  return [{ local: local(name3), value: decoded(raw, place2 + 1, true) }, closing + 1];
}
function decoded(raw, at3, attribute) {
  return raw.replace(/&[^;]*;?|\r\n?|[\n\t]/g, (found, place2) => {
    if (found.startsWith("&")) {
      if (!found.endsWith(";")) {
        throw new Refusal("malformed", at3 + place2);
      }
      return referenced(found.slice(1, -1), at3 + place2);
    }
    if (attribute) {
      return " ";
    }
    return found.startsWith("\r") ? "\n" : found;
  });
}
function referenced(name3, at3) {
  if (/^#(?:\d+|x[\dA-Fa-f]+)$/.test(name3)) {
    const point = name3.startsWith("#x") ? Number.parseInt(name3.slice(2), 16) : Number(name3.slice(1));
    const character = point <= 1114111 ? String.fromCodePoint(point) : "\0";
    if (UNALLOWED.test(character) || point >= 55296 && point < 57344) {
      throw new Refusal("malformed", at3);
    }
    return character;
  }
  const named5 = ENTITIES.get(name3);
  if (named5 !== void 0) {
    return named5;
  }
  throw new Refusal(nameAt(name3, 0) === name3 ? "entity" : "malformed", at3);
}
function child(element, name3) {
  for (const node of element.content) {
    if ("local" in node && node.local === name3) {
      return node;
    }
  }
  return void 0;
}
function children(element, name3) {
  return element.content.filter(
    (node) => "local" in node && node.local === name3
  );
}
function path(element, names2) {
  let found = element;
  for (const name3 of names2) {
    found = found === void 0 ? void 0 : child(found, name3);
  }
  return found;
}
function ownText(element) {
  return element.content.map((node) => "said" in node ? node.said : "").join("");
}

// packages/ts/handoff/src/handoff.ts
var ModuleRequired = class extends Error {
  kind = "module_required";
  /** The engine whose module is required. */
  engine;
  constructor(engine, why) {
    super(`the module is required for ${engine}, and ${why}`);
    this.name = "ModuleRequired";
    this.engine = engine;
  }
};
function handoff(engine, version, exported) {
  let state = { why: "no module was given" };
  let last;
  let required2 = false;
  const refusal5 = (given2) => {
    if (typeof given2 !== "object" && typeof given2 !== "function" || given2 === null) {
      return "what was given is no module";
    }
    const candidate = given2;
    const missing = ["versions", ...exported].find(
      (name3) => typeof candidate[name3] !== "function"
    );
    if (missing !== void 0) {
      return `the module exports no ${missing}: it is not started, or was built without ${engine}`;
    }
    const versions = JSON.parse(candidate["versions"]());
    const theirs = versions?.[engine];
    if (typeof theirs !== "string") {
      return `the module names no version of ${engine}`;
    }
    return theirs === version ? void 0 : `the module carries ${engine} ${theirs}, and this package is ${version}`;
  };
  const taking = async (given2) => {
    const call = {};
    last = call;
    let module;
    let refused6;
    try {
      module = await given2;
      refused6 = refusal5(module);
    } catch {
      refused6 = "the module could not be loaded, or could not say its versions";
    }
    if (call !== last) {
      return void 0;
    }
    state = refused6 === void 0 ? { held: module } : { why: refused6 };
    return refused6 === void 0;
  };
  return {
    use: async (given2) => await taking(given2) ?? false,
    async require(given2) {
      required2 = true;
      const used = await taking(given2);
      if (used === void 0) {
        throw new ModuleRequired(engine, "a later call was made in its place");
      }
      if ("why" in state) {
        throw new ModuleRequired(engine, state.why);
      }
    },
    module() {
      if ("held" in state) {
        return state.held;
      }
      if (required2) {
        throw new ModuleRequired(engine, state.why);
      }
      return void 0;
    },
    required: () => required2,
    whyNot: () => "why" in state ? state.why : void 0
  };
}

// packages/ts/handoff/src/thrown.ts
var FAULT = "fault";
var Fault = class extends Error {
  kind = FAULT;
  constructor() {
    super("the library broke off where it panicked");
    this.name = "Fault";
  }
};
function trapped(error) {
  return error instanceof Error && error.name === "RuntimeError";
}
function translated(error, own) {
  if (trapped(error)) {
    const fault = new Fault();
    return own(FAULT, fault.message, {}) ?? fault;
  }
  const { kind, message: message3, detail } = Object(error);
  if (typeof kind !== "string") {
    return error;
  }
  const said = String(message3);
  return kind === "request" ? new TypeError(said) : own(kind, said, { ...detail }) ?? error;
}
function through(call, own) {
  try {
    return call();
  } catch (error) {
    throw translated(error, own);
  }
}

// packages/ts/secret/src/index.ts
var src_exports2 = {};
__export(src_exports2, {
  ACCOUNT_WORDS: () => ACCOUNT_WORDS,
  CREDENTIAL_WORDS: () => CREDENTIAL_WORDS,
  HoldsSecret: () => HoldsSecret,
  JWT: () => JWT,
  REDACTED: () => REDACTED,
  REDACTED_PREFIX: () => REDACTED_PREFIX,
  STAND_IN: () => STAND_IN,
  Secret: () => Secret,
  SecretBytes: () => SecretBytes,
  SecretText: () => SecretText,
  WHOLE_WORDS: () => WHOLE_WORDS,
  Withholder: () => Withholder,
  excerpt: () => excerpt,
  inspectedAs: () => inspectedAs,
  inspectedAsRedacted: () => inspectedAsRedacted,
  isSecret: () => isSecret,
  login: () => login,
  plainName: () => plainName,
  redaction: () => redaction,
  same: () => same2,
  withheld: () => withheld,
  withheldBy: () => withheldBy,
  withheldText: () => withheldText,
  withoutCredentials: () => withoutCredentials,
  withoutQuery: () => withoutQuery,
  withoutSecrets: () => withoutSecrets
});

// packages/ts/secret/src/secret.ts
var REDACTED = "[REDACTED]";
var REDACTED_PREFIX = "[REDACTED";
var STAND_IN = "stand-in";
var NAMED = `${REDACTED_PREFIX}:`;
var Secret = class _Secret {
  #value;
  /** When it expires, in milliseconds since 1970, where it is issued for a time. */
  #expires;
  /**
   * The name the configuration gives it, where it has one. It is shown wherever the value would
   * be, so it is never a part of the secret itself.
   */
  name;
  /**
   * The secret `name` where there is a name, and one with no name where there is none, whose
   * value is `value`, as the Rust crate's `Secret::named_if` makes one. A value made from another
   * secret keeps that secret's name this way, so whatever shows it names the secret it came from.
   */
  constructor(value, name3) {
    this.#value = value;
    this.name = name3;
  }
  /** A secret with no name: a key made in this process, or one whose name would say nothing. */
  static of(value) {
    return new _Secret(value);
  }
  /** The secret `name`, whose value is `value`. */
  static named(name3, value) {
    return new _Secret(value, name3);
  }
  /**
   * A stand-in for the secret `name`, for what writes a request it never sends, such as a dry run
   * or a preview: its value is {@link STAND_IN}, so a header written from it is held and sent as
   * one written from the real secret would be, where an empty value would leave a header that
   * cannot be written (`Bearer ` and nothing). It is shown by its name, as the real secret is.
   */
  static standIn(name3) {
    return new _Secret(STAND_IN, name3);
  }
  /**
   * The same secret, good until `at` and not from then on: a credential issued for a time, such as
   * a token minted for an hour. The instant is no secret, and {@link Secret.expires} answers it,
   * but the secret is shown by its name alone, as every secret is. A redactor holds the value until
   * a while after it, and the caller that sends the value asks {@link Secret.expiredAt} whether to
   * renew it first, at the instant its clock tells.
   *
   * @throws {RangeError} where `at` is an Invalid Date, which is no instant
   */
  withExpires(at3) {
    const held3 = new _Secret(this.#value, this.name);
    held3.#expires = instant(at3);
    return held3;
  }
  /** When it stops being good, where it was issued for a time: a copy, which the caller may change. */
  get expires() {
    return this.#expires === void 0 ? void 0 : new Date(this.#expires);
  }
  /**
   * Whether it is no longer good at `now`: from the instant it expires on, that instant included,
   * as a token valid until a time is refused at it. A secret issued for no time never expires.
   *
   * @throws {RangeError} where `now` is an Invalid Date, which is no instant
   */
  expiredAt(now) {
    return expired(this.#expires, now);
  }
  /**
   * The value, for the code that sends it and nothing else.
   *
   * This is the only way out. Whatever is done with what it answers, writing it to a log
   * included, is done by a caller that wrote `expose`.
   */
  expose() {
    return this.#value;
  }
  /** How it is shown wherever a value would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
  redacted() {
    return redaction(this.name);
  }
  /**
   * Whether `other` has the same name, the same expiry and the same value. Every byte of the values
   * is compared whatever the first difference, so the time taken says nothing of where they differ.
   */
  sameAs(other) {
    return this.name === other.name && this.#expires === other.#expires && same2(utf8(this.#value), utf8(other.#value));
  }
  /**
   * Whether `presented`, such as a token that came with a request, is the value as UTF-8, compared
   * as {@link same} compares them: in time that tells neither where the two differ nor how long
   * the value is. The name and the expiry are not asked, since what was presented has neither.
   */
  matches(presented) {
    return same2(utf8(this.#value), presented);
  }
  /** The redaction. */
  toString() {
    return this.redacted();
  }
  /** The redaction. */
  toJSON() {
    return this.redacted();
  }
};
function redaction(name3) {
  return name3 === void 0 ? REDACTED : `${NAMED}${name3}]`;
}
function expired(expires, now) {
  const at3 = instant(now);
  return expires !== void 0 && at3 >= expires;
}
function instant(at3) {
  const milliseconds = at3.getTime();
  if (Number.isNaN(milliseconds)) {
    throw new RangeError("an Invalid Date is no instant");
  }
  return milliseconds;
}
function same2(held3, presented) {
  let differs = held3.length ^ presented.length;
  presented.forEach((byte, at3) => {
    differs |= byte ^ Number(held3[at3 % held3.length]);
  });
  return differs === 0;
}
function inspectedAsRedacted(type) {
  Object.defineProperty(type.prototype, /* @__PURE__ */ Symbol.for("nodejs.util.inspect.custom"), {
    value() {
      return this.redacted();
    }
  });
}
function inspectedAs(type, name3, view) {
  Object.defineProperty(type.prototype, /* @__PURE__ */ Symbol.for("nodejs.util.inspect.custom"), {
    value(_depth, options, inspect) {
      return `${name3} ${inspect(view(this), options)}`;
    }
  });
}
inspectedAsRedacted(Secret);

// packages/ts/secret/src/bytes.ts
var SecretBytes = class _SecretBytes {
  #value;
  /** When it expires, in milliseconds since 1970, where it is issued for a time. */
  #expires;
  /**
   * The name the configuration gives it, where it has one. It is shown wherever the bytes would
   * be, so it is never a part of the secret itself.
   */
  name;
  /**
   * The secret `name` where there is a name, and one with no name where there is none, whose
   * bytes are a copy of `value`, as the Rust crate's `Secret::named_if` makes one.
   */
  constructor(value, name3) {
    this.#value = new Uint8Array(value);
    this.name = name3;
  }
  /** A secret with no name: a key made in this process, or one whose name would say nothing. */
  static of(value) {
    return new _SecretBytes(value);
  }
  /** The secret `name`, whose bytes are `value`. */
  static named(name3, value) {
    return new _SecretBytes(value, name3);
  }
  /**
   * The same secret, good until `at` and not from then on, as {@link Secret.withExpires} makes
   * one: when it expires is no secret, and the bytes are shown by its name alone.
   *
   * @throws {RangeError} where `at` is an Invalid Date, which is no instant
   */
  withExpires(at3) {
    const held3 = new _SecretBytes(this.#value, this.name);
    held3.#expires = instant(at3);
    return held3;
  }
  /** When it stops being good, where it is issued for a time. */
  get expires() {
    return this.#expires === void 0 ? void 0 : new Date(this.#expires);
  }
  /**
   * Whether it is no longer good at `now`, that instant included. A secret issued for no time
   * never expires.
   *
   * @throws {RangeError} where `now` is an Invalid Date, which is no instant
   */
  expiredAt(now) {
    return expired(this.#expires, now);
  }
  /**
   * The bytes, for the code that uses them and nothing else. A copy, which the caller may wipe
   * once it is done with them.
   *
   * This is the only way out. Whatever is done with what it answers, writing it to a log
   * included, is done by a caller that wrote `expose`.
   */
  expose() {
    return new Uint8Array(this.#value);
  }
  /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
  redacted() {
    return redaction(this.name);
  }
  /**
   * Whether `other` has the same name, the same expiry and the same bytes. Every byte is compared
   * whatever the first difference, so the time taken says nothing of where they differ.
   */
  sameAs(other) {
    return this.name === other.name && this.#expires === other.#expires && same2(this.#value, other.#value);
  }
  /**
   * Whether `presented` is its bytes, compared as {@link same} compares them: in time that tells
   * neither where the two differ nor how long the bytes are. The name and the expiry are not
   * asked, since what was presented has neither.
   */
  matches(presented) {
    return same2(this.#value, presented);
  }
  /** The redaction. */
  toString() {
    return this.redacted();
  }
  /** The redaction. */
  toJSON() {
    return this.redacted();
  }
};
inspectedAsRedacted(SecretBytes);
var HoldsSecret = class {
  #secret;
  constructor(secret) {
    this.#secret = secret;
  }
  /** The name of the secret it was read from, where it has one. */
  name() {
    return this.#secret.name;
  }
  /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
  redacted() {
    return this.#secret.redacted();
  }
  /** The redaction. */
  toString() {
    return this.redacted();
  }
  /** The redaction. */
  toJSON() {
    return this.redacted();
  }
  /** The secret it holds, for the class that extends it to read the bytes from, and nothing else. */
  exposeSecret() {
    return this.#secret;
  }
};
inspectedAsRedacted(HoldsSecret);

// packages/ts/secret/src/jwt.ts
var JWT = String.raw`(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))`;
var TOKENS = new RegExp(JWT, "g");
function withoutJwts(line2, marker) {
  return line2.replaceAll(
    TOKENS,
    (whole7, token2) => whole7.slice(0, whole7.length - token2.length) + marker
  );
}

// packages/ts/secret/src/names.ts
var CREDENTIAL_WORDS = [
  "KEY",
  "PASS",
  "SECRET",
  "TOKEN",
  "PRIVATE",
  "CREDENTIAL",
  "BEARER"
];
var ACCOUNT_WORDS = ["AUTH", "USER", "SESSION", "COOKIE"];
var WHOLE_WORDS = ["SID", "PHPSESSID"];
function plainName(name3) {
  return lower(name3.replace(/[_\- ]/g, ""));
}
function isSecret(name3) {
  const raised = upper(name3);
  const joined2 = plainName(name3);
  return [...CREDENTIAL_WORDS, ...ACCOUNT_WORDS].some((word2) => joined2.includes(lower(word2))) || raised.split(/[^A-Z0-9]/).some((word2) => WHOLE_WORDS.includes(word2));
}

// packages/ts/secret/src/login.ts
var SECRET_HEADERS = /* @__PURE__ */ new Set([
  "AUTHORIZATION",
  "PROXY-AUTHORIZATION",
  "COOKIE",
  "SET-COOKIE"
]);
var KEY_LENGTH = 20;
function words(text2) {
  return Array.from(text2, (unit) => isWhite(unit) ? " " : unit).join("").split(" ").filter((word2) => word2 !== "");
}
function hidesTheLine(name3) {
  return SECRET_HEADERS.has(upper(name3));
}
function readsAsName(text2) {
  return /^[\p{Alphabetic}\p{N}_.-]+$/u.test(text2);
}
function namesAField(word2) {
  return !/^\p{Alphabetic}[^\P{Lowercase}\P{Alphabetic}]*$/u.test(word2);
}
function readsAsSetting(name3, value) {
  return namesAField(name3) || words(value).length === 1;
}
function namesAKey(segment) {
  const raised = upper(segment);
  return CREDENTIAL_WORDS.some((marker) => raised.includes(marker));
}
function end(text2, ends) {
  const at3 = text2.split("").findIndex(ends);
  return at3 < 0 ? text2.length : at3;
}
function login(value) {
  const address = cut(value, "://");
  if (address === void 0) {
    return void 0;
  }
  const [scheme2, rest] = address;
  const at3 = loginEnds(rest);
  return at3 === void 0 ? void 0 : [scheme2, rest.slice(0, at3), rest.slice(at3)];
}
function opensPath(unit) {
  return "/?#".includes(unit);
}
function endsHost(unit) {
  return opensPath(unit) || isWhite(unit);
}
function loginEnds(rest) {
  const ends = end(rest, opensPath);
  const authority = rest.slice(0, ends);
  const closes = authority.lastIndexOf("@");
  if (closes >= 0) {
    return closes;
  }
  const password = cut(authority, ":")?.[1];
  if (password === void 0 || authority.startsWith("[") || /^\d*$/.test(password)) {
    return void 0;
  }
  const after2 = cut(rest.slice(ends), "@");
  if (after2 === void 0) {
    return void 0;
  }
  const [between2, host2] = after2;
  if (between2.split("").some((unit) => isWhite(unit)) || between2.includes("://")) {
    return void 0;
  }
  const at3 = ends + between2.length;
  return at3 + 1 + host2.slice(0, end(host2, endsHost)).lastIndexOf("@");
}
function parts(value) {
  const address = cut(value, "://");
  if (address === void 0) {
    return void 0;
  }
  const [scheme2, rest] = address;
  const ends = end(rest, (unit) => unit === "?" || unit === "#");
  const located = cut(rest.slice(0, ends), "/");
  if (located === void 0) {
    return void 0;
  }
  const [authority, path2] = located;
  return { scheme: scheme2, authority, path: path2, tail: rest.slice(ends) };
}
function readsAsKey(segment) {
  return segment.length >= KEY_LENGTH && /^[A-Za-z0-9]+$/.test(segment) && /\d/.test(segment) && /[A-Za-z]/.test(segment);
}

// packages/ts/secret/src/text.ts
var SecretText = class _SecretText {
  /** The pieces of the text, in their order. */
  segments;
  constructor(segments = []) {
    this.segments = Object.freeze([...segments]);
  }
  /** The text with nothing in it, to be added to. */
  static empty() {
    return new _SecretText();
  }
  /** The text `value` is: plain where it is a text, a secret where it is a secret. */
  static of(value) {
    return value instanceof _SecretText ? value : new _SecretText([value]);
  }
  /**
   * The text followed by the plain `text`.
   *
   * It is not named `then`: an object with a `then` method is taken for a promise, and an `await`
   * of one waits for an answer it never gives.
   */
  and(text2) {
    return new _SecretText([...this.segments, text2]);
  }
  /** The text followed by `secret`. */
  andSecret(secret) {
    return new _SecretText([...this.segments, secret]);
  }
  /** The text with every secret's value, for the code that sends it and nothing else. */
  expose() {
    return this.segments.map((segment) => segment instanceof Secret ? segment.expose() : segment).join("");
  }
  /** The text with every secret redacted. */
  redacted() {
    return this.redactedWith((secret) => secret.redacted());
  }
  /**
   * The text with what `standIn` answers for each secret written in its place, and every plain
   * piece as it is.
   *
   * {@link SecretText.redacted} writes each secret as it redacts itself, by its name where it has
   * one. A text shown where a name would mislead, or where nothing of a secret may stand, writes
   * its own stand-in: the bare marker, or nothing at all. Whatever `standIn` answers is written,
   * so one that hands back a secret's value writes it, and says so with the `expose` it calls.
   */
  redactedWith(standIn) {
    return this.segments.map((segment) => segment instanceof Secret ? standIn(segment) : segment).join("");
  }
  /** The secrets of the text, in their order. */
  secrets() {
    return this.segments.filter((segment) => segment instanceof Secret);
  }
  /**
   * Whether any piece of the text is a secret, whatever its value.
   *
   * It is what a guard asks before a text leaves in clear, and what decides whether a text made
   * from this one is held as a secret too. An empty secret is a secret all the same: what it is
   * was the caller's to say.
   */
  holdsSecret() {
    return this.segments.some((segment) => segment instanceof Secret);
  }
  /** The redacted text. */
  toString() {
    return this.redacted();
  }
  /** The redacted text. */
  toJSON() {
    return this.redacted();
  }
};
inspectedAsRedacted(SecretText);
function withoutSecrets(text2, secrets, standIn) {
  return [...secrets].filter((secret) => secret.expose() !== "").map((secret) => ({ secret, bytes: byteLength(secret.expose()) })).sort((one2, other) => other.bytes - one2.bytes).reduce((said, { secret }) => said.split(secret.expose()).join(standIn(secret)), text2);
}

// packages/ts/secret/src/withheld.ts
var Withholder = class _Withholder {
  /** What is shown in place of a value. */
  marker;
  static of(marker = REDACTED) {
    return trimmedWhite(marker) === "" ? void 0 : new _Withholder(marker);
  }
  constructor(marker) {
    this.marker = marker;
  }
  /**
   * One line of prose as it is safe to show, with the marker words answering about names: the
   * door for text no allow-list can answer for.
   */
  withheld(line2) {
    return this.withheldBy(line2, (name3) => !isSecret(name3));
  }
  /** Every line of `text`, each withheld where it carries a credential. */
  withheldText(text2) {
    return lines(text2).map((line2) => this.withheld(line2)).join("\n");
  }
  /**
   * At most `most` characters of `said`, withheld before it is cut, so that a credential the cut
   * goes through is withheld whole: a URL's password is known by the `@` after it, which a cut
   * before it takes away. A character is a code point, as Rust counts one, of `said` read as its
   * UTF-8, half a character as U+FFFD. It throws a `RangeError` where `most` is no count: a whole
   * number, and not negative.
   *
   * A credential that starts inside the excerpt ends within a few hundred characters of it, so
   * four times as many, and 1024 at the least, are withheld before the cut. The cut is withheld
   * again: what reads as a sentence whole, such as `token: a b`, can read as a credential cut
   * short, and is withheld as one, which may make the excerpt longer.
   */
  excerpt(said, most) {
    const [count2] = counts(most);
    const read7 = first(wellFormed(said), Math.max(4 * count2, 1024));
    return this.withheldText(first(this.withheldText(read7), count2));
  }
  /**
   * One line as it is safe to show: a setting whose name is not vouched for keeps its name and
   * loses its value.
   *
   * The separator is whichever of `:` and `=` comes first, because either can appear inside the
   * other's value. What stands before it is a name only where it is one and what follows is a
   * value rather than a clause; a sentence is read for the credentials inside it instead.
   */
  withheldBy(given2, vouchedFor) {
    const line2 = withoutJwts(given2, this.marker);
    const at3 = line2.search(/[:=]/);
    if (at3 < 0) {
      return line2;
    }
    const [name3, separator, value] = [line2.slice(0, at3), line2.charAt(at3), line2.slice(at3 + 1)];
    if (this.alreadyWithheld(value)) {
      return line2;
    }
    const named5 = trimmedWhite(name3);
    if (hidesTheLine(named5)) {
      return `${name3}${separator} ${this.marker}`;
    }
    if (!readsAsName(named5) || !readsAsSetting(named5, value) || vouchedFor(named5)) {
      return this.withheldWithin(line2);
    }
    return `${name3}${separator} ${this.marker}`;
  }
  /**
   * A value with anything after its question mark withheld: an address is worth showing and the
   * key riding in its query string is not, and which parameter holds it cannot be told.
   */
  withoutQuery(value) {
    const [address] = cut(value, "?") ?? [];
    return address === void 0 ? value : `${address}?${this.marker}`;
  }
  /**
   * A value with every place a URL can carry a credential in withheld: the query, a fragment of
   * parameters, the login in front of each host, and a path segment that is a key.
   */
  withoutCredentials(value) {
    return this.withoutFragment(this.withoutQuery(this.addressed(value)));
  }
  /**
   * A value with a fragment of parameters withheld wholesale, as a query is: a sign-in hands its
   * token back to a page after the `#`. Only in an address, and only where the fragment holds a
   * parameter, since `#top` and `#/settings` are a place on a page.
   */
  withoutFragment(value) {
    const found = cut(value, "#");
    if (found === void 0) {
      return value;
    }
    const [address, fragment] = found;
    return address.includes("://") && fragment.includes("=") ? `${address}#${this.marker}` : value;
  }
  /** The value with the login and the path keys of its addresses withheld. */
  addressed(value) {
    return this.withoutPathKeys(this.withoutLogins(value));
  }
  /**
   * The value with the login in front of every host in it withheld, whole: a token can be the
   * name. Every address and not only the first, since a value can be a list of them or carry one
   * inside another's path.
   */
  withoutLogins(value) {
    let shown = "";
    let rest = value;
    for (let found = cut(rest, "://"); found !== void 0; found = cut(rest, "://")) {
      const [before, after2] = found;
      const at3 = loginEnds(after2);
      shown += `${before}://${at3 === void 0 ? "" : this.marker}`;
      rest = after2.slice(at3);
    }
    return shown + rest;
  }
  /**
   * The value with every path segment that is a key withheld: one after a segment that names a
   * credential, and one that is long and dense enough to read as a key on its own.
   */
  withoutPathKeys(value) {
    const address = parts(value);
    if (address === void 0) {
      return value;
    }
    let afterAName = false;
    const segments = address.path.split("/").map((segment) => {
      const named5 = namesAKey(segment);
      const keyed3 = afterAName && !named5 || readsAsKey(segment);
      afterAName = named5;
      return keyed3 && !this.alreadyWithheld(segment) ? this.marker : segment;
    });
    return `${address.scheme}://${address.authority}/${segments.join("/")}${address.tail}`;
  }
  /**
   * Whether what stands after a separator is the front of the marker, left by an earlier pass:
   * text is withheld more than once, and a marker of several words must not be cut in half.
   */
  alreadyWithheld(value) {
    return this.marker.startsWith(trimmedWhite(value));
  }
  /**
   * A line of prose, with any credential in it withheld: a query wholesale, a login or a key in
   * an address, a header whose value is a credential with the rest of the line, and a field
   * written out mid-sentence. A line that needed nothing is returned as it came, and one that
   * did is rebuilt from its words.
   *
   * The rules for one word are applied in turn, each to what the one before it left, rather than
   * the first that matches answering alone: each shows the rest of the word as it was written,
   * and the rest can hold what another rule is for. In `https://ana:<password>@host/v1?apikey=`
   * the setting rule shows everything in front of its equals sign as a name, password and all.
   * So the address rules go first, the setting rule next, then each pair of the word, since the
   * setting rule reads only its first name, and the query and fragment rules last, which leaves
   * nothing for a second pass to take.
   */
  withheldWithin(line2) {
    const safe = [];
    let redactNext = false;
    for (const token2 of words(line2)) {
      if (redactNext) {
        redactNext = false;
        safe.push(this.alreadyWithheld(token2) ? token2 : this.marker);
        continue;
      }
      const header3 = token2.endsWith(":") ? token2.slice(0, -1) : void 0;
      if (header3 !== void 0 && hidesTheLine(header3)) {
        safe.push(token2, this.marker);
        break;
      }
      const addressed2 = this.addressed(token2);
      const set = this.joined(addressed2) ?? addressed2;
      const paired = this.paired(set);
      const shown = this.withoutFragment(this.queried(paired) ?? paired);
      if (shown !== token2) {
        safe.push(shown);
        continue;
      }
      redactNext = header3 !== void 0 && isSecret(header3) && namesAField(header3);
      safe.push(token2);
    }
    const rebuilt = safe.join(" ");
    return rebuilt.includes(this.marker) ? rebuilt : line2;
  }
  /**
   * One token that is a whole setting, `api_key=abc123` or `api_key:abc123`, withheld.
   *
   * The value starts at the first `:` or `=` whose name is secret, whichever of the two that is:
   * a key in base64 ends on `=`, and the colon after an address's scheme names nothing while an
   * equals sign further on does.
   */
  joined(token2) {
    const at3 = [token2.indexOf(":"), token2.indexOf("=")].filter((found) => found !== -1).sort((one2, other) => one2 - other).find((found) => isSecret(token2.slice(0, found)));
    if (at3 === void 0) {
      return void 0;
    }
    return !this.alreadyWithheld(token2.slice(at3 + 1)) ? `${token2.slice(0, at3 + 1)}${this.marker}` : void 0;
  }
  /**
   * A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is secret
   * withheld: each piece between `&` or `;` is asked as a setting of its own.
   */
  paired(word2) {
    return word2.replace(/[^&;]+/g, (pair) => this.joined(pair) ?? pair);
  }
  /** One token carrying a query of parameters, with the query withheld wholesale. */
  queried(token2) {
    return cut(token2, "?")?.[1].includes("=") === true ? this.withoutQuery(token2) : void 0;
  }
};
function lines(text2) {
  const all2 = text2.split("\n");
  const last = String(all2.pop());
  const ended2 = all2.map((line2) => line2.endsWith("\r") ? line2.slice(0, -1) : line2);
  return last === "" ? ended2 : [...ended2, last];
}
var standard = Withholder.of();
function withheld(line2) {
  return standard.withheld(line2);
}
function withheldBy(line2, vouchedFor) {
  return standard.withheldBy(line2, vouchedFor);
}
function withheldText(text2) {
  return standard.withheldText(text2);
}
function excerpt(said, most) {
  return standard.excerpt(said, most);
}
function withoutQuery(value) {
  return standard.withoutQuery(value);
}
function withoutCredentials(value) {
  return standard.withoutCredentials(value);
}

// packages/ts/crypto/src/index.ts
var src_exports3 = {};
__export(src_exports3, {
  AGREEMENT_PRIVATE_LENGTH: () => AGREEMENT_PRIVATE_LENGTH,
  AGREEMENT_PUBLIC_LENGTH: () => AGREEMENT_PUBLIC_LENGTH,
  ALGORITHMS: () => ALGORITHMS,
  AUTH_LENGTH: () => AUTH_LENGTH,
  AgreementPrivateKey: () => AgreementPrivateKey,
  AgreementPublicKey: () => AgreementPublicKey,
  AuthSecret: () => AuthSecret,
  CIPHERS: () => CIPHERS,
  COSE_KEY_LIMITS: () => COSE_KEY_LIMITS,
  Claims: () => Claims,
  Compact: () => Compact,
  CoseKey: () => CoseKey,
  CryptoError: () => CryptoError,
  DIGEST_HASHES: () => DIGEST_HASHES,
  DIGEST_LENGTH: () => DIGEST_LENGTH,
  Digest: () => Digest,
  ED25519_LENGTH: () => ED25519_LENGTH,
  ED25519_PKCS8_PREFIX: () => ED25519_PKCS8_PREFIX,
  ED25519_SEED_LENGTH: () => ED25519_SEED_LENGTH,
  Ed25519Pkcs8: () => Ed25519Pkcs8,
  FEWEST_RECORD_BYTES: () => FEWEST_RECORD_BYTES,
  FEWEST_RSA_BITS: () => FEWEST_RSA_BITS,
  Jwk: () => Jwk,
  JwkSet: () => JwkSet,
  JwsError: () => JwsError,
  JwtClaims: () => JwtClaims,
  Key: () => Key,
  KeyError: () => KeyError,
  Limits: () => Limits4,
  ML_DSA_44_LENGTH: () => ML_DSA_44_LENGTH,
  ML_DSA_65_LENGTH: () => ML_DSA_65_LENGTH,
  ML_DSA_87_LENGTH: () => ML_DSA_87_LENGTH,
  MOST_COMPACT_BYTES: () => MOST_COMPACT_BYTES,
  MOST_KEY_BYTES: () => MOST_KEY_BYTES,
  MOST_PUSH_BYTES: () => MOST_PUSH_BYTES,
  MOST_RSA_BITS: () => MOST_RSA_BITS,
  MOST_RSA_BYTES: () => MOST_RSA_BYTES,
  MOST_SIGNATURE_BYTES: () => MOST_SIGNATURE_BYTES,
  MOST_TEXT_BYTES: () => MOST_TEXT_BYTES,
  P256_UNPAIRED_PKCS8_PREFIX: () => P256_UNPAIRED_PKCS8_PREFIX,
  PUSH_RECORD_SIZE: () => PUSH_RECORD_SIZE,
  Parts: () => Parts,
  PrivateKey: () => PrivateKey,
  PublicKey: () => PublicKey,
  SALT_LENGTH: () => SALT_LENGTH,
  SharedKey: () => SharedKey,
  Subject: () => Subject,
  Subscription: () => Subscription,
  VAPID_HEADER: () => HEADER,
  VAPID_LIFETIME: () => LIFETIME,
  VAPID_MOST_AUDIENCE_BYTES: () => MOST_AUDIENCE_BYTES,
  VAPID_MOST_LIFETIME: () => MOST_LIFETIME,
  VAPID_MOST_SUBJECT_BYTES: () => MOST_SUBJECT_BYTES,
  VapidError: () => VapidError,
  VapidKey: () => VapidKey,
  base64: () => base642,
  base64url: () => base64url,
  bucket: () => bucket,
  cipherNamed: () => cipherNamed,
  compact: () => compact,
  coseOf: () => coseOf,
  curveLength: () => curveLength,
  curveOf: () => curveOf,
  der: () => reading_exports,
  digestBy: () => digestBy,
  digestHashNamed: () => digestHashNamed,
  ed25519Weak: () => ed25519Weak,
  fits: () => fits,
  fromBase64: () => fromBase642,
  fromBase64Into: () => fromBase64Into,
  fromBase64url: () => fromBase64url,
  fromBase64urlInto: () => fromBase64urlInto,
  fromCose: () => fromCose,
  fromHex: () => fromHex2,
  fromHttp: () => fromHttp,
  fromJws: () => fromJws,
  hashOf: () => hashOf,
  hex: () => hex2,
  httpNameOf: () => httpNameOf,
  isLowerHex: () => isLowerHex2,
  jwsNameOf: () => jwsNameOf,
  jwtHeader: () => jwtHeader,
  keyOf: () => keyOf,
  kindOf: () => kindOf,
  nameOf: () => nameOf,
  password: () => password_exports,
  pem: () => pem_exports,
  readCoded: () => readCoded,
  rollout: () => rollout,
  sealingInfo: () => sealingInfo,
  sign: () => sign,
  signatureFromDer: () => signatureFromDer,
  signatureToDer: () => signatureToDer,
  signingInput: () => signingInput,
  signs: () => signs,
  vapidAuthorization: () => vapidAuthorization,
  vapidToken: () => vapidToken,
  x509: () => x509_exports
});

// packages/ts/crypto/src/algorithm.ts
var TABLE = {
  HmacSha256: ["shared", "HS256", "hmac-sha256", "SHA-256", 5],
  HmacSha384: ["shared", "HS384", void 0, "SHA-384", 6],
  HmacSha512: ["shared", "HS512", void 0, "SHA-512", 7],
  RsaPkcs1Sha256: ["rsa", "RS256", "rsa-v1_5-sha256", "SHA-256", -257],
  RsaPkcs1Sha384: ["rsa", "RS384", void 0, "SHA-384", -258],
  RsaPkcs1Sha512: ["rsa", "RS512", void 0, "SHA-512", -259],
  RsaPkcs1Sha1: ["rsa", void 0, void 0, "SHA-1", -65535, "RS1"],
  RsaPssSha256: ["rsa", "PS256", void 0, "SHA-256", -37],
  RsaPssSha384: ["rsa", "PS384", void 0, "SHA-384", -38],
  RsaPssSha512: ["rsa", "PS512", "rsa-pss-sha512", "SHA-512", -39],
  EcdsaP256Sha256: ["ec_p256", "ES256", "ecdsa-p256-sha256", "SHA-256", -7],
  EcdsaP256Sha384: ["ec_p256", void 0, void 0, "SHA-384", void 0, "ES384 on P-256"],
  EcdsaP384Sha256: ["ec_p384", void 0, void 0, "SHA-256", void 0, "ES256 on P-384"],
  EcdsaP384Sha384: ["ec_p384", "ES384", "ecdsa-p384-sha384", "SHA-384", -35],
  Ed25519: ["ed25519", "EdDSA", "ed25519", "SHA-512", -8],
  MlDsa44: ["ml_dsa_44", void 0, void 0, "SHAKE256", -48, "ML-DSA-44"],
  MlDsa65: ["ml_dsa_65", void 0, void 0, "SHAKE256", -49, "ML-DSA-65"],
  MlDsa87: ["ml_dsa_87", void 0, void 0, "SHAKE256", -50, "ML-DSA-87"]
};
var CHECKED_ONLY = /* @__PURE__ */ new Set([
  "RsaPkcs1Sha1",
  "MlDsa44",
  "MlDsa65",
  "MlDsa87"
]);
var BY_CURVE = {
  [-9]: "EcdsaP256Sha256",
  [-51]: "EcdsaP384Sha384",
  [-19]: "Ed25519"
};
var ALGORITHMS = Object.keys(TABLE);
function keyOf(algorithm) {
  return TABLE[algorithm][0];
}
function fromJws(name3) {
  return name3 === "Ed25519" ? "Ed25519" : ALGORITHMS.find((algorithm) => jwsNameOf(algorithm) === name3);
}
function jwsNameOf(algorithm) {
  return TABLE[algorithm][1];
}
function nameOf(algorithm) {
  return String(TABLE[algorithm][1] ?? TABLE[algorithm][5]);
}
function coseOf(algorithm) {
  return TABLE[algorithm][4];
}
function fromCose(number3) {
  return BY_CURVE[number3] ?? ALGORITHMS.find((algorithm) => coseOf(algorithm) === number3);
}
function signs(algorithm) {
  return !CHECKED_ONLY.has(algorithm);
}
function httpNameOf(algorithm) {
  return TABLE[algorithm][2];
}
function fromHttp(name3) {
  return ALGORITHMS.find((algorithm) => httpNameOf(algorithm) === name3);
}
function fits(algorithm, kind) {
  return keyOf(algorithm) === kind;
}
function hashOf(algorithm) {
  return TABLE[algorithm][3];
}
function curveLength(curve) {
  return curve === "P-256" ? 32 : 48;
}
function kindOf(curve) {
  return curve === "P-256" ? "ec_p256" : "ec_p384";
}
function curveOf(kind) {
  switch (kind) {
    case "ec_p256":
      return "P-256";
    case "ec_p384":
      return "P-384";
    default:
      return void 0;
  }
}

// packages/ts/crypto/src/encoding.ts
function base642(bytes4) {
  return base64(bytes4);
}
function fromBase642(text2) {
  return fromBase64(text2);
}
function fromBase64Into(text2, into) {
  return written(fromBase642(text2), into);
}
function written(read7, into) {
  if (read7 === void 0 || read7.length > into.length) {
    return void 0;
  }
  into.set(read7);
  return read7.length;
}
function hex2(bytes4) {
  return hex(bytes4);
}
function fromHex2(text2) {
  return fromHex(text2);
}
function isLowerHex2(text2) {
  return isLowerHex(text2);
}

// packages/ts/crypto/src/base64url.ts
function base64url(bytes4) {
  return base64(bytes4, false).replaceAll("+", "-").replaceAll("/", "_");
}
function fromBase64url(text2) {
  if (!/^[A-Za-z0-9_-]*$/.test(text2)) {
    return void 0;
  }
  const standard2 = text2.replaceAll("-", "+").replaceAll("_", "/");
  return fromBase64(standard2.padEnd(Math.ceil(standard2.length / 4) * 4, "="));
}
function fromBase64urlInto(text2, into) {
  return written(fromBase64url(text2), into);
}

// packages/ts/crypto/src/error.ts
var SAYS = {
  armour: "it is not one PEM block of a key, with nothing around it but whitespace",
  encoding: "its bytes are not written as the structure of a key is",
  json: "it is not a JWK of a key type with every member that type needs",
  unsupported: "it is of an algorithm, a curve or a type that is not read here",
  invalid: "a value in it has a length or a size that no key of its type has",
  too_large: "it is larger than a key is read"
};
var KeyError = class _KeyError extends TypeError {
  name = "KeyError";
  /** Why the key could not be read. */
  kind;
  /** The name of the secret the key was read from, where it has one. */
  secretName;
  constructor(kind, secretName) {
    super(`${theKey(secretName)} cannot be read: ${SAYS[kind]}`);
    this.kind = kind;
    this.secretName = secretName;
  }
  /** The same error, naming the secret the key was read from. */
  named(secretName) {
    return new _KeyError(this.kind, secretName);
  }
};
function naming(name3, read7) {
  try {
    return read7();
  } catch (error) {
    throw error instanceof KeyError ? error.named(name3) : error;
  }
}
function theKey(secretName) {
  return secretName === void 0 ? "the key" : `the key ${secretName}`;
}

// packages/ts/crypto/src/agreement.ts
var AGREEMENT_PUBLIC_LENGTH = 65;
var AGREEMENT_PRIVATE_LENGTH = 32;
var AUTH_LENGTH = 16;
var SALT_LENGTH = 16;
var FEWEST_RECORD_BYTES = 18;
var PUSH_RECORD_SIZE = 4096;
var MOST_PUSH_BYTES = 3993;
var AgreementPublicKey = class _AgreementPublicKey {
  #bytes;
  constructor(bytes4) {
    this.#bytes = bytes4;
  }
  /**
   * The key whose point `bytes` writes: refused as `invalid` where they are not
   * {@link AGREEMENT_PUBLIC_LENGTH}, and as `unsupported` where they do not start with `0x04`.
   */
  static of(bytes4) {
    if (bytes4.length !== AGREEMENT_PUBLIC_LENGTH) {
      throw new KeyError("invalid");
    }
    if (bytes4[0] !== 4) {
      throw new KeyError("unsupported");
    }
    return new _AgreementPublicKey(new Uint8Array(bytes4));
  }
  /** The key whose point `text` writes in base64url without padding, as `p256dh` is written. */
  static fromBase64url(text2) {
    return _AgreementPublicKey.of(fromBase64url(text2) ?? throwing(new KeyError("encoding")));
  }
  /** The point's bytes. A copy. */
  bytes() {
    return new Uint8Array(this.#bytes);
  }
  /** The point in base64url without padding. */
  base64url() {
    return base64url(this.#bytes);
  }
};
function sized(secret, length) {
  if (secret.expose().length !== length) {
    throw new KeyError("invalid", secret.name);
  }
  return secret;
}
function written2(secret) {
  const bytes4 = fromBase64url(secret.expose()) ?? throwing(new KeyError("encoding", secret.name));
  return new SecretBytes(bytes4, secret.name);
}
var AgreementPrivateKey = class _AgreementPrivateKey extends HoldsSecret {
  constructor(secret) {
    super(secret);
  }
  /**
   * The key whose scalar is `secret`'s bytes, named after it; refused as `invalid` where they are
   * not {@link AGREEMENT_PRIVATE_LENGTH}.
   */
  static of(secret) {
    return new _AgreementPrivateKey(sized(secret, AGREEMENT_PRIVATE_LENGTH));
  }
  /** The key whose scalar `secret` writes in base64url without padding. */
  static fromBase64url(secret) {
    return _AgreementPrivateKey.of(written2(secret));
  }
  /** Its bytes, for the code that agrees or seals with them and nothing else. A copy. */
  exposeBytes() {
    return this.exposeSecret().expose();
  }
};
var AuthSecret = class _AuthSecret extends HoldsSecret {
  constructor(secret) {
    super(secret);
  }
  /**
   * The secret whose bytes are `secret`'s, named after it; refused as `invalid` where they are
   * not {@link AUTH_LENGTH}.
   */
  static of(secret) {
    return new _AuthSecret(sized(secret, AUTH_LENGTH));
  }
  /** The secret `secret` writes in base64url without padding, as a browser hands out `auth`. */
  static fromBase64url(secret) {
    return _AuthSecret.of(written2(secret));
  }
  /** Its bytes, for the code that seals with them and nothing else. A copy. */
  exposeBytes() {
    return this.exposeSecret().expose();
  }
};
var Subscription = class _Subscription {
  public;
  auth;
  constructor(publicKey, auth) {
    this.public = publicKey;
    this.auth = auth;
  }
  /** The subscription a browser's `p256dh` and `auth` write in base64url, as the Push API hands them out. */
  static fromBase64url(p256dh, auth) {
    return new _Subscription(
      AgreementPublicKey.fromBase64url(p256dh),
      AuthSecret.fromBase64url(auth)
    );
  }
};
var KINDS = {
  shared: "a shared secret",
  rsa: "an RSA key",
  ec_p256: "an EC key on P-256",
  ec_p384: "an EC key on P-384",
  ed25519: "an Ed25519 key",
  ml_dsa_44: "an ML-DSA-44 key",
  ml_dsa_65: "an ML-DSA-65 key",
  ml_dsa_87: "an ML-DSA-87 key"
};
var SAYS2 = {
  wrong_key: (key, algorithm) => algorithm === void 0 ? `${key} is not a key the algorithm signs or verifies with` : `${key} is not a key ${nameOf(algorithm)} signs or verifies with; give ${KINDS[keyOf(algorithm)]}`,
  refused: (key) => `${key} is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with`,
  unsupported: (_, algorithm) => `no signature of ${algorithm === void 0 ? "the algorithm" : nameOf(algorithm)} is made or checked here`,
  unsupported_key: (key, _, kind) => {
    const what = kind === void 0 ? "a key of its kind" : KINDS[kind];
    return key === "the key" ? `no public key of ${what} is given here` : `no public key of ${key}, ${what}, is given here`;
  },
  // A key error's own message is what a crypto error made of one says (`CryptoError.unread`).
  unread: (key) => `${key} cannot be read`,
  unsealable: (key) => `nothing can be sealed under ${key} here`,
  unsealed: (key) => `what was sealed under ${key} cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since`,
  too_long: () => `the value is longer than the ${MOST_PUSH_BYTES} bytes it may have to be sealed`,
  uncodable: () => "a body is coded in records of at least 18 bytes, under a key id of at most 255 bytes"
};
var CryptoError = class _CryptoError extends Error {
  name = "CryptoError";
  /** The failure's name, the word a vector expects. */
  kind;
  /** The name of the secret the key was read from, where it has one. */
  secretName;
  /** The algorithm a key was handed for, of a key that was wrong or an algorithm not supported. */
  algorithm;
  /** The kind of the key, of a kind no public half of is given here. */
  keyKind;
  constructor(kind, secretName, algorithm, keyKind) {
    super(
      SAYS2[kind](
        secretName === void 0 ? "the key" : `the key ${secretName}`,
        algorithm,
        keyKind
      )
    );
    this.kind = kind;
    this.secretName = secretName;
    this.algorithm = algorithm;
    this.keyKind = keyKind;
  }
  /**
   * A key that could not be read, as why nothing was done with it: `unread`, which says what the
   * key error says, names the same secret and holds it as its cause, so that one error answers a
   * key read and used in one step.
   */
  static unread(error) {
    const unread = new _CryptoError("unread", error.secretName);
    unread.message = error.message;
    Object.defineProperty(unread, "cause", { value: error });
    return unread;
  }
};
function throwing(error) {
  throw error;
}

// packages/ts/crypto/src/coded.ts
var CutShort = class extends Error {
};
function readCoded(sealed) {
  const reader = new ByteReader(sealed.slice(), () => {
    throw new CutShort();
  });
  try {
    const salt = reader.take(SALT_LENGTH);
    const recordSize = reader.u32();
    const keyId2 = reader.countedU8();
    return recordSize < FEWEST_RECORD_BYTES ? void 0 : { salt, coding: { recordSize, keyId: keyId2 }, records: reader.left() };
  } catch {
    return void 0;
  }
}

// packages/ts/crypto/src/reading.ts
var reading_exports = {};
__export(reading_exports, {
  BIT_STRING: () => BIT_STRING,
  BOOLEAN: () => BOOLEAN,
  ENUMERATED: () => ENUMERATED,
  GENERALIZED_TIME: () => GENERALIZED_TIME,
  IA5_STRING: () => IA5_STRING,
  INTEGER: () => INTEGER2,
  MOST_TAG_NUMBER: () => MOST_TAG_NUMBER,
  NULL: () => NULL,
  OCTET_STRING: () => OCTET_STRING,
  OID: () => OID,
  PRINTABLE_STRING: () => PRINTABLE_STRING,
  Reader: () => Reader2,
  SEQUENCE: () => SEQUENCE,
  SET: () => SET,
  UTC_TIME: () => UTC_TIME,
  UTF8_STRING: () => UTF8_STRING,
  bits: () => bits,
  explicit: () => explicit,
  header: () => header,
  implicit: () => implicit,
  integer: () => integer,
  tag: () => tag,
  tagClass: () => tagClass,
  tagConstructed: () => tagConstructed,
  tagFromByte: () => tagFromByte,
  tagNumber: () => tagNumber,
  unsigned: () => unsigned,
  whole: () => whole,
  write: () => write
});

// packages/ts/crypto/src/der.ts
var CLASSES = ["universal", "application", "context", "private"];
var MOST_TAG_NUMBER = 2 ** 28 - 1;
var FORM = 2 ** 28;
function tag(tagClass2, constructed, number3) {
  return (CLASSES.indexOf(tagClass2) * 2 + (constructed ? 1 : 0)) * FORM + number3;
}
function explicit(number3) {
  return tag("context", true, number3);
}
function implicit(number3) {
  return tag("context", false, number3);
}
function tagFromByte(byte) {
  const written6 = Uint8Array.of(byte);
  return written6[0] === byte ? tagAt(written6)?.[0] : void 0;
}
function tagClass(of) {
  return CLASSES[Math.floor(of / FORM / 2)] ?? "private";
}
function tagConstructed(of) {
  return Math.floor(of / FORM) % 2 === 1;
}
function tagNumber(of) {
  return of % FORM;
}
var BOOLEAN = tag("universal", false, 1);
var INTEGER2 = tag("universal", false, 2);
var BIT_STRING = tag("universal", false, 3);
var OCTET_STRING = tag("universal", false, 4);
var NULL = tag("universal", false, 5);
var OID = tag("universal", false, 6);
var ENUMERATED = tag("universal", false, 10);
var UTF8_STRING = tag("universal", false, 12);
var SEQUENCE = tag("universal", true, 16);
var SET = tag("universal", true, 17);
var PRINTABLE_STRING = tag("universal", false, 19);
var IA5_STRING = tag("universal", false, 22);
var UTC_TIME = tag("universal", false, 23);
var GENERALIZED_TIME = tag("universal", false, 24);
var CONTEXT_0 = explicit(0);
var CONTEXT_1 = explicit(1);
var IMPLICIT_1 = implicit(1);
var RSA_ENCRYPTION = Uint8Array.of(
  42,
  134,
  72,
  134,
  247,
  13,
  1,
  1,
  1
);
var EC_PUBLIC_KEY = Uint8Array.of(42, 134, 72, 206, 61, 2, 1);
var P256 = Uint8Array.of(42, 134, 72, 206, 61, 3, 1, 7);
var P384 = Uint8Array.of(43, 129, 4, 0, 34);
var ED25519 = Uint8Array.of(43, 101, 112);
var ML_DSA_44 = Uint8Array.of(96, 134, 72, 1, 101, 3, 4, 3, 17);
var ML_DSA_65 = Uint8Array.of(96, 134, 72, 1, 101, 3, 4, 3, 18);
var ML_DSA_87 = Uint8Array.of(96, 134, 72, 1, 101, 3, 4, 3, 19);
var NOTHING = new Uint8Array();
function tagAt(der) {
  const first2 = der[0];
  if (first2 === void 0) {
    return void 0;
  }
  const form = (first2 >> 6) * 2 + (first2 >> 5 & 1);
  if ((first2 & 31) !== 31) {
    return [form * FORM + (first2 & 31), 1];
  }
  let number3 = 0;
  for (let at3 = 1; at3 <= 4; at3 += 1) {
    const byte = der[at3];
    if (byte === void 0 || at3 === 1 && byte === 128) {
      return void 0;
    }
    number3 = number3 * 128 + (byte & 127);
    if (byte < 128) {
      return number3 >= 31 ? [form * FORM + number3, at3 + 1] : void 0;
    }
  }
  return void 0;
}
var Reader2 = class {
  #rest;
  constructor(der) {
    this.#rest = der ?? NOTHING;
  }
  /** The tag of the next element, without reading it, where it can be read. */
  peek() {
    return tagAt(this.#rest)?.[0];
  }
  /**
   * The next element, whatever its tag. A tag number in more bytes than it needs or past
   * `MOST_TAG_NUMBER`, an indefinite length, a length that is not in its shortest form or is
   * longer than the bytes that are left, are each refused, and nothing is taken.
   */
  any() {
    const found = tagAt(this.#rest);
    const first2 = found === void 0 ? void 0 : this.#rest[found[1]];
    if (found === void 0 || first2 === void 0) {
      return void 0;
    }
    let length = first2;
    let start = found[1] + 1;
    if (first2 >= 128) {
      const count2 = first2 & 127;
      const bytes4 = this.#rest.subarray(start, start + count2);
      length = bytes4.reduce((sum, byte) => sum * 256 + byte, 0);
      if (bytes4[0] === 0 || length < 128) {
        return void 0;
      }
      start += count2;
    }
    if (this.#rest.length - start < length) {
      return void 0;
    }
    const element = {
      tag: found[0],
      content: this.#rest.subarray(start, start + length),
      encoded: this.#rest.subarray(0, start + length)
    };
    this.#rest = this.#rest.subarray(start + length);
    return element;
  }
  /** The content of the next element, which must have the tag `tag`. */
  element(tag2) {
    const before = this.#rest;
    const found = this.any();
    if (found?.tag !== tag2) {
      this.#rest = before;
      return void 0;
    }
    return found.content;
  }
  /**
   * The content of the next element where it has the tag `tag`, and nothing where another
   * element or none follows. An element of that tag that cannot be read is left where it is, so
   * the structure it is in does not end where it must, and is refused there.
   */
  optional(tag2) {
    return this.element(tag2);
  }
  /**
   * The unsigned big-endian value of the next `INTEGER`, without the zero byte that keeps it
   * positive. A negative integer, and one with more leading bytes than it needs, are refused.
   */
  unsigned() {
    const before = this.#rest;
    const value = unsigned(this.element(INTEGER2));
    if (value === void 0) {
      this.#rest = before;
    }
    return value;
  }
  /** The small integer the next `INTEGER` holds: the version of a key's structure. */
  version() {
    const before = this.#rest;
    const content2 = this.element(INTEGER2);
    const [only] = content2 ?? [];
    if (content2?.length === 1 && only !== void 0 && only < 128) {
      return only;
    }
    this.#rest = before;
    return void 0;
  }
  /** The bytes that have not been read. */
  rest() {
    return this.#rest;
  }
  /** Whether every byte has been read: the end of a structure that must not be followed by anything. */
  empty() {
    return this.#rest.length === 0;
  }
};
function unsigned(content2) {
  const [first2, second2] = content2 ?? [];
  if (content2 === void 0 || first2 === void 0 || first2 >= 128) {
    return void 0;
  }
  if (first2 !== 0) {
    return content2;
  }
  return second2 !== void 0 && second2 < 128 ? void 0 : content2.subarray(1);
}
function whole(der, tag2) {
  const reader = new Reader2(der);
  const content2 = reader.element(tag2);
  return reader.empty() ? content2 : void 0;
}
function bits(content2) {
  return content2?.[0] === 0 ? content2.subarray(1) : void 0;
}
function identifier(of) {
  const number3 = tagNumber(of);
  const first2 = (Math.floor(of / FORM) >> 1) * 64 + (tagConstructed(of) ? 32 : 0);
  if (number3 < 31) {
    return [first2 + number3];
  }
  const groups = [];
  for (let left = number3; left > 0; left = Math.floor(left / 128)) {
    groups.unshift(left % 128 | (groups.length === 0 ? 0 : 128));
  }
  return [first2 + 31, ...groups];
}
function header(tag2, length) {
  const head = [];
  for (let left = length; left > 0; left = Math.floor(left / 256)) {
    head.unshift(left % 256);
  }
  const written6 = length < 128 ? [length] : [128 | head.length, ...head];
  return Uint8Array.of(...identifier(tag2), ...written6);
}
function write(tag2, ...parts2) {
  const length = parts2.reduce((sum, part) => sum + part.length, 0);
  return joined([header(tag2, length), ...parts2]);
}
function significant(bytes4) {
  const start = bytes4.findIndex((byte) => byte !== 0);
  return start < 0 ? NOTHING : bytes4.subarray(start);
}
function integer(value) {
  const trimmed3 = significant(value);
  return (trimmed3[0] ?? 128) >= 128 ? write(INTEGER2, Uint8Array.of(0), trimmed3) : write(INTEGER2, trimmed3);
}
function oid(content2) {
  return write(OID, content2);
}
var PRIVATE_KEY = "PRIVATE KEY";
var RSA_PRIVATE_KEY = "RSA PRIVATE KEY";
var EC_PRIVATE_KEY = "EC PRIVATE KEY";
var PUBLIC_KEY = "PUBLIC KEY";
var RSA_PUBLIC_KEY = "RSA PUBLIC KEY";
function armour(der, label) {
  const lines2 = base64(der).replace(/.{1,64}/g, "$&\n");
  return `-----BEGIN ${label}-----
${lines2}-----END ${label}-----
`;
}
function unarmour(text2, decode2 = true) {
  const trimmed3 = trimmedWhite(text2);
  if (!trimmed3.startsWith("-----BEGIN ")) {
    return void 0;
  }
  const opened = trimmed3.slice("-----BEGIN ".length);
  const at3 = opened.indexOf("-----");
  const after2 = opened.slice(at3 + 5);
  const label = opened.slice(0, at3);
  const rest = after2.slice(0, -5);
  const end2 = rest.lastIndexOf("-----END ");
  if (!after2.endsWith("-----") || end2 < 0 || rest.slice(end2 + 9) !== label) {
    return void 0;
  }
  const inner = rest.slice(0, end2);
  if (inner.includes("-----")) {
    return void 0;
  }
  if (!decode2) {
    return [label, new Uint8Array()];
  }
  const der = fromBase64(inner.replace(/[ \t\n\f\r]/g, ""));
  return der === void 0 ? void 0 : [label, der];
}

// packages/ts/crypto/src/password.ts
var password_exports = {};
__export(password_exports, {
  ARGON2ID: () => ARGON2ID,
  BCRYPT: () => BCRYPT,
  FEWEST_HASH_BYTES: () => FEWEST_HASH_BYTES,
  FEWEST_SALT_BYTES: () => FEWEST_SALT_BYTES,
  FLOOR_ARGON2_WORK: () => FLOOR_ARGON2_WORK,
  FLOOR_BCRYPT_COST: () => FLOOR_BCRYPT_COST,
  FLOOR_QT_ITERATIONS: () => FLOOR_QT_ITERATIONS,
  Limits: () => Limits2,
  MOST_BCRYPT_BYTES: () => MOST_BCRYPT_BYTES,
  MOST_HASH_BYTES: () => MOST_HASH_BYTES,
  MOST_SALT_BYTES: () => MOST_SALT_BYTES,
  MOST_WRITTEN_BYTES: () => MOST_WRITTEN_BYTES,
  PasswordError: () => PasswordError,
  PasswordHash: () => PasswordHash,
  QT_ITERATIONS: () => QT_ITERATIONS,
  QT_PBKDF2_SHA512: () => QT_PBKDF2_SHA512,
  SALT_LENGTH: () => SALT_LENGTH2,
  belowFloor: () => belowFloor,
  meetsFloor: () => meetsFloor
});

// packages/ts/crypto/src/password/argon2.ts
var HALF4 = 2 ** 32;
var PART = 2 ** 16;
function low(view, word2) {
  return view.getUint32(8 * word2, true);
}
function high(view, word2) {
  return view.getUint32(8 * word2 + 4, true);
}
function put(view, word2, upper2, lower2) {
  view.setUint32(8 * word2, lower2, true);
  view.setUint32(8 * word2 + 4, upper2, true);
}
function add(view, word2, upper2, lower2) {
  const sum = low(view, word2) + lower2;
  put(view, word2, high(view, word2) + upper2 + Math.floor(sum / HALF4), sum);
}
function product(one2, other) {
  const [oneLow, oneHigh] = [one2 & 65535, one2 >>> 16];
  const [otherLow, otherHigh] = [other & 65535, other >>> 16];
  const lowest = oneLow * otherLow;
  const middle = oneHigh * otherLow + oneLow * otherHigh + Math.floor(lowest / PART);
  return [
    oneHigh * otherHigh + Math.floor(middle / PART),
    middle % PART * PART + lowest % PART
  ];
}
function xorTurned(view, word2, other, by) {
  const upper2 = high(view, word2) ^ high(view, other);
  const lower2 = low(view, word2) ^ low(view, other);
  const [top, bottom] = turned64(upper2, lower2, 64 - by);
  put(view, word2, top, bottom);
}
var QUARTERS = [
  [0, 4, 8, 12],
  [1, 5, 9, 13],
  [2, 6, 10, 14],
  [3, 7, 11, 15],
  [0, 5, 10, 15],
  [1, 6, 11, 12],
  [2, 7, 8, 13],
  [3, 4, 9, 14]
];
function round(view, place2, sum) {
  QUARTERS.forEach(([a, b, c, d], quarter) => {
    const [first2, second2, third, fourth] = [place2(a), place2(b), place2(c), place2(d)];
    sum(view, first2, second2, 0, quarter);
    xorTurned(view, fourth, first2, 32);
    sum(view, third, fourth, 1, quarter);
    xorTurned(view, second2, third, 24);
    sum(view, first2, second2, 2, quarter);
    xorTurned(view, fourth, first2, 16);
    sum(view, third, fourth, 3, quarter);
    xorTurned(view, second2, third, 63);
  });
}
var IV = [
  [1779033703, 4089235720],
  [3144134277, 2227873595],
  [1013904242, 4271175723],
  [2773480762, 1595750129],
  [1359893119, 2917565137],
  [2600822924, 725511199],
  [528734635, 4215389547],
  [1541459225, 327033209]
];
var SIGMA = "0123456789abcdefea489fd61c02b753b8c052fdae3671947931dcbe265a40f8905724afe1bc683d2c6a0b834d75fe19c51fed4a0763928bdb7ec13950f4862a6fe9b308c2d714a5a2847615fb9e3cd0";
function blake2b(bytes4, length) {
  const hash = new DataView(new ArrayBuffer(64));
  IV.forEach(([upper2, lower2], word2) => {
    put(hash, word2, upper2, lower2);
  });
  put(hash, 0, high(hash, 0), low(hash, 0) ^ 16842752 ^ length);
  const state = new DataView(new ArrayBuffer(128));
  const blocks = Math.max(1, Math.ceil(bytes4.length / 128));
  for (let block2 = 0; block2 < blocks; block2 += 1) {
    const words2 = new Uint8Array(128);
    words2.set(bytes4.subarray(128 * block2, 128 * block2 + 128));
    const message3 = new DataView(words2.buffer);
    const last = block2 === blocks - 1;
    const counted2 = last ? bytes4.length : 128 * (block2 + 1);
    IV.forEach(([upper2, lower2], word2) => {
      put(state, word2, high(hash, word2), low(hash, word2));
      put(state, word2 + 8, upper2, lower2);
    });
    const [countHigh, countLow] = halves(counted2);
    put(state, 12, high(state, 12) ^ countHigh, low(state, 12) ^ countLow);
    if (last) {
      put(state, 14, ~high(state, 14), ~low(state, 14));
    }
    for (let turn = 0; turn < 12; turn += 1) {
      round(
        state,
        (at3) => at3,
        (view, into, from, step2, quarter) => {
          add(view, into, high(view, from), low(view, from));
          if (step2 % 2 === 0) {
            const at3 = 16 * (turn % 10) + 2 * quarter + step2 / 2;
            const word2 = Number.parseInt(SIGMA.charAt(at3), 16);
            add(view, into, high(message3, word2), low(message3, word2));
          }
        }
      );
    }
    for (let word2 = 0; word2 < 8; word2 += 1) {
      put(
        hash,
        word2,
        high(hash, word2) ^ high(state, word2) ^ high(state, word2 + 8),
        low(hash, word2) ^ low(state, word2) ^ low(state, word2 + 8)
      );
    }
  }
  return new Uint8Array(hash.buffer.slice(0, length));
}
function le32(value) {
  const bytes4 = new Uint8Array(4);
  new DataView(bytes4.buffer).setUint32(0, value, true);
  return bytes4;
}
function stretched(bytes4, length) {
  const first2 = joined([le32(length), bytes4]);
  if (length <= 64) {
    return blake2b(first2, length);
  }
  const chained2 = Math.ceil(length / 32) - 2;
  const out = new Uint8Array(length);
  let hash = blake2b(first2, 64);
  out.set(hash.subarray(0, 32));
  for (let link = 1; link < chained2; link += 1) {
    hash = blake2b(hash, 64);
    out.set(hash.subarray(0, 32), 32 * link);
  }
  out.set(blake2b(hash, length - 32 * chained2), 32 * chained2);
  return out;
}
var BLOCK = 1024;
var WORKING = new DataView(new ArrayBuffer(BLOCK));
var KEPT = new DataView(new ArrayBuffer(BLOCK));
function multiplied(view, into, from) {
  const [upper2, lower2] = product(low(view, into), low(view, from));
  add(view, into, high(view, from), low(view, from));
  add(view, into, upper2 * 2 + Math.floor(lower2 * 2 / HALF4), lower2 * 2 % HALF4);
}
function compress2(x, y, into, kept5) {
  for (let at3 = 0; at3 < BLOCK; at3 += 4) {
    const mixed = x.getUint32(at3, true) ^ y.getUint32(at3, true);
    WORKING.setUint32(at3, mixed, true);
    KEPT.setUint32(at3, kept5 ? mixed ^ into.getUint32(at3, true) : mixed, true);
  }
  for (let row2 = 0; row2 < 8; row2 += 1) {
    round(WORKING, (at3) => 16 * row2 + at3, multiplied);
  }
  for (let column = 0; column < 8; column += 1) {
    round(WORKING, (at3) => 2 * column + 16 * (at3 >>> 1) + (at3 & 1), multiplied);
  }
  for (let at3 = 0; at3 < BLOCK; at3 += 4) {
    into.setUint32(at3, KEPT.getUint32(at3, true) ^ WORKING.getUint32(at3, true), true);
  }
}
function productHigh(one2, other) {
  return product(one2, other)[0];
}
function block(filling, lane, column) {
  return new DataView(filling.memory, BLOCK * (filling.lane * lane + column), BLOCK);
}
function referenced2(filling, pass, slice, index, random, sameLane) {
  const { lane, segment } = filling;
  const finished2 = pass === 0 ? slice * segment : lane - segment;
  const passed = index === 0 ? -1 : 0;
  const area = finished2 + (sameLane ? index - 1 : passed);
  const relative = area - 1 - productHigh(area, productHigh(random, random));
  const start = pass === 0 ? 0 : (slice + 1) * segment;
  return (start + relative) % lane;
}
function reference(filling, pass, slice, lane, index, [upper2, lower2]) {
  const otherLane = pass === 0 && slice === 0 ? lane : upper2 % filling.lanes;
  return [otherLane, referenced2(filling, pass, slice, index, lower2, otherLane === lane)];
}
var ZERO = new DataView(new ArrayBuffer(BLOCK));
function fillSegment(filling, pass, slice, lane) {
  const { lanes, segment } = filling;
  const independent = pass === 0 && slice < 2;
  const input = new DataView(new ArrayBuffer(BLOCK));
  const addresses = new DataView(new ArrayBuffer(BLOCK));
  [pass, lane, slice, filling.lane * lanes, filling.passes, 2].forEach((value, word2) => {
    put(input, word2, 0, value);
  });
  const nextAddresses = () => {
    put(input, 6, 0, low(input, 6) + 1);
    compress2(ZERO, input, addresses, false);
    compress2(ZERO, addresses, addresses, false);
  };
  let start = 0;
  if (pass === 0 && slice === 0) {
    start = 2;
    nextAddresses();
  }
  for (let index = start; index < segment; index += 1) {
    const column = slice * segment + index;
    const previous = block(filling, lane, column === 0 ? filling.lane - 1 : column - 1);
    if (independent && index % 128 === 0) {
      nextAddresses();
    }
    const source = independent ? addresses : previous;
    const word2 = independent ? index % 128 : 0;
    const pseudo = [high(source, word2), low(source, word2)];
    const other = block(filling, ...reference(filling, pass, slice, lane, index, pseudo));
    compress2(previous, other, block(filling, lane, column), true);
  }
}
function argon2id(password, salt, memory, passes, lanes, length) {
  const start = blake2b(
    joined([
      le32(lanes),
      le32(length),
      le32(memory),
      le32(passes),
      le32(19),
      le32(2),
      le32(password.length),
      password,
      le32(salt.length),
      salt,
      le32(0),
      le32(0)
    ]),
    64
  );
  const lane = Math.floor(memory / (4 * lanes)) * 4;
  const filling = {
    memory: new ArrayBuffer(BLOCK * lane * lanes),
    lanes,
    passes,
    lane,
    segment: lane / 4
  };
  for (let at3 = 0; at3 < lanes; at3 += 1) {
    for (const column of [0, 1]) {
      const made = stretched(joined([start, le32(column), le32(at3)]), BLOCK);
      new Uint8Array(filling.memory, BLOCK * (lane * at3 + column), BLOCK).set(made);
    }
  }
  for (let pass = 0; pass < passes; pass += 1) {
    for (let slice = 0; slice < 4; slice += 1) {
      for (let at3 = 0; at3 < lanes; at3 += 1) {
        fillSegment(filling, pass, slice, at3);
      }
    }
  }
  const last = new DataView(new ArrayBuffer(BLOCK));
  for (let at3 = 0; at3 < lanes; at3 += 1) {
    const column = block(filling, at3, lane - 1);
    for (let byte = 0; byte < BLOCK; byte += 4) {
      last.setUint32(byte, last.getUint32(byte) ^ column.getUint32(byte));
    }
  }
  return stretched(new Uint8Array(last.buffer), length);
}

// packages/ts/crypto/src/password/bcrypt.ts
var WORDS = 18 + 4 * 256;
var GUARD = 64n;
function arctangentOf(x, scale) {
  let power = scale / x;
  let sum = power;
  let odd = 3n;
  let sign5 = -1n;
  while (power !== 0n) {
    power /= x * x;
    sum += sign5 * (power / odd);
    odd += 2n;
    sign5 = -sign5;
  }
  return sum;
}
function worked() {
  const bits2 = BigInt(WORDS * 32);
  const scale = 1n << bits2 + GUARD;
  const pi = 16n * arctangentOf(5n, scale) - 4n * arctangentOf(239n, scale);
  const written6 = (pi - 3n * scale >> GUARD).toString(16);
  const words2 = new DataView(new ArrayBuffer(WORDS * 4));
  for (let word2 = 0; word2 < WORDS; word2 += 1) {
    words2.setUint32(4 * word2, Number.parseInt(written6.slice(8 * word2, 8 * word2 + 8), 16));
  }
  return words2;
}
var piWords = () => {
  const words2 = worked();
  piWords = () => words2;
  return words2;
};
var Blowfish = class {
  #words;
  constructor() {
    this.#words = new DataView(piWords().buffer.slice(0));
  }
  #word(at3) {
    return this.#words.getUint32(4 * at3);
  }
  /** Blowfish's round function: the four tables looked up by the four bytes of `half`. */
  #mixed(half) {
    const first2 = this.#word(18 + (half >>> 24));
    const second2 = this.#word(18 + 256 + (half >>> 16 & 255));
    const third = this.#word(18 + 512 + (half >>> 8 & 255));
    const fourth = this.#word(18 + 768 + (half & 255));
    return (first2 + second2 >>> 0 ^ third) + fourth >>> 0;
  }
  /** The block `left`:`right` encrypted: sixteen rounds, then the schedule's last two words. */
  encrypted(left, right) {
    let [l, r] = [left, right];
    for (let round2 = 0; round2 < 16; round2 += 1) {
      l = (l ^ this.#word(round2)) >>> 0;
      r = (r ^ this.#mixed(l)) >>> 0;
      [l, r] = [r, l];
    }
    return [(r ^ this.#word(17)) >>> 0, (l ^ this.#word(16)) >>> 0];
  }
  /**
   * The key schedule XORed with `key`, read round and round, and then every word of the state
   * replaced, two at a time, by the encryption of the two before, each XORed first with the next
   * two words of `salt`, read round and round, where there is a salt.
   */
  expanded(key, salt) {
    const keyAt = { at: 0 };
    for (let word2 = 0; word2 < 18; word2 += 1) {
      this.#words.setUint32(4 * word2, this.#word(word2) ^ streamed(key, keyAt));
    }
    const saltAt = { at: 0 };
    let [left, right] = [0, 0];
    for (let word2 = 0; word2 < WORDS; word2 += 2) {
      if (salt !== void 0) {
        left ^= streamed(salt, saltAt);
        right ^= streamed(salt, saltAt);
      }
      [left, right] = this.encrypted(left >>> 0, right >>> 0);
      this.#words.setUint32(4 * word2, left);
      this.#words.setUint32(4 * word2 + 4, right);
    }
  }
};
function streamed(bytes4, from) {
  let word2 = 0;
  for (let byte = 0; byte < 4; byte += 1) {
    word2 = (word2 << 8 | bytes4.getUint8(from.at)) >>> 0;
    from.at = (from.at + 1) % bytes4.byteLength;
  }
  return word2;
}
var ORPHEAN = [
  [1332899944, 1700884034],
  [1701343084, 1684370003],
  [1668446532, 1869963892]
];
function bcrypt(cost, salt, password) {
  const taken5 = password.subarray(0, 72);
  const bytes4 = new Uint8Array(Math.min(taken5.length + 1, 72));
  bytes4.set(taken5);
  const key = new DataView(bytes4.buffer);
  const salted = new DataView(salt.buffer, salt.byteOffset, salt.byteLength);
  const state = new Blowfish();
  state.expanded(key, salted);
  for (let round2 = 0; round2 < 2 ** cost; round2 += 1) {
    state.expanded(key);
    state.expanded(salted);
  }
  const out = new DataView(new ArrayBuffer(24));
  ORPHEAN.forEach(([first2, second2], pair) => {
    let [left, right] = [first2, second2];
    for (let time2 = 0; time2 < 64; time2 += 1) {
      [left, right] = state.encrypted(left, right);
    }
    out.setUint32(8 * pair, left);
    out.setUint32(8 * pair + 4, right);
  });
  bytes4.fill(0);
  const encrypted = new Uint8Array(out.buffer);
  const hash = encrypted.slice(0, 23);
  encrypted.fill(0);
  return hash;
}

// packages/ts/crypto/src/password.ts
var SALT_LENGTH2 = 16;
var MOST_BCRYPT_BYTES = 72;
var QT_ITERATIONS = 1e5;
var MOST_WRITTEN_BYTES = 256;
var FEWEST_SALT_BYTES = 8;
var MOST_SALT_BYTES = 64;
var FEWEST_HASH_BYTES = 16;
var MOST_HASH_BYTES = 64;
var ARGON2_HASH_BYTES = 32;
var BCRYPT_HASH_BYTES = 23;
var QT_HASH_BYTES = 64;
var MOST_LANES = 16777215;
var MOST_PARAMETER = 4294967295;
var ARGON2ID = Object.freeze({
  name: "argon2id",
  memory: 19456,
  passes: 2,
  lanes: 1
});
var BCRYPT = Object.freeze({ name: "bcrypt", cost: 10 });
var QT_PBKDF2_SHA512 = Object.freeze({
  name: "qt-pbkdf2-sha512",
  iterations: QT_ITERATIONS
});
var FLOOR_ARGON2_WORK = 35840;
var FLOOR_BCRYPT_COST = 10;
var FLOOR_QT_ITERATIONS = 1e4;
function belowFloor(hashing) {
  return Object.freeze({ hashing, floored: false });
}
function meetsFloor(hashing) {
  switch (hashing.name) {
    case "argon2id":
      return hashing.memory * hashing.passes >= FLOOR_ARGON2_WORK;
    case "bcrypt":
      return hashing.cost >= FLOOR_BCRYPT_COST;
    case "qt-pbkdf2-sha512":
      return hashing.iterations >= FLOOR_QT_ITERATIONS;
  }
}
var Limits2 = class _Limits {
  #memory;
  #passes;
  #lanes;
  #cost;
  /**
   * Argon2id of at most `memory` KiB, `passes` passes and `lanes` lanes, and bcrypt of at most
   * `cost`.
   *
   * @throws {RangeError} where one is not a whole number, or is negative
   */
  constructor(memory = 262144, passes = 32, lanes = 16, cost = 16) {
    [this.#memory, this.#passes, this.#lanes, this.#cost] = counts(memory, passes, lanes, cost);
  }
  /**
   * The same limits, with Argon2id's memory at most `memory` KiB.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  memory(memory) {
    return new _Limits(memory, this.#passes, this.#lanes, this.#cost);
  }
  /**
   * The same limits, with Argon2id's passes at most `passes`.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  passes(passes) {
    return new _Limits(this.#memory, passes, this.#lanes, this.#cost);
  }
  /**
   * The same limits, with Argon2id's lanes at most `lanes`.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  lanes(lanes) {
    return new _Limits(this.#memory, this.#passes, lanes, this.#cost);
  }
  /**
   * The same limits, with bcrypt's cost at most `cost`.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  cost(cost) {
    return new _Limits(this.#memory, this.#passes, this.#lanes, cost);
  }
  /** The most memory of an Argon2id hash that is read, in KiB. */
  mostMemory() {
    return this.#memory;
  }
  /** The most passes of an Argon2id hash that is read. */
  mostPasses() {
    return this.#passes;
  }
  /** The most lanes of an Argon2id hash that is read. */
  mostLanes() {
    return this.#lanes;
  }
  /** The highest cost of a bcrypt hash that is read. */
  mostCost() {
    return this.#cost;
  }
};
var SAYS3 = {
  malformed: "the text is not a password hash in a form that is read here",
  unsupported: "the hash is of a variant or a version not read here: Argon2id is read at version 19",
  too_costly: "the hash costs more to check than is allowed here",
  invalid: "no hash is made with these parameters or this salt",
  below_floor: `the hash would cost less than the floor: Argon2id of ${FLOOR_ARGON2_WORK} KiB times its passes, such as 7 MiB and five passes, bcrypt at cost ${FLOOR_BCRYPT_COST}, or Qt's form at ${FLOOR_QT_ITERATIONS} iterations`,
  too_long: `the password is longer than the ${MOST_BCRYPT_BYTES} bytes bcrypt reads`,
  nul_byte: "the password holds a NUL, where bcrypt stops reading",
  unsalted: "no random bytes could be drawn for the salt"
};
var PasswordError = class extends TypeError {
  name = "PasswordError";
  /** Why, by the name a vector expects. */
  kind;
  /** Refused for `kind`, where `cause` is what the host threw, if it threw. */
  constructor(kind, options) {
    super(SAYS3[kind], options);
    this.kind = kind;
  }
};
var BCRYPT_ALPHABET = "./ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
function translated2(text2, from, to) {
  let out = "";
  for (const character of text2) {
    const at3 = from.indexOf(character);
    if (at3 < 0) {
      return void 0;
    }
    out += to.charAt(at3);
  }
  return out;
}
function unpadded(bytes4, alphabet) {
  const standard2 = base64(bytes4);
  return Array.from(
    standard2,
    (character) => alphabet.charAt(BASE64_ALPHABET.indexOf(character))
  ).join("");
}
function fromUnpadded(text2, alphabet) {
  const read7 = fromBase64url(translated2(text2, alphabet, BASE64URL_ALPHABET) ?? "=");
  if (read7 === void 0) {
    throw new PasswordError("malformed");
  }
  return read7;
}
function whole2(value, least2) {
  return wholeWithin(value, least2, MOST_PARAMETER);
}
function valid(hashing) {
  switch (hashing.name) {
    case "argon2id":
      return whole2(hashing.memory, 0) && whole2(hashing.passes, 1) && wholeWithin(hashing.lanes, 1, MOST_LANES) && hashing.lanes * 8 <= hashing.memory;
    case "bcrypt":
      return wholeWithin(hashing.cost, 4, 31);
    case "qt-pbkdf2-sha512":
      return whole2(hashing.iterations, 1);
    default:
      return false;
  }
}
function copied(hashing) {
  switch (hashing.name) {
    case "argon2id": {
      const { memory, passes, lanes } = hashing;
      return Object.freeze({ name: hashing.name, memory, passes, lanes });
    }
    case "bcrypt":
      return Object.freeze({ name: hashing.name, cost: hashing.cost });
    case "qt-pbkdf2-sha512":
      return Object.freeze({ name: hashing.name, iterations: hashing.iterations });
  }
}
function within(hashing, limits) {
  switch (hashing.name) {
    case "argon2id":
      return hashing.memory <= limits.mostMemory() && hashing.passes <= limits.mostPasses() && hashing.lanes <= limits.mostLanes();
    case "bcrypt":
      return hashing.cost <= limits.mostCost();
    case "qt-pbkdf2-sha512":
      return true;
  }
}
function saltBetween(length) {
  return length >= FEWEST_SALT_BYTES && length <= MOST_SALT_BYTES;
}
function lengthsFit(hashing, salt, hash) {
  switch (hashing.name) {
    case "argon2id":
      return saltBetween(salt) && hash >= FEWEST_HASH_BYTES && hash <= MOST_HASH_BYTES;
    case "bcrypt":
      return true;
    case "qt-pbkdf2-sha512":
      return saltBetween(salt) && hash === QT_HASH_BYTES;
  }
}
async function derived(hashing, password, salt, length) {
  switch (hashing.name) {
    case "argon2id":
      return argon2id(password, salt, hashing.memory, hashing.passes, hashing.lanes, length);
    case "bcrypt":
      return bcrypt(hashing.cost, salt, password).slice(0, length);
    case "qt-pbkdf2-sha512": {
      const raw = new Uint8Array(password);
      const parameters = {
        name: "PBKDF2",
        hash: "SHA-512",
        salt: new Uint8Array(salt),
        iterations: hashing.iterations
      };
      try {
        const key = await crypto.subtle.importKey("raw", raw, "PBKDF2", false, [
          "deriveBits"
        ]);
        return new Uint8Array(await crypto.subtle.deriveBits(parameters, key, 8 * length));
      } catch (cause) {
        throw new PasswordError("too_costly", { cause });
      } finally {
        raw.fill(0);
      }
    }
  }
}
function decimal(text2) {
  const value = /^(?:0|[1-9]\d*)$/.test(text2) ? Number(text2) : Number.NaN;
  if (!(value <= MOST_PARAMETER)) {
    throw new PasswordError("malformed");
  }
  return value;
}
function namedDecimal(text2, name3) {
  if (!text2.startsWith(name3)) {
    throw new PasswordError("malformed");
  }
  return decimal(text2.slice(name3.length));
}
function argon2Read(rest) {
  const [variant, ...fields2] = rest.split("$");
  if (variant === "id" && fields2.length === 3 && fields2[0]?.startsWith("m=")) {
    throw new PasswordError("unsupported");
  }
  if (variant === "i" || variant === "d") {
    throw new PasswordError("unsupported");
  }
  if (variant !== "id" || fields2.length !== 4) {
    throw new PasswordError("malformed");
  }
  const [version, parameters, salt, hash] = fields2;
  if (!version.startsWith("v=")) {
    throw new PasswordError("malformed");
  }
  if (decimal(version.slice(2)) !== 19) {
    throw new PasswordError("unsupported");
  }
  const named5 = parameters.split(",");
  if (named5.length > 3 && named5.slice(3).every((one2) => one2.startsWith("keyid=") || one2.startsWith("data="))) {
    throw new PasswordError("unsupported");
  }
  if (named5.length !== 3) {
    throw new PasswordError("malformed");
  }
  const [memory, passes, lanes] = named5;
  return {
    hashing: {
      name: "argon2id",
      memory: namedDecimal(memory, "m="),
      passes: namedDecimal(passes, "t="),
      lanes: namedDecimal(lanes, "p=")
    },
    letter: "b",
    salt: fromUnpadded(salt, BASE64_ALPHABET),
    hash: fromUnpadded(hash, BASE64_ALPHABET)
  };
}
function bcryptRead(rest) {
  const letter = rest.charAt(0);
  if (letter === "x") {
    throw new PasswordError("unsupported");
  }
  const after2 = rest.slice(1);
  const cost = /\$(\d{2})\$/.exec(after2)?.[1];
  if (!["a", "b", "y"].includes(letter) || after2.length !== 57 || cost === void 0) {
    throw new PasswordError("malformed");
  }
  return {
    hashing: { name: "bcrypt", cost: Number(cost) },
    letter,
    salt: fromUnpadded(after2.slice(4, 26), BCRYPT_ALPHABET),
    hash: fromUnpadded(after2.slice(26), BCRYPT_ALPHABET)
  };
}
function qtRead(rest, iterations) {
  const inner = rest.slice(0, -1);
  const colon = inner.indexOf(":");
  if (!rest.endsWith(")") || colon < 0) {
    throw new PasswordError("malformed");
  }
  const [salt, hash] = [fromBase64(inner.slice(0, colon)), fromBase64(inner.slice(colon + 1))];
  if (salt === void 0 || hash === void 0) {
    throw new PasswordError("malformed");
  }
  return { hashing: { name: "qt-pbkdf2-sha512", iterations }, letter: "b", salt, hash };
}
var PasswordHash = class _PasswordHash extends HoldsSecret {
  #hashing;
  /** The letter of a bcrypt hash's prefix, kept so that it is written back as it was read. */
  #letter;
  #salt;
  constructor(read7) {
    super(SecretBytes.of(read7.hash));
    this.#hashing = copied(read7.hashing);
    this.#letter = read7.letter;
    this.#salt = new Uint8Array(read7.salt);
  }
  /**
   * The hash `text` writes, in any of the three forms, held to `limits`, with a Qt hash read at
   * `qtIterations`, for a program that checks it with another count than {@link QT_ITERATIONS}:
   * the form names none.
   *
   * @throws {PasswordError} `malformed` where the text is none of the forms or is longer than
   *   {@link MOST_WRITTEN_BYTES}, `unsupported` where it is a form of another variant or
   *   version, `invalid` where no hash is made with its parameters, salt or hash, and
   *   `too_costly` where it costs more than the limits allow. They are asked in that order.
   */
  static read(text2, limits = new Limits2(), qtIterations = QT_ITERATIONS) {
    if (byteLength(text2) > MOST_WRITTEN_BYTES) {
      throw new PasswordError("malformed");
    }
    let read7;
    if (text2.startsWith("$argon2")) {
      read7 = argon2Read(text2.slice("$argon2".length));
    } else if (text2.startsWith("$2")) {
      read7 = bcryptRead(text2.slice("$2".length));
    } else if (text2.startsWith("@ByteArray(")) {
      read7 = qtRead(text2.slice("@ByteArray(".length), qtIterations);
    } else {
      throw new PasswordError("malformed");
    }
    if (!valid(read7.hashing) || !lengthsFit(read7.hashing, read7.salt.length, read7.hash.length)) {
      throw new PasswordError("invalid");
    }
    if (!within(read7.hashing, limits)) {
      throw new PasswordError("too_costly");
    }
    return new _PasswordHash(read7);
  }
  /**
   * `password` hashed as `making` says, salted with {@link SALT_LENGTH} bytes drawn from
   * `random`, the host's own where none is given: a {@link Hashing}, held to the floor of cost,
   * or one made with {@link belowFloor}.
   *
   * @throws {PasswordError} `unsalted` where `random` has no bytes for the salt, and otherwise as
   *   {@link PasswordHash.salted}.
   */
  static async make(making, password, random = HOST_RANDOM) {
    const salt = new Uint8Array(SALT_LENGTH2);
    try {
      random(salt);
    } catch {
      throw new PasswordError("unsalted");
    }
    return _PasswordHash.salted(making, password, salt);
  }
  /**
   * `password` hashed as `making` says with the `salt` given: the same hash every time, for a
   * caller that keeps its own source of salt, and for a test.
   *
   * @throws {PasswordError} For bcrypt, `too_long` where the password is longer than the 72 bytes
   *   it reads, and `nul_byte` where it holds a NUL. `invalid` where no hash is made with the
   *   parameters or with a salt of this length: bcrypt takes 16 bytes, and the others 8 to 64.
   *   `below_floor` where the hash would cost less than the floor and `making` holds it there.
   *   They are asked in that order. For a Qt hash, `too_costly` where the host's Web Crypto
   *   refuses its iterations.
   */
  static async salted(making, password, salt) {
    const { hashing, floored } = "floored" in making ? making : { hashing: making, floored: true };
    const bytes4 = utf8(password.expose());
    try {
      let length = ARGON2_HASH_BYTES;
      let saltFits = saltBetween(salt.length);
      if (hashing.name === "bcrypt") {
        if (bytes4.length > MOST_BCRYPT_BYTES) {
          throw new PasswordError("too_long");
        }
        if (bytes4.includes(0)) {
          throw new PasswordError("nul_byte");
        }
        [length, saltFits] = [BCRYPT_HASH_BYTES, salt.length === SALT_LENGTH2];
      } else if (hashing.name === "qt-pbkdf2-sha512") {
        length = QT_HASH_BYTES;
      }
      if (!valid(hashing) || !saltFits) {
        throw new PasswordError("invalid");
      }
      if (floored && !meetsFloor(hashing)) {
        throw new PasswordError("below_floor");
      }
      const hash = await derived(hashing, bytes4, salt, length);
      return new _PasswordHash({ hashing, letter: "b", salt: new Uint8Array(salt), hash });
    } finally {
      bytes4.fill(0);
    }
  }
  /** How it was made. */
  hashing() {
    return this.#hashing;
  }
  /** The hash in its form, as the program that reads it reads it: whoever holds it can guess. */
  written() {
    const [salt, hash] = [this.#salt, this.exposeSecret().expose()];
    const hashing = this.#hashing;
    switch (hashing.name) {
      case "argon2id": {
        const { memory, passes, lanes } = hashing;
        const parameters = `m=${memory},t=${passes},p=${lanes}`;
        const [s, h] = [unpadded(salt, BASE64_ALPHABET), unpadded(hash, BASE64_ALPHABET)];
        return Secret.of(`$argon2id$v=19$${parameters}$${s}$${h}`);
      }
      case "bcrypt": {
        const cost = String(hashing.cost).padStart(2, "0");
        const [s, h] = [unpadded(salt, BCRYPT_ALPHABET), unpadded(hash, BCRYPT_ALPHABET)];
        return Secret.of(`$2${this.#letter}$${cost}$${s}${h}`);
      }
      case "qt-pbkdf2-sha512":
        return Secret.of(`@ByteArray(${base64(salt)}:${base64(hash)})`);
    }
  }
  /**
   * Whether `password` is the one this was made of, the hash compared in time that says nothing
   * of where it differs. A bcrypt hash is checked on the first 72 bytes of the password, as every
   * implementation checks it, and a password holding a NUL does not check against one, since
   * bcrypt would have stopped reading it there.
   *
   * @throws {PasswordError} `too_costly` where the host's Web Crypto refuses a Qt hash's
   *   iterations, as Cloudflare Workers does above a cap of its own.
   */
  async verifies(password) {
    const bytes4 = utf8(password.expose());
    try {
      if (this.#hashing.name === "bcrypt" && bytes4.includes(0)) {
        return false;
      }
      const kept5 = this.exposeSecret();
      const hash = await derived(this.#hashing, bytes4, this.#salt, kept5.expose().length);
      return SecretBytes.of(hash).sameAs(kept5);
    } finally {
      bytes4.fill(0);
    }
  }
  /**
   * Whether `other` was made the same way, with the same salt and the same hash, which is
   * compared in time that says nothing of where it differs.
   */
  sameAs(other) {
    return JSON.stringify(this.#hashing) === JSON.stringify(other.#hashing) && this.#letter === other.#letter && base64(this.#salt) === base64(other.#salt) && this.exposeSecret().sameAs(other.exposeSecret());
  }
};

// packages/ts/crypto/src/pem.ts
var pem_exports = {};
__export(pem_exports, {
  PemError: () => PemError,
  armour: () => armour2,
  armourPrivate: () => armourPrivate,
  unarmour: () => unarmour2
});
var MESSAGES = {
  armour: "the text is not one PEM block with nothing around it",
  label: "the label is not printable ASCII with single spaces or hyphens between words",
  private: "the block holds a private key, which is read and written as a PrivateKey"
};
var PemError = class extends TypeError {
  name = "PemError";
  kind;
  constructor(kind) {
    super(MESSAGES[kind]);
    this.kind = kind;
  }
};
var PRIVATE = ["PRIVATE KEY", "PRIVATE KEY BLOCK"];
function armour2(label, der) {
  publicLabel(label);
  return armour(der, label);
}
function armourPrivate(der) {
  return new Secret(armour(der.expose(), PRIVATE_KEY), der.name);
}
function unarmour2(text2) {
  const label = unarmour(text2, false)?.[0];
  if (label === void 0) {
    throw new PemError("armour");
  }
  publicLabel(label);
  const der = unarmour(text2)?.[1];
  if (der === void 0) {
    throw new PemError("armour");
  }
  return { label, der };
}
function publicLabel(label) {
  if (!/^[\x20-\x7e]*$/.test(label) || /^[ -]|[ -]$|[ -]{2}/.test(label)) {
    throw new PemError("label");
  }
  if (PRIVATE.some((end2) => label.endsWith(end2))) {
    throw new PemError("private");
  }
}

// packages/ts/crypto/src/x509.ts
var x509_exports = {};
__export(x509_exports, {
  ACCEPTED: () => ACCEPTED,
  Attribute: () => Attribute,
  BasicConstraints: () => BasicConstraints,
  Certificate: () => Certificate,
  ChainError: () => ChainError,
  Check: () => Check,
  Extension: () => Extension,
  FIRST_SECOND: () => FIRST_SECOND,
  LAST_SECOND: () => LAST_SECOND,
  MOST_CERTIFICATE_BYTES: () => MOST_CERTIFICATE_BYTES,
  MOST_CHAIN: () => MOST_CHAIN,
  MOST_COMMON_NAME: () => MOST_COMMON_NAME,
  MOST_PARTS: () => MOST_PARTS,
  MadeError: () => MadeError,
  Name: () => Name,
  Named: () => Named,
  SelfSigned: () => SelfSigned,
  X509Error: () => X509Error
});

// packages/ts/crypto/src/ecdsa.ts
function signatureFromDer(curve, der) {
  const length = curveLength(curve);
  const numbers = new Reader2(whole(der, SEQUENCE));
  const r = numbers.unsigned();
  const s = numbers.unsigned();
  if (r === void 0 || s === void 0 || !numbers.empty()) {
    return void 0;
  }
  if (r.length > length || s.length > length) {
    return void 0;
  }
  const fixed = new Uint8Array(2 * length);
  fixed.set(r, length - r.length);
  fixed.set(s, 2 * length - s.length);
  return fixed;
}
function signatureToDer(curve, fixed) {
  const length = curveLength(curve);
  if (fixed.length !== 2 * length) {
    return void 0;
  }
  return write(SEQUENCE, integer(fixed.subarray(0, length)), integer(fixed.subarray(length)));
}

// packages/ts/cbor/src/error.ts
var SAYS4 = {
  too_long: "the CBOR is longer than is read",
  truncated: "the CBOR ends inside an item",
  reserved: "a head's additional information is one RFC 8949 reserves",
  indefinite: "an item's length is not given before it",
  not_minimal: "a head's number is not written in its fewest bytes",
  tag: "an item is tagged",
  float: "an item is a floating-point number",
  simple: "an item is a simple value other than false, true and null",
  utf8: "a text is not UTF-8",
  depth: "a map or an array is nested deeper than is read",
  items: "the CBOR holds more items than are read",
  unsorted: "a map's key is written before the key it follows",
  duplicate_key: "a map's key is written twice",
  trailing: "something follows the item"
};
var KINDS2 = Object.entries(SAYS4);
var CborError = class extends Error {
  name = "CborError";
  /** The reason's name, the same in every language. */
  kind;
  /**
   * The byte the fault is at: the first of the item at fault, or, for bytes that end inside an
   * item's items, where the next was to begin, and for `trailing` the first after the item. Bytes
   * refused before they are read, `too_long`, name none.
   */
  at;
  /** @internal */
  constructor(kind, at3) {
    super(at3 === void 0 ? SAYS4[kind] : `${SAYS4[kind]}, at byte ${String(at3)}`);
    this.kind = kind;
    this.at = at3;
  }
};

// packages/ts/cbor/src/limits.ts
var MOST_BYTES = 64 * 1024;
var MOST_DEPTH = 16;
var MOST_ITEMS = 4096;
var Limits3 = class _Limits {
  #bytes;
  #depth;
  #items;
  /** @throws {RangeError} where a bound is not a whole number, or is negative */
  constructor(bytes4 = MOST_BYTES, depth = MOST_DEPTH, items = MOST_ITEMS) {
    [this.#bytes, this.#depth, this.#items] = counts(bytes4, depth, items);
  }
  /**
   * The same limits, reading at most `bytes` bytes.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  bytes(bytes4) {
    return new _Limits(bytes4, this.#depth, this.#items);
  }
  /**
   * The same limits, reading maps and arrays at most `depth` levels deep: the outermost is the
   * first level, and an item that is neither nests nothing.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  depth(depth) {
    return new _Limits(this.#bytes, depth, this.#items);
  }
  /**
   * The same limits, reading at most `items` items, the outermost among them, and each key and each
   * value of a map one.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  items(items) {
    return new _Limits(this.#bytes, this.#depth, items);
  }
  /** The most bytes read. */
  mostBytes() {
    return this.#bytes;
  }
  /** The deepest maps and arrays are read. */
  mostDepth() {
    return this.#depth;
  }
  /** The most items read. */
  mostItems() {
    return this.#items;
  }
};

// packages/ts/cbor/src/document.ts
var Integer = class {
  #negative;
  #magnitude;
  /** @internal */
  constructor(negative, magnitude) {
    this.#negative = negative;
    this.#magnitude = magnitude;
  }
  /** Whether it is below zero. */
  isNegative() {
    return this.#negative;
  }
  /** The integer, which a bigint always holds. */
  toBigInt() {
    return this.#negative ? -1n - this.#magnitude : this.#magnitude;
  }
  /** The integer, where a number holds it exactly, as every label and algorithm of COSE is held. */
  toNumber() {
    const value = this.toBigInt();
    return value >= BigInt(Number.MIN_SAFE_INTEGER) && value <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(value) : void 0;
  }
  /** The integer in decimal, with a `-` before one below zero. */
  toString() {
    return this.toBigInt().toString();
  }
};
var NOWHERE = { shape: "null", value: null, count: 0, start: 0, end: 0, next: 0 };
var Item = class _Item {
  #bytes;
  #nodes;
  #node;
  #index;
  /** @internal */
  constructor(bytes4, nodes, index) {
    this.#bytes = bytes4;
    this.#nodes = nodes;
    this.#index = index;
    this.#node = nodes.at(index) ?? NOWHERE;
  }
  /** What it is. */
  shape() {
    return this.#node.shape;
  }
  /** The bytes it is written in, head and all it holds, as they were handed over. */
  raw() {
    return this.#bytes.slice(this.#node.start, this.#node.end);
  }
  /** The integer it is, where it is one. */
  integer() {
    const { value } = this.#node;
    return value instanceof Integer ? value : void 0;
  }
  /** The bytes of the byte string it is, where it is one. */
  bytes() {
    const { value } = this.#node;
    return value instanceof Uint8Array ? value.slice() : void 0;
  }
  /** The text it is, where it is a text string. */
  text() {
    const { value } = this.#node;
    return typeof value === "string" ? value : void 0;
  }
  /** The items of the array it is, in order, where it is one. */
  array() {
    return this.#node.shape === "array" ? this.#following() : void 0;
  }
  /** The entries of the map it is, where it is one. */
  map() {
    if (this.#node.shape !== "map") {
      return void 0;
    }
    const pairs = [];
    let next = this.#index + 1;
    for (let left = this.#node.count; left > 0; left -= 2) {
      const key = new _Item(this.#bytes, this.#nodes, next);
      const value = new _Item(this.#bytes, this.#nodes, key.#node.next);
      pairs.push([key, value]);
      next = value.#node.next;
    }
    return new Entries(pairs);
  }
  /** The boolean it is, where it is `false` or `true`. */
  boolean() {
    const { value } = this.#node;
    return typeof value === "boolean" ? value : void 0;
  }
  /** Whether it is `null`. */
  isNull() {
    return this.#node.shape === "null";
  }
  /** The items after its head, each after all the one before holds. */
  #following() {
    const items = [];
    let next = this.#index + 1;
    for (let left = this.#node.count; left > 0; left--) {
      const item = new _Item(this.#bytes, this.#nodes, next);
      items.push(item);
      next = item.#node.next;
    }
    return items;
  }
};
var Entries = class {
  #pairs;
  /** @internal */
  constructor(pairs) {
    this.#pairs = pairs;
  }
  /** Each key with its value, in order. */
  pairs() {
    return this.#pairs;
  }
  /** How many keys the map has. */
  get size() {
    return this.#pairs.length;
  }
  /** The value of the key that is the integer `key`, where the map has one. */
  integer(key) {
    const wanted = BigInt(key);
    return this.#pairs.find(([found]) => found.integer()?.toBigInt() === wanted)?.[1];
  }
  /** The value of the key that is the text `key`, where the map has one. */
  text(key) {
    return this.#pairs.find(([found]) => found.text() === key)?.[1];
  }
};
var Document = class _Document {
  #bytes;
  #nodes;
  #length;
  constructor(bytes4, nodes, length) {
    this.#bytes = bytes4;
    this.#nodes = nodes;
    this.#length = length;
  }
  /**
   * The one item `bytes` hold, with nothing after it.
   *
   * @throws {CborError} why the bytes are not one item in canonical form within `limits`
   */
  static read(bytes4, limits = new Limits3()) {
    const document = _Document.readPrefix(bytes4, limits);
    if (document.#length !== bytes4.length) {
      throw new CborError("trailing", document.#length);
    }
    return document;
  }
  /**
   * The item `bytes` begin with, whatever follows it, which `length()` says where it begins.
   * `limits` bounds all of `bytes`, what follows the item among them.
   *
   * @throws {CborError} why the bytes do not begin with an item in canonical form within `limits`
   */
  static readPrefix(given2, limits = new Limits3()) {
    if (given2.length > limits.mostBytes()) {
      throw new CborError("too_long");
    }
    const bytes4 = Uint8Array.from(given2);
    const nodes = [];
    const open = [];
    let at3 = 0;
    for (; ; ) {
      const head = readHead(bytes4, at3);
      check(head, at3);
      if (nodes.length >= limits.mostItems()) {
        throw new CborError("items", at3);
      }
      const node = shape(bytes4, head, at3, open.length, limits);
      const index = nodes.length;
      node.next = index + 1;
      nodes.push(node);
      const start = at3;
      at3 = node.end;
      if (node.count > 0) {
        open.push({
          node,
          left: node.count,
          map: node.shape === "map",
          keyNext: true,
          lastKey: void 0
        });
      } else if (closed(bytes4, open, nodes.length, start, at3)) {
        return new _Document(bytes4, nodes, at3);
      }
    }
  }
  /** The outermost item. */
  root() {
    return new Item(this.#bytes, this.#nodes, 0);
  }
  /** How many bytes the item is written in, from the first. */
  length() {
    return this.#length;
  }
};
function closed(bytes4, open, next, start, at3) {
  let from = start;
  for (let container = open.at(-1); container !== void 0; container = open.at(-1)) {
    if (container.map) {
      if (container.keyNext) {
        const key = bytes4.subarray(from, at3);
        keyed(container.lastKey, key, from);
        container.lastKey = key;
      }
      container.keyNext = !container.keyNext;
    }
    container.left--;
    if (container.left > 0) {
      return false;
    }
    open.pop();
    const finished2 = container.node;
    finished2.end = at3;
    finished2.next = next;
    from = finished2.start;
  }
  return true;
}
var WIDTHS = { 24: 1, 25: 2, 26: 4, 27: 8 };
function readHead(bytes4, at3) {
  const first2 = bytes4[at3];
  if (first2 === void 0) {
    throw new CborError("truncated", at3);
  }
  const info = first2 & 31;
  if (info >= 28) {
    throw new CborError(info === 31 ? "indefinite" : "reserved", at3);
  }
  const width = WIDTHS[info] ?? 0;
  const end2 = at3 + 1 + width;
  if (end2 > bytes4.length) {
    throw new CborError("truncated", at3);
  }
  let argument = BigInt(info);
  if (width > 0) {
    argument = 0n;
    for (const byte of bytes4.subarray(at3 + 1, end2)) {
      argument = argument << 8n | BigInt(byte);
    }
  }
  return { major: first2 >> 5, info, argument, end: end2 };
}
var FEWEST = {
  24: 24n,
  25: 0x100n,
  26: 0x10000n,
  27: 0x100000000n
};
function check({ major, info, argument }, at3) {
  if (major === 7) {
    if (info >= 20 && info <= 22) {
      return;
    }
    throw new CborError(info >= 25 ? "float" : "simple", at3);
  }
  if (argument < (FEWEST[info] ?? 0n)) {
    throw new CborError("not_minimal", at3);
  }
  if (major === 6) {
    throw new CborError("tag", at3);
  }
}
function shape(bytes4, head, at3, depth, limits) {
  const { major, info, argument, end: end2 } = head;
  const left = BigInt(bytes4.length - end2);
  const made = (shaped, value, count2, after2 = end2) => ({
    shape: shaped,
    value,
    count: count2,
    start: at3,
    end: after2,
    next: 0
  });
  switch (major) {
    case 0:
    case 1:
      return made("integer", new Integer(major === 1, argument), 0);
    case 2:
    case 3: {
      if (argument > left) {
        throw new CborError("truncated", at3);
      }
      const content2 = bytes4.slice(end2, end2 + Number(argument));
      const after2 = end2 + content2.length;
      return major === 2 ? made("bytes", content2, 0, after2) : made("text", textAt(content2, at3), 0, after2);
    }
    case 4:
    case 5: {
      if (depth >= limits.mostDepth()) {
        throw new CborError("depth", at3);
      }
      const count2 = major === 5 ? 2n * argument : argument;
      if (count2 > left) {
        throw new CborError("truncated", at3);
      }
      return made(major === 5 ? "map" : "array", null, Number(count2));
    }
    default:
      return info === 22 ? made("null", null, 0) : made("bool", info === 21, 0);
  }
}
function textAt(content2, at3) {
  const text2 = textOf(content2);
  if (text2 === void 0) {
    throw new CborError("utf8", at3);
  }
  return text2;
}
function keyed(last, key, at3) {
  if (last === void 0) {
    return;
  }
  const order = bytewise(last, key);
  if (order < 0) {
    return;
  }
  throw new CborError(order === 0 ? "duplicate_key" : "unsorted", at3);
}

// packages/ts/crypto/src/public.ts
var ED25519_LENGTH = 32;
var ML_DSA_44_LENGTH = 1312;
var ML_DSA_65_LENGTH = 1952;
var ML_DSA_87_LENGTH = 2592;
var ML_DSA = [
  ["ml_dsa_44", ML_DSA_44_LENGTH, ML_DSA_44],
  ["ml_dsa_65", ML_DSA_65_LENGTH, ML_DSA_65],
  ["ml_dsa_87", ML_DSA_87_LENGTH, ML_DSA_87]
];
var MOST_RSA_BYTES = 2048;
var FEWEST_RSA_BITS = 2048;
var MOST_RSA_BITS = 8192;
var LARGEST_EXPONENT = 2 ** 33 - 1;
var MOST_KEY_BYTES = 32 * 1024;
var MOST_TEXT_BYTES = 2 * MOST_KEY_BYTES;
var UNCOMPRESSED = 4;
function curveOfOid(content2) {
  if (same(content2, P256)) {
    return "P-256";
  }
  if (same(content2, P384)) {
    return "P-384";
  }
  throw new KeyError("unsupported");
}
function oidOf(curve) {
  return curve === "P-256" ? P256 : P384;
}
var PublicKey = class _PublicKey {
  #kind;
  #numbers;
  constructor(kind, numbers) {
    this.#kind = kind;
    this.#numbers = numbers.map((number3) => new Uint8Array(number3));
  }
  /**
   * The ML-DSA key of the kind `kind` that FIPS 204 encodes as `key`; refused as `unsupported`
   * where `kind` is not one of ML-DSA's, and as `invalid` where `key` is not as long as a key of
   * it.
   */
  static mlDsa(kind, key) {
    const length = ML_DSA.find(([named5]) => named5 === kind)?.[1];
    if (length === void 0) {
      throw new KeyError("unsupported");
    }
    if (key.length !== length) {
      throw new KeyError("invalid");
    }
    return new _PublicKey(kind, [key]);
  }
  /**
   * The key of the `COSE_Key` (RFC 9052, section 7) that `bytes` start with, in CTAP2's canonical
   * CBOR, with the algorithm its `alg` names and how many bytes it takes: what follows it, such
   * as an authenticator's extensions, is the caller's.
   *
   * The keys read are `EC2` on P-256 and P-384, `OKP` on Ed25519, `RSA` and `AKP` for ML-DSA,
   * each with an `alg` that fits it, required here: a signature is checked under the algorithm
   * the key names. Every coordinate is as long as its curve's, a point with one coordinate is
   * `unsupported`, and a key with a private part is `invalid`; a label not read here is passed
   * over. The bytes are read within {@link COSE_KEY_LIMITS}: the CBOR reader's own bounds, the key
   * nested at most two deep and in at most 64 items.
   *
   * It throws a `KeyError` of `too_large` past those bounds; `encoding` where the bytes are not
   * canonical CBOR, or not a map with a `kty`, an `alg` and each member its type needs, each of
   * its type; `unsupported` for a type, a curve or an algorithm not read here; and `invalid` where
   * the algorithm does not fit the key or a value is not as long as the key's are.
   */
  static fromCose(bytes4) {
    let document;
    try {
      document = Document.readPrefix(bytes4, COSE_KEY_LIMITS);
    } catch (error) {
      if (!(error instanceof CborError)) {
        throw error;
      }
      const kind = error.kind;
      throw new KeyError(
        kind === "too_long" || kind === "depth" || kind === "items" ? "too_large" : "encoding"
      );
    }
    const members = document.root().map() ?? encoding();
    const kty = coseNumber(members, 1);
    const algorithm = fromCose(coseNumber(members, 3)) ?? unsupported();
    let key;
    switch (kty) {
      case 2:
        key = coseEc2(members);
        break;
      case 1:
        key = coseOkp(members);
        break;
      case 3:
        key = coseRsa(members);
        break;
      case 7:
        key = coseAkp(members, algorithm);
        break;
      default:
        return unsupported();
    }
    if (!fits(algorithm, key.kind())) {
      throw new KeyError("invalid");
    }
    return new CoseKey(key, algorithm, document.length());
  }
  /** The Ed25519 key whose 32 bytes are `key`; refused as `invalid` where it is not 32 bytes long. */
  static ed25519(key) {
    if (key.length !== ED25519_LENGTH) {
      throw new KeyError("invalid");
    }
    return new _PublicKey("ed25519", [key]);
  }
  /**
   * The RSA key of the big-endian `modulus` and public `exponent`. Leading zero bytes add nothing
   * to either and are taken off, so a key padded with zeros is the same key and no longer than it
   * is. It is refused as `too_large` where the modulus is longer than {@link MOST_RSA_BYTES}, and
   * as `invalid` where either is zero or the exponent is longer than the modulus.
   */
  static rsa(modulus, exponent) {
    const [n, e] = [significant(modulus), significant(exponent)];
    if (n.length > MOST_RSA_BYTES) {
      throw new KeyError("too_large");
    }
    if (e.length === 0 || e.length > n.length) {
      throw new KeyError("invalid");
    }
    return new _PublicKey("rsa", [n, e]);
  }
  /**
   * The key on `curve` whose point is `point`, with both of its coordinates. Whether the point is
   * on the curve is for the implementation that checks a signature with it to judge. It is
   * refused as `unsupported` where the point is written with one coordinate, and as `invalid`
   * where it is not as long as a point on the curve.
   */
  static ec(curve, point) {
    const length = curveLength(curve);
    if (point[0] === UNCOMPRESSED && point.length === 1 + 2 * length) {
      return new _PublicKey(kindOf(curve), [point]);
    }
    const compressed = (point[0] === 2 || point[0] === 3) && point.length === 1 + length;
    throw new KeyError(compressed ? "unsupported" : "invalid");
  }
  /**
   * The key a DER `SubjectPublicKeyInfo` holds (RFC 5280, section 4.1.2.7): what `openssl pkey
   * -pubout` writes, and what an ActivityPub actor publishes.
   */
  static fromSpki(der) {
    if (der.length > MOST_KEY_BYTES) {
      throw new KeyError("too_large");
    }
    const info = new Reader2(whole(der, SEQUENCE) ?? encoding());
    const algorithm = new Reader2(info.element(SEQUENCE) ?? encoding());
    const key = bits(info.element(BIT_STRING)) ?? encoding();
    ended(info);
    const identifier2 = algorithm.element(OID) ?? encoding();
    if (same(identifier2, RSA_ENCRYPTION)) {
      const parameters = algorithm.optional(NULL);
      ended(algorithm);
      if (parameters !== void 0 && parameters.length > 0) {
        encoding();
      }
      return _PublicKey.fromPkcs1(key);
    }
    if (same(identifier2, EC_PUBLIC_KEY)) {
      const curve = algorithm.element(OID) ?? encoding();
      ended(algorithm);
      return _PublicKey.ec(curveOfOid(curve), key);
    }
    if (same(identifier2, ED25519)) {
      ended(algorithm);
      return _PublicKey.ed25519(key);
    }
    const kind = ML_DSA.find(([, , content2]) => same(identifier2, content2))?.[0];
    if (kind === void 0) {
      throw new KeyError("unsupported");
    }
    ended(algorithm);
    return _PublicKey.mlDsa(kind, key);
  }
  /**
   * The key of the kind `kind` whose bytes are `raw`, in the form a key of the kind is carried in
   * where nothing around it names its type, as a peer hands one over beside the kind it says, and
   * as a JWK's or a COSE key's members hold it: an Ed25519 key's 32 bytes, an EC key's point with
   * both of its coordinates, an RSA key's PKCS#1 `RSAPublicKey`, and an ML-DSA key as FIPS 204
   * encodes it. Each is read as {@link PublicKey.ed25519}, {@link PublicKey.ec},
   * {@link PublicKey.fromPkcs1} and {@link PublicKey.mlDsa} read it, and a shared secret, which is
   * no public key, is refused as `unsupported`: a `SharedKey` holds one.
   */
  static raw(kind, raw) {
    if (kind === "rsa") {
      return _PublicKey.fromPkcs1(raw);
    }
    if (kind === "ed25519") {
      return _PublicKey.ed25519(raw);
    }
    const curve = curveOf(kind);
    return curve === void 0 ? _PublicKey.mlDsa(kind, raw) : _PublicKey.ec(curve, raw);
  }
  /** The RSA key a DER PKCS#1 `RSAPublicKey` holds (RFC 8017, appendix A.1.1). */
  static fromPkcs1(der) {
    if (der.length > MOST_KEY_BYTES) {
      throw new KeyError("too_large");
    }
    const numbers = new Reader2(whole(der, SEQUENCE) ?? encoding());
    const modulus = numbers.unsigned() ?? encoding();
    const exponent = numbers.unsigned() ?? encoding();
    ended(numbers);
    return _PublicKey.rsa(modulus, exponent);
  }
  /**
   * The key the one PEM block `text` holds: a `PUBLIC KEY`, which is a `SubjectPublicKeyInfo`, or
   * an `RSA PUBLIC KEY`, which is PKCS#1.
   */
  static fromPem(text2) {
    if (longerThan(text2, MOST_TEXT_BYTES)) {
      throw new KeyError("too_large");
    }
    const [label, der] = unarmour(text2) ?? notArmoured();
    if (label === PUBLIC_KEY) {
      return _PublicKey.fromSpki(der);
    }
    return label === RSA_PUBLIC_KEY ? _PublicKey.fromPkcs1(der) : notArmoured();
  }
  /** The kind of the key. */
  kind() {
    return this.#kind;
  }
  /** How many bits the key has: an RSA key's modulus, counted from its first bit that is set, or its curve's. */
  bits() {
    switch (this.#kind) {
      case "rsa": {
        const [modulus = new Uint8Array()] = this.#numbers;
        const [top = 0] = modulus;
        return modulus.length * 8 - Math.clz32(top) + 24;
      }
      case "ec_p384":
        return 384;
      case "ml_dsa_44":
      case "ml_dsa_65":
      case "ml_dsa_87": {
        const [key = new Uint8Array()] = this.#numbers;
        return key.length * 8;
      }
      default:
        return 256;
    }
  }
  /**
   * Whether a signature is made or checked with the key at all: an RSA key is taken where its
   * modulus is odd and of {@link FEWEST_RSA_BITS} to {@link MOST_RSA_BITS} bits, and its exponent
   * odd, above 1 and at most 2^33 - 1. A key of another kind holds to no bound here.
   *
   * A key that is read is not therefore one to check with: an even modulus is no RSA key, an
   * exponent of 1 makes everything its own signature, and a short key is forged. A caller tells
   * such a key from a signature that does not hold by asking this before there is one.
   */
  takes() {
    return this.takesFrom(FEWEST_RSA_BITS);
  }
  /**
   * Whether a signature is made or checked with the key, as {@link PublicKey.takes} says, with
   * RSA keys of `fewestBits` bits and more: a rule about key sizes is the caller's, one that has
   * promised to take what another verifier takes.
   */
  takesFrom(fewestBits) {
    const [modulus = new Uint8Array(), exponent = new Uint8Array()] = this.#numbers;
    if (this.#kind !== "rsa") {
      return true;
    }
    const bits2 = this.bits();
    const [last = 0] = modulus.subarray(-1);
    const value = exponent.reduce((value2, byte) => value2 * 256 + byte, 0);
    return bits2 >= fewestBits && bits2 <= MOST_RSA_BITS && (last & 1) === 1 && value % 2 === 1 && value > 1 && value <= LARGEST_EXPONENT;
  }
  /** The numbers the key is, each a copy. */
  material() {
    const [first2 = new Uint8Array(), second2 = new Uint8Array()] = this.#numbers.map(
      (number3) => new Uint8Array(number3)
    );
    const curve = curveOf(this.#kind);
    if (this.#kind === "rsa") {
      return { kind: "rsa", modulus: first2, exponent: second2 };
    }
    if (isMlDsa(this.#kind)) {
      return { kind: "ml_dsa", parameters: this.#kind, key: first2 };
    }
    return curve === void 0 ? { kind: "ed25519", key: first2 } : { kind: "ec", curve, point: first2 };
  }
  /** Whether `other` is the same key, however each was written. */
  equals(other) {
    return same(this.toSpki(), other.toSpki());
  }
  /** The key as a DER `SubjectPublicKeyInfo`. */
  toSpki() {
    const [first2 = new Uint8Array()] = this.#numbers;
    const key = this.#kind === "rsa" ? this.#pkcs1() : first2;
    return write(
      SEQUENCE,
      write(SEQUENCE, ...this.#algorithm()),
      write(BIT_STRING, Uint8Array.of(0), key)
    );
  }
  /** The parts of the `AlgorithmIdentifier` of the key's kind. */
  #algorithm() {
    if (this.#kind === "rsa") {
      return [oid(RSA_ENCRYPTION), write(NULL)];
    }
    const mlDsa = ML_DSA.find(([named5]) => named5 === this.#kind);
    if (mlDsa !== void 0) {
      return [oid(mlDsa[2])];
    }
    const curve = curveOf(this.#kind);
    return curve === void 0 ? [oid(ED25519)] : [oid(EC_PUBLIC_KEY), oid(oidOf(curve))];
  }
  /** An RSA key as a DER PKCS#1 `RSAPublicKey`, and nothing for a key of another kind, which has no such form. */
  toPkcs1() {
    return this.#kind === "rsa" ? this.#pkcs1() : void 0;
  }
  /** The DER PKCS#1 `RSAPublicKey` of the two numbers an RSA key is. */
  #pkcs1() {
    const [modulus = new Uint8Array(), exponent = new Uint8Array()] = this.#numbers;
    return write(SEQUENCE, integer(modulus), integer(exponent));
  }
  /** The key as a `PUBLIC KEY` PEM block, its `SubjectPublicKeyInfo` in lines of 64 characters. */
  toPem() {
    return armour(this.toSpki(), PUBLIC_KEY);
  }
  /**
   * The key as a JWK with the members its type requires and no other, in the order of their names
   * and with no white space. That is the text RFC 7638 hashes for the key's thumbprint, so the
   * SHA-256 of this text, in base64url, is the key's JWK thumbprint, however the key was written.
   * An ML-DSA key has none, which JWS gives no form.
   */
  toJwk() {
    const [first2 = new Uint8Array(), second2 = new Uint8Array()] = this.#numbers;
    const curve = curveOf(this.#kind);
    if (isMlDsa(this.#kind)) {
      return void 0;
    }
    if (this.#kind === "rsa") {
      return `{"e":"${base64url(second2)}","kty":"RSA","n":"${base64url(first2)}"}`;
    }
    if (curve === void 0) {
      return `{"crv":"Ed25519","kty":"OKP","x":"${base64url(first2)}"}`;
    }
    const length = curveLength(curve);
    const [x, y] = [first2.subarray(1, 1 + length), first2.subarray(1 + length)];
    return `{"crv":"${curve}","kty":"EC","x":"${base64url(x)}","y":"${base64url(y)}"}`;
  }
  /** The kind of the key and its size, which is what tells two keys apart in a log. */
  toString() {
    return `PublicKey { kind: ${this.#kind}, bits: ${this.bits()} }`;
  }
};
function encoding() {
  throw new KeyError("encoding");
}
function notArmoured() {
  throw new KeyError("armour");
}
function ended(reader) {
  if (!reader.empty()) {
    encoding();
  }
}
function isMlDsa(kind) {
  return ML_DSA.some(([named5]) => named5 === kind);
}
var CoseKey = class {
  #key;
  #algorithm;
  #length;
  constructor(key, algorithm, length) {
    this.#key = key;
    this.#algorithm = algorithm;
    this.#length = length;
  }
  /** The key. */
  key() {
    return this.#key;
  }
  /** The algorithm the key is for, which fits it. */
  algorithm() {
    return this.#algorithm;
  }
  /** The bytes the key was read from, from the start of what was handed over: where what follows it begins. */
  length() {
    return this.#length;
  }
};
var COSE_DEPTH = 2;
var COSE_ITEMS = 64;
var COSE_KEY_LIMITS = new Limits3().depth(COSE_DEPTH).items(COSE_ITEMS);
var COSE_CURVES = { 1: "P-256", 2: "P-384" };
var COSE_ED25519 = 6;
function unsupported() {
  throw new KeyError("unsupported");
}
function coseNumber(members, label) {
  const value = members.integer(label) ?? encoding();
  const integer3 = value.integer();
  if (integer3 === void 0) {
    return value.text() === void 0 ? encoding() : unsupported();
  }
  return integer3.toNumber() ?? unsupported();
}
function coseBytes(members, label) {
  return members.integer(label)?.bytes() ?? encoding();
}
function publicAlone(members, label) {
  if (members.integer(label) !== void 0) {
    throw new KeyError("invalid");
  }
}
function coseEc2(members) {
  const curve = COSE_CURVES[coseNumber(members, -1)] ?? unsupported();
  publicAlone(members, -4);
  const x = coseBytes(members, -2);
  const y = members.integer(-3) ?? encoding();
  if (y.boolean() !== void 0) {
    return unsupported();
  }
  const yBytes = y.bytes() ?? encoding();
  if (x.length !== yBytes.length) {
    throw new KeyError("invalid");
  }
  return PublicKey.ec(curve, Uint8Array.of(UNCOMPRESSED, ...x, ...yBytes));
}
function coseOkp(members) {
  if (coseNumber(members, -1) !== COSE_ED25519) {
    return unsupported();
  }
  publicAlone(members, -4);
  return PublicKey.ed25519(coseBytes(members, -2));
}
function coseRsa(members) {
  for (let label = -3; label >= -12; label -= 1) {
    publicAlone(members, label);
  }
  return PublicKey.rsa(coseBytes(members, -1), coseBytes(members, -2));
}
function coseAkp(members, algorithm) {
  publicAlone(members, -2);
  const key = coseBytes(members, -1);
  const kind = keyOf(algorithm);
  if (!isMlDsa(kind)) {
    throw new KeyError("invalid");
  }
  return PublicKey.mlDsa(kind, key);
}

// packages/ts/calendar/src/calendar.ts
var ERA = 146097;
var EPOCH = 719468;
function days(year, month, day) {
  const shifted = month <= 2 ? year - 1 : year;
  const era = Math.floor(shifted / 400);
  const yearOfEra = shifted - era * 400;
  const dayOfYear = Math.floor((153 * (month > 2 ? month - 3 : month + 9) + 2) / 5) + day - 1;
  const dayOfEra = yearOfEra * 365 + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100) + dayOfYear;
  return era * ERA + dayOfEra - EPOCH;
}
function civil(count2) {
  const shifted = count2 + EPOCH;
  const era = Math.floor(shifted / ERA);
  const dayOfEra = shifted - era * ERA;
  const yearOfEra = Math.floor(
    (dayOfEra - Math.floor(dayOfEra / 1460) + Math.floor(dayOfEra / 36524) - Math.floor(dayOfEra / (ERA - 1))) / 365
  );
  const dayOfYear = dayOfEra - (365 * yearOfEra + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100));
  const moved = Math.floor((5 * dayOfYear + 2) / 153);
  const day = dayOfYear - Math.floor((153 * moved + 2) / 5) + 1;
  const month = moved < 10 ? moved + 3 : moved - 9;
  return [yearOfEra + era * 400 + (month <= 2 ? 1 : 0), month, day];
}
function leap(year) {
  return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}
function daysIn(year, month) {
  return [31, leap(year) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1] ?? 0;
}

// packages/ts/crypto/src/x509/fields.ts
function validity(reader) {
  const dates = new Reader2(reader.element(SEQUENCE));
  const notBefore = moment(dates);
  const notAfter = moment(dates);
  return notBefore === void 0 || notAfter === void 0 || !dates.empty() ? void 0 : [notBefore, notAfter];
}
function moment(reader) {
  const tag2 = reader.peek();
  const century = tag2 === UTC_TIME;
  const written6 = century || tag2 === GENERALIZED_TIME ? reader.element(tag2) : void 0;
  const text2 = lossy(written6 ?? new Uint8Array());
  if (!(century ? /^\d{12}Z$/ : /^\d{14}Z$/).test(text2)) {
    return void 0;
  }
  const field2 = (at3, length = 2) => Number(text2.slice(at3, at3 + length));
  const short = field2(0);
  const [year, rest] = century ? [short + (short >= 50 ? 1900 : 2e3), 2] : [field2(0, 4), 4];
  const [month, day, hour, minute, second2] = [0, 2, 4, 6, 8].map((at3) => field2(rest + at3));
  if (day < 1 || day > daysIn(year, month) || hour > 23 || minute > 59 || second2 > 59) {
    return void 0;
  }
  return days(year, month, day) * 86400 + hour * 3600 + minute * 60 + second2;
}
function boolean(content2) {
  const [only, ...rest] = content2;
  if (rest.length > 0) {
    return void 0;
  }
  if (only === 255) {
    return true;
  }
  return only === 0 ? false : void 0;
}
function keyUsage(value) {
  const [unused = 8, first2] = whole(value, BIT_STRING) ?? [];
  return unused < 8 ? first2 : void 0;
}
var TOP_OF_AN_ARC = 2n ** 57n;
function dotted(content2) {
  if (content2 === void 0) {
    return void 0;
  }
  const arcs = [];
  let arc = 0n;
  let fresh = true;
  for (const byte of content2) {
    if (fresh && byte === 128 || arc >= TOP_OF_AN_ARC) {
      return void 0;
    }
    arc = arc * 128n + BigInt(byte & 127);
    fresh = byte < 128;
    if (fresh) {
      arcs.push(arc);
      arc = 0n;
    }
  }
  const [first2, ...rest] = arcs;
  if (!fresh || first2 === void 0) {
    return void 0;
  }
  const top = first2 / 40n > 1n ? 2n : first2 / 40n;
  return [top, first2 - top * 40n, ...rest].join(".");
}

// packages/ts/crypto/src/hash.ts
var DIGEST_HASHES = ["SHA-1", "SHA-256", "SHA-384", "SHA-512"];
function digestHashNamed(name3) {
  return DIGEST_HASHES.find((hash) => hash === name3);
}
async function digestBy(hash, bytes4) {
  const named5 = digestHashNamed(hash);
  if (named5 === void 0) {
    throw new TypeError(`no hash is named ${JSON.stringify(hash)}`);
  }
  return new Uint8Array(await crypto.subtle.digest(named5, bytes4));
}

// packages/ts/crypto/src/x509/made.ts
var FIRST_SECOND = -62167219200;
var LAST_SECOND = 253402300799;
var MOST_COMMON_NAME = 64;
var DAY = 86400;
var IDENTIFIER_BYTES = 20;
var COMMON_NAME = Uint8Array.of(85, 4, 3);
var BASIC_CONSTRAINTS = Uint8Array.of(85, 29, 19);
var KEY_USAGE = Uint8Array.of(85, 29, 15);
var EXTENDED_KEY_USAGE = Uint8Array.of(85, 29, 37);
var SUBJECT_ALT_NAME = Uint8Array.of(85, 29, 17);
var SUBJECT_KEY_IDENTIFIER = Uint8Array.of(85, 29, 14);
var SERVER_AUTH = Uint8Array.of(43, 6, 1, 5, 5, 7, 3, 1);
var CLIENT_AUTH = Uint8Array.of(43, 6, 1, 5, 5, 7, 3, 2);
var IDENTIFIERS = {
  RsaPkcs1Sha256: [Uint8Array.of(42, 134, 72, 134, 247, 13, 1, 1, 11), true],
  RsaPkcs1Sha384: [Uint8Array.of(42, 134, 72, 134, 247, 13, 1, 1, 12), true],
  RsaPkcs1Sha512: [Uint8Array.of(42, 134, 72, 134, 247, 13, 1, 1, 13), true],
  EcdsaP256Sha256: [Uint8Array.of(42, 134, 72, 206, 61, 4, 3, 2), false],
  EcdsaP384Sha256: [Uint8Array.of(42, 134, 72, 206, 61, 4, 3, 2), false],
  EcdsaP256Sha384: [Uint8Array.of(42, 134, 72, 206, 61, 4, 3, 3), false],
  EcdsaP384Sha384: [Uint8Array.of(42, 134, 72, 206, 61, 4, 3, 3), false],
  Ed25519: [Uint8Array.of(43, 101, 112), false]
};
var DEFAULTS = {
  ec_p256: "EcdsaP256Sha256",
  ec_p384: "EcdsaP384Sha384",
  ed25519: "Ed25519"
};
var SIGNS = Uint8Array.of(3, 2, 7, 128);
var SIGNS_AND_ENCIPHERS = Uint8Array.of(3, 2, 5, 160);
var NO_AUTHORITY = Uint8Array.of(48, 0);
var CRITICAL = Uint8Array.of(1, 1, 255);
var VERSION_3 = Uint8Array.of(160, 3, 2, 1, 2);
var MADE_SAYS = {
  no_name: "a certificate is made out to at least one name or address",
  name: "a name a certificate is made out to is a host's name in DNS, of labels of letters, digits and hyphens",
  common_name: `a common name is of one to ${MOST_COMMON_NAME} characters, none of them a control character`,
  dates: "a certificate holds from a date to a later one, each from the year 0 to the year 9999",
  algorithm: "the algorithm is not one a certificate is signed under here with a key of this kind"
};
var MadeError = class extends Error {
  name = "MadeError";
  /** Why, by the name a vector expects. */
  kind;
  constructor(kind) {
    super(MADE_SAYS[kind]);
    this.kind = kind;
  }
};
var writtenOf;
var Named = class _Named {
  #general;
  #dns;
  constructor(general, dns) {
    this.#general = general;
    this.#dns = dns;
  }
  static {
    writtenOf = (named5) => [named5.#general, named5.#dns];
  }
  /**
   * The host's name `name`: at most 253 bytes of labels joined by dots, each of one to 63
   * letters, digits and hyphens that neither starts nor ends with a hyphen, the first of them `*`
   * alone where at least one label follows it, and the last of them no number. It is kept as it
   * is written. It throws the {@link MadeError} `name` where it is not one: a name in another
   * script is written as its A-labels, a name ends without a dot, and an address is
   * {@link Named.address}, since a client matches an address only against an address.
   */
  static dns(name3) {
    if (hostNameFault(name3, { wildcard: true }) !== void 0) {
      throw new MadeError("name");
    }
    return new _Named(write(implicit(2), utf8(name3)), name3);
  }
  /**
   * The address whose bytes are `octets`, four of IPv4 or sixteen of IPv6, written as an
   * `iPAddress`. It throws the {@link MadeError} `name` for bytes of another length, which are no
   * address.
   */
  static address(octets) {
    if (octets.length !== 4 && octets.length !== 16) {
      throw new MadeError("name");
    }
    return new _Named(write(implicit(7), octets), void 0);
  }
};
var SelfSigned = class _SelfSigned {
  #asked;
  constructor(asked3) {
    this.#asked = asked3;
  }
  /**
   * A certificate made out to `names`, in their order, for a server, holding from the Unix epoch
   * to {@link LAST_SECOND}. It throws the {@link MadeError} `no_name` where `names` is empty.
   */
  static of(names2) {
    if (names2.length === 0) {
      throw new MadeError("no_name");
    }
    return new _SelfSigned({
      names: [...names2],
      commonName: void 0,
      notBefore: 0,
      notAfter: LAST_SECOND,
      purposes: ["server"],
      algorithm: void 0
    });
  }
  /**
   * The same certificate, of the common name `name`. It throws the {@link MadeError}
   * `common_name` where it is empty, longer than {@link MOST_COMMON_NAME} characters, or holds a
   * control character.
   */
  withCommonName(name3) {
    const count2 = Array.from(name3).length;
    if (count2 === 0 || count2 > MOST_COMMON_NAME || holdsControl(name3)) {
      throw new MadeError("common_name");
    }
    return new _SelfSigned({ ...this.#asked, commonName: name3 });
  }
  /**
   * The same certificate, holding from the second `notBefore` to the second `notAfter`, both
   * included, each in whole seconds since the Unix epoch. It throws the {@link MadeError} `dates`
   * where either is not a whole second from {@link FIRST_SECOND} to {@link LAST_SECOND}, or the
   * first is after the last.
   */
  holding(notBefore, notAfter) {
    const written6 = (second2) => Number.isSafeInteger(second2) && second2 >= FIRST_SECOND && second2 <= LAST_SECOND;
    if (!written6(notBefore) || !written6(notAfter) || notBefore > notAfter) {
      throw new MadeError("dates");
    }
    return new _SelfSigned({ ...this.#asked, notBefore, notAfter });
  }
  /** The same certificate, its key for `purposes`, and for no purpose named where they are none. */
  forPurposes(purposes) {
    return new _SelfSigned({ ...this.#asked, purposes: [...purposes] });
  }
  /**
   * The same certificate, signed under `algorithm`, which must fit the key it is signed with and
   * be one a certificate is signed under here: RSASSA-PKCS1-v1_5 over SHA-256, SHA-384 or
   * SHA-512, ECDSA over either hash, or Ed25519.
   */
  signedUnder(algorithm) {
    return new _SelfSigned({ ...this.#asked, algorithm });
  }
  /**
   * The certificate, signed by `sign` with `key`, which it is made for: its public half is the
   * one `publicOf` works out. It throws the {@link MadeError} `algorithm` where the algorithm
   * does not fit the key or is not one a certificate is signed under here, the `CryptoError` of
   * `publicOf` or `sign` where either refuses the key, and the {@link X509Error} `too_large`
   * where the certificate would be larger than one is read. The signed part alone is held to that
   * size before `sign` is asked to sign it, so a signed part that fits can still make a
   * certificate the signature and its algorithm take past the size, which is then refused as it
   * is read.
   */
  async sign(sign5, publicOf2, key) {
    const kind = key.kind();
    const algorithm = this.#asked.algorithm ?? DEFAULTS[kind] ?? "RsaPkcs1Sha256";
    const named5 = IDENTIFIERS[algorithm];
    if (named5 === void 0 || !fits(algorithm, kind)) {
      throw new MadeError("algorithm");
    }
    const [content2, isNull] = named5;
    const identifier2 = write(SEQUENCE, oid(content2), ...isNull ? [write(NULL)] : []);
    const tbs = await this.#toBeSigned(identifier2, await publicOf2(key));
    if (tbs.length > MOST_CERTIFICATE_BYTES) {
      throw new X509Error("too_large");
    }
    const signature = new Uint8Array(await sign5(algorithm, key, tbs));
    const curve = curveOf(kind);
    const written6 = curve === void 0 ? signature : signatureToDer(curve, signature);
    if (written6 === void 0) {
      throw new CryptoError("refused", key.name());
    }
    const bits2 = write(BIT_STRING, Uint8Array.of(0), written6);
    return Certificate.read(write(SEQUENCE, tbs, identifier2, bits2));
  }
  /** The signed part of the certificate of `key`, under the algorithm `identifier` names. */
  async #toBeSigned(identifier2, key) {
    const asked3 = this.#asked;
    const spki = key.toSpki();
    const named5 = asked3.commonName ?? asked3.names.map((name3) => writtenOf(name3)[1]).find((name3) => name3 !== void 0 && name3.length <= MOST_COMMON_NAME);
    const subject = named5 === void 0 ? write(SEQUENCE) : write(
      SEQUENCE,
      write(
        SET,
        write(SEQUENCE, oid(COMMON_NAME), write(UTF8_STRING, utf8(named5)))
      )
    );
    const validity2 = write(SEQUENCE, moment2(asked3.notBefore), moment2(asked3.notAfter));
    const extensions = await this.#extensions(key, spki, named5 === void 0);
    const serial = sha256(joined([spki, subject, validity2, extensions])).slice(0, 20);
    const first2 = new DataView(serial.buffer);
    first2.setUint8(0, first2.getUint8(0) & 127 | 64);
    return write(
      SEQUENCE,
      VERSION_3,
      write(INTEGER2, serial),
      identifier2,
      subject,
      validity2,
      subject,
      spki,
      write(explicit(3), extensions)
    );
  }
  /**
   * The `SEQUENCE` of the extensions of a certificate of `key`, whose `SubjectPublicKeyInfo` is
   * `spki`, its names marked critical where its subject is empty.
   */
  async #extensions(key, spki, unnamed) {
    const asked3 = this.#asked;
    const usage = key.kind() === "rsa" ? SIGNS_AND_ENCIPHERS : SIGNS;
    const written6 = [
      extension(BASIC_CONSTRAINTS, true, NO_AUTHORITY),
      extension(KEY_USAGE, true, usage)
    ];
    const purposes = [
      ["server", SERVER_AUTH],
      ["client", CLIENT_AUTH]
    ].filter(([purpose]) => asked3.purposes.includes(purpose)).map(([, named5]) => oid(named5));
    if (purposes.length > 0) {
      written6.push(extension(EXTENDED_KEY_USAGE, false, write(SEQUENCE, ...purposes)));
    }
    const names2 = asked3.names.map((name3) => writtenOf(name3)[0]);
    written6.push(extension(SUBJECT_ALT_NAME, unnamed, write(SEQUENCE, ...names2)));
    const identifier2 = (await digestBy("SHA-256", subjectKey(spki))).subarray(
      0,
      IDENTIFIER_BYTES
    );
    written6.push(extension(SUBJECT_KEY_IDENTIFIER, false, write(OCTET_STRING, identifier2)));
    return write(SEQUENCE, ...written6);
  }
};
function extension(named5, critical, value) {
  return write(SEQUENCE, oid(named5), ...critical ? [CRITICAL] : [], write(OCTET_STRING, value));
}
function subjectKey(spki) {
  const info = new Reader2(whole(spki, SEQUENCE));
  info.element(SEQUENCE);
  const element = info.rest();
  const length = new DataView(element.buffer, element.byteOffset, element.byteLength).getUint8(1);
  const header3 = 2 + (length >> 7) * (length & 127);
  return element.subarray(header3 + 1);
}
function moment2(seconds2) {
  const days2 = Math.floor(seconds2 / DAY);
  const within2 = seconds2 - days2 * DAY;
  const [year, month, day] = civil(days2);
  const two = (value) => String(value).padStart(2, "0");
  const time2 = [
    month,
    day,
    Math.floor(within2 / 3600),
    Math.floor(within2 % 3600 / 60),
    within2 % 60
  ].map(two).join("");
  return year >= 1950 && year < 2050 ? write(UTC_TIME, utf8(`${two(year % 100)}${time2}Z`)) : write(GENERALIZED_TIME, utf8(`${String(year).padStart(4, "0")}${time2}Z`));
}

// packages/ts/crypto/src/x509.ts
var MOST_CERTIFICATE_BYTES = 16 * 1024;
var MOST_CHAIN = 10;
var MOST_PARTS = 64;
var MOST_SERIAL_BYTES = 20;
var BASIC_CONSTRAINTS2 = "2.5.29.19";
var KEY_USAGE2 = "2.5.29.15";
var EXTENDED_KEY_USAGE2 = "2.5.29.37";
var UNDERSTOOD = /* @__PURE__ */ new Set([
  BASIC_CONSTRAINTS2,
  KEY_USAGE2,
  EXTENDED_KEY_USAGE2,
  "2.5.29.17",
  "2.5.29.32",
  "2.5.29.14",
  "2.5.29.35"
]);
var VERSION_32 = write(INTEGER2, Uint8Array.of(2));
var KEY_CERT_SIGN = 4;
var TEXT = /* @__PURE__ */ new Set([UTF8_STRING, PRINTABLE_STRING, IA5_STRING]);
var X509_SAYS = {
  too_large: "the certificate is larger than a certificate is read from",
  malformed: "the bytes are not one X.509 certificate in DER",
  unreadable_key: "the certificate's key is not one that is read here",
  negative_serial: "the certificate's serial number is negative, which a strict reading refuses",
  null_parameters: "the certificate names ECDSA with a NULL parameter, which a strict reading refuses"
};
var X509Error = class extends Error {
  name = "X509Error";
  /** Why, by the name a vector expects. */
  kind;
  constructor(kind) {
    super(X509_SAYS[kind]);
    this.kind = kind;
  }
};
var CHAIN_SAYS = {
  empty: "the chain holds no certificate",
  too_long: "the chain holds more certificates than a chain is read with",
  critical_extension: "a certificate of the chain marks critical an extension that is not understood",
  out_of_date: "a certificate of the chain does not hold at this moment",
  unlinked: "a certificate of the chain is not issued by the next one",
  not_an_authority: "a certificate of the chain signed another without being an authority that may",
  path_too_long: "an authority of the chain signed below more authorities than it allows",
  unaccepted_algorithm: "a certificate of the chain is signed under an algorithm that is not accepted",
  unsigned: "a certificate of the chain is not signed by its issuer",
  no_root: "the chain does not end in a certificate one of the roots signed"
};
var ChainError = class extends Error {
  name = "ChainError";
  /** Why, by the name a vector expects. */
  kind;
  constructor(kind) {
    super(CHAIN_SAYS[kind]);
    this.kind = kind;
  }
};
var SIGNED = {
  "1.2.840.113549.1.1.5": "rsa-sha1",
  "1.2.840.113549.1.1.11": "rsa-sha256",
  "1.2.840.113549.1.1.12": "rsa-sha384",
  "1.2.840.113549.1.1.13": "rsa-sha512",
  "1.2.840.10045.4.3.2": "ecdsa-sha256",
  "1.2.840.10045.4.3.3": "ecdsa-sha384",
  "1.3.101.112": "ed25519",
  "2.16.840.1.101.3.4.3.17": "ml-dsa-44",
  "2.16.840.1.101.3.4.3.18": "ml-dsa-65",
  "2.16.840.1.101.3.4.3.19": "ml-dsa-87"
};
var SIGNS2 = {
  "rsa-sha1": { rsa: "RsaPkcs1Sha1" },
  "rsa-sha256": { rsa: "RsaPkcs1Sha256" },
  "rsa-sha384": { rsa: "RsaPkcs1Sha384" },
  "rsa-sha512": { rsa: "RsaPkcs1Sha512" },
  "ecdsa-sha256": { ec_p256: "EcdsaP256Sha256", ec_p384: "EcdsaP384Sha256" },
  "ecdsa-sha384": { ec_p256: "EcdsaP256Sha384", ec_p384: "EcdsaP384Sha384" },
  ed25519: { ed25519: "Ed25519" },
  "ml-dsa-44": { ml_dsa_44: "MlDsa44" },
  "ml-dsa-65": { ml_dsa_65: "MlDsa65" },
  "ml-dsa-87": { ml_dsa_87: "MlDsa87" }
};
function signedOf(content2, reading) {
  const reader = new Reader2(content2);
  const named5 = dotted(reader.element(OID)) ?? malformed();
  const signed5 = Object.hasOwn(SIGNED, named5) ? SIGNED[named5] : void 0;
  if (signed5 === void 0) {
    return "other";
  }
  const ecdsa = signed5.startsWith("ecdsa-");
  const nulls = ecdsa || signed5.startsWith("rsa-") ? reader.optional(NULL) : void 0;
  if ((nulls?.length ?? 0) > 0 || !reader.empty()) {
    return malformed();
  }
  if (ecdsa && nulls !== void 0 && reading === "strict") {
    throw new X509Error("null_parameters");
  }
  return signed5;
}
function serialOf(content2) {
  const [first2 = 0, second2 = 0] = content2;
  const negative = first2 >= 128;
  let magnitude;
  if (negative) {
    if (first2 === 255 && second2 >= 128) {
      return malformed();
    }
    const complement = content2.map((byte) => ~byte & 255);
    for (let at3 = complement.length - 1; at3 >= 0; at3 -= 1) {
      complement[at3] = Number(complement[at3]) + 1 & 255;
      if (complement[at3] !== 0) {
        break;
      }
    }
    const start = complement.findIndex((byte) => byte !== 0);
    magnitude = complement.subarray(start);
  } else {
    magnitude = unsigned(content2);
  }
  if (magnitude === void 0 || magnitude.length > MOST_SERIAL_BYTES || magnitude.length === 0) {
    return malformed();
  }
  return [magnitude, negative];
}
var Attribute = class {
  #oid;
  #tag;
  #value;
  constructor(oid2, tag2, value) {
    this.#oid = oid2;
    this.#tag = tag2;
    this.#value = value;
  }
  /** The attribute's type, as dotted decimal, `2.5.4.3` for a common name. */
  oid() {
    return this.#oid;
  }
  /** The tag the value is written under. */
  tag() {
    return this.#tag;
  }
  /** The value's content, as it is written, a copy. */
  value() {
    return this.#value.slice();
  }
  /** The value as text, where it is a `UTF8String`, a `PrintableString` or an `IA5String` that holds text. */
  text() {
    return TEXT.has(this.#tag) ? textOf(this.#value) : void 0;
  }
};
var Name = class _Name {
  #der;
  #attributes;
  constructor(der, attributes2) {
    this.#der = der;
    this.#attributes = attributes2;
  }
  /** The name whose `SEQUENCE` is `der`, and has the content `content`. */
  static read(der, content2) {
    const attributes2 = [];
    const names2 = new Reader2(content2);
    while (!names2.empty()) {
      const written6 = names2.element(SET);
      if (written6 === void 0 || written6.length === 0) {
        return void 0;
      }
      const set = new Reader2(written6);
      while (!set.empty()) {
        const reader = new Reader2(set.element(SEQUENCE));
        const oid2 = dotted(reader.element(OID));
        const value = reader.any();
        if (oid2 === void 0 || value === void 0 || !reader.empty()) {
          return void 0;
        }
        attributes2.push(new Attribute(oid2, value.tag, value.content));
      }
    }
    return new _Name(der, attributes2);
  }
  /** The name as it is written, a `SEQUENCE` of sets of attributes, a copy. */
  der() {
    return this.#der.slice();
  }
  /** Every attribute of the name, in the order it is written. */
  attributes() {
    return this.#attributes;
  }
  /** The text of the first attribute of the type `oid`, where it is text. */
  text(oid2) {
    return this.#attributes.find((attribute) => attribute.oid() === oid2)?.text();
  }
  /** Whether the name holds no attribute. */
  isEmpty() {
    return this.#attributes.length === 0;
  }
  /** Whether `other` is written as the same bytes. */
  is(other) {
    return same(this.#der, other.#der);
  }
};
var Extension = class {
  #oid;
  #critical;
  #value;
  constructor(oid2, critical, value) {
    this.#oid = oid2;
    this.#critical = critical;
    this.#value = value;
  }
  /** The extension's type, as dotted decimal. */
  oid() {
    return this.#oid;
  }
  /** Whether a reader that does not understand it must refuse the certificate. */
  critical() {
    return this.#critical;
  }
  /** The DER the extension's `OCTET STRING` holds, a copy. */
  value() {
    return this.#value.slice();
  }
};
var BasicConstraints = class {
  #authority;
  #longest;
  constructor(authority, longest) {
    this.#authority = authority;
    this.#longest = longest;
  }
  /** Whether the certificate is an authority's. */
  authority() {
    return this.#authority;
  }
  /** The most authorities that may stand between it and a key's own certificate, where it limits them. */
  longestPath() {
    return this.#longest;
  }
};
var partsOf;
var Certificate = class _Certificate {
  #der;
  #parts;
  constructor(der, parts2) {
    this.#der = der;
    this.#parts = parts2;
  }
  static {
    partsOf = (certificate2) => certificate2.#parts;
  }
  /**
   * The certificate `der` is, alone, read as `reading` says, leniently unless it says otherwise.
   * It throws an {@link X509Error} of `too_large` past {@link MOST_CERTIFICATE_BYTES} or
   * {@link MOST_PARTS}; of `unreadable_key` where its key is not one that is read here; of
   * `malformed` where it is not one certificate as the module says; and, read strictly, of
   * `negative_serial` and `null_parameters`, each asked where the part it is about is read, once
   * that part is otherwise well written.
   */
  static read(der, reading = "lenient") {
    if (der.length > MOST_CERTIFICATE_BYTES) {
      throw new X509Error("too_large");
    }
    const copy = new Uint8Array(der);
    const outer = new Reader2(whole(copy, SEQUENCE) ?? malformed());
    const signed5 = outer.any();
    const algorithm = outer.any();
    const signature = bits(outer.element(BIT_STRING));
    if (signed5?.tag !== SEQUENCE || algorithm?.tag !== SEQUENCE || signature === void 0 || !outer.empty()) {
      return malformed();
    }
    const tbs = new Reader2(signed5.content);
    const written6 = tbs.optional(explicit(0));
    let version = 1;
    if (written6 !== void 0) {
      version = same(written6, VERSION_32) ? 3 : malformed();
    }
    const [serial, negativeSerial] = serialOf(tbs.element(INTEGER2) ?? malformed());
    if (negativeSerial && reading === "strict") {
      throw new X509Error("negative_serial");
    }
    const inner = tbs.any() ?? malformed();
    if (!same(inner.encoded, algorithm.encoded)) {
      return malformed();
    }
    const signedWith2 = signedOf(algorithm.content, reading);
    const issuer = name(tbs);
    const [notBefore, notAfter] = validity(tbs) ?? malformed();
    const subject = name(tbs);
    const spki = tbs.any();
    if (spki?.tag !== SEQUENCE) {
      return malformed();
    }
    let key;
    try {
      key = PublicKey.fromSpki(spki.encoded);
    } catch {
      throw new X509Error("unreadable_key");
    }
    if (version === 3) {
      tbs.optional(implicit(1));
      tbs.optional(implicit(2));
    }
    const listed2 = tbs.optional(explicit(3));
    if (listed2 !== void 0 && version !== 3) {
      return malformed();
    }
    const extensions = listed2 === void 0 ? [] : extensionsOf(listed2);
    if (!tbs.empty()) {
      return malformed();
    }
    return new _Certificate(copy, {
      signed: signed5.encoded,
      version,
      serial,
      negativeSerial,
      signedWith: signedWith2,
      issuer,
      subject,
      notBefore,
      notAfter,
      key,
      extensions,
      constraints: parsed(extensions, BASIC_CONSTRAINTS2, basicConstraints),
      usage: parsed(extensions, KEY_USAGE2, keyUsage),
      purposes: parsed(extensions, EXTENDED_KEY_USAGE2, purposesOf),
      signature
    });
  }
  /** The certificate as it was read, a copy. */
  der() {
    return this.#der.slice();
  }
  /** Its version: 1 or 3. */
  version() {
    return this.#parts.version;
  }
  /**
   * Its serial number's magnitude, unsigned and big-endian, in the fewest bytes, a copy: the number
   * itself unless it is negative.
   */
  serial() {
    return this.#parts.serial.slice();
  }
  /** Whether its serial number is negative, which a lenient reading takes. */
  negativeSerial() {
    return this.#parts.negativeSerial;
  }
  /** The name of the authority that issued it. */
  issuer() {
    return this.#parts.issuer;
  }
  /** The name of whom it is for. */
  subject() {
    return this.#parts.subject;
  }
  /** The first second it holds, in seconds since the Unix epoch. */
  notBefore() {
    return this.#parts.notBefore;
  }
  /**
   * The last second it holds, in seconds since the Unix epoch: the last second of the year 9999
   * for a certificate that RFC 5280 gives no end.
   */
  notAfter() {
    return this.#parts.notAfter;
  }
  /**
   * Whether it holds within the second `now` is in, both of its dates included: at no moment a
   * timestamp does not hold, such as an Invalid Date's.
   */
  holdsAt(now) {
    const second2 = secondsOf(now) ?? Number.NaN;
    return this.#parts.notBefore <= second2 && second2 <= this.#parts.notAfter;
  }
  /** The key it is for. */
  key() {
    return this.#parts.key;
  }
  /** Every extension it carries, in the order it writes them. */
  extensions() {
    return this.#parts.extensions;
  }
  /** The extension of the type `oid`, where it carries one. */
  extension(oid2) {
    return this.#parts.extensions.find((extension2) => extension2.oid() === oid2);
  }
  /** Its basic constraints, where it carries them. */
  basicConstraints() {
    return this.#parts.constraints;
  }
  /** Whether its key may sign certificates: where it says what its key may do, it says this. */
  maySignCertificates() {
    const usage = this.#parts.usage;
    return usage === void 0 || (usage & KEY_CERT_SIGN) !== 0;
  }
  /** The purposes its extended key usage names, as dotted decimal, where it carries one. */
  purposes() {
    return this.#parts.purposes;
  }
  /** The algorithm a certificate signed by `key` is signed under, where its name and that key make one. */
  signedWith(key) {
    return SIGNS2[this.#parts.signedWith]?.[key.kind()];
  }
  /** Whether every extension it marks critical is one understood here. */
  understood() {
    return this.#parts.extensions.every(
      (extension2) => !extension2.critical() || UNDERSTOOD.has(extension2.oid())
    );
  }
  /** What a certificate shows of itself: whom it is for and who issued it. */
  toString() {
    const common = (of) => of.text("2.5.4.3") ?? "-";
    return `Certificate { subject: ${common(this.subject())}, issuer: ${common(this.issuer())} }`;
  }
};
var ACCEPTED = [
  "RsaPkcs1Sha256",
  "RsaPkcs1Sha384",
  "RsaPkcs1Sha512",
  "EcdsaP256Sha256",
  "EcdsaP256Sha384",
  "EcdsaP384Sha256",
  "EcdsaP384Sha384",
  "Ed25519",
  "MlDsa44",
  "MlDsa65",
  "MlDsa87"
];
var Check = class _Check {
  #roots;
  #now;
  #accepted;
  #keysDates;
  /** A check to `roots` at `now`, under {@link ACCEPTED}, with every certificate held to its dates. */
  constructor(roots2, now, accepted2 = ACCEPTED, keysDates = true) {
    this.#roots = roots2;
    this.#now = now;
    this.#accepted = accepted2;
    this.#keysDates = keysDates;
  }
  /** The same check under the algorithms `accepted` alone: RSA over SHA-1 among them, for a chain an old authenticator carries. */
  accepting(accepted2) {
    return new _Check(this.#roots, this.#now, accepted2, this.#keysDates);
  }
  /** The same check, with the dates of the key's own certificate set aside, which the device that made the key wrote. */
  ignoringTheKeysDates() {
    return new _Check(this.#roots, this.#now, this.#accepted, false);
  }
  /**
   * That `chain`, the key's own certificate first, vouches for its key, as `verify` checks its
   * signatures. It throws the {@link ChainError} of the first rule of the module it breaks.
   */
  async verify(verify4, chain2) {
    const last = chain2.at(-1);
    if (last === void 0) {
      throw new ChainError("empty");
    }
    if (chain2.length > MOST_CHAIN) {
      throw new ChainError("too_long");
    }
    if (!chain2.every((certificate2) => certificate2.understood())) {
      throw new ChainError("critical_extension");
    }
    const dated = chain2.filter((_, at3) => this.#keysDates || at3 > 0);
    if (!dated.every((certificate2) => certificate2.holdsAt(this.#now))) {
      throw new ChainError("out_of_date");
    }
    await this.#linked(verify4, chain2);
    await this.#rooted(verify4, last, chain2.length === 1);
  }
  /**
   * That each certificate of `chain` after the first is an authority that signed the one before
   * it, checked from the key's own up, one at a time, so the error is the first link's that
   * breaks a rule.
   */
  async #linked(verify4, chain2) {
    for (const [at3, upper2] of chain2.entries()) {
      const lower2 = chain2[at3 - 1];
      if (lower2 === void 0) {
        continue;
      }
      if (!lower2.issuer().is(upper2.subject())) {
        throw new ChainError("unlinked");
      }
      const constraints = upper2.basicConstraints();
      if (constraints?.authority() !== true || !upper2.maySignCertificates()) {
        throw new ChainError("not_an_authority");
      }
      if (at3 - 1 > (constraints.longestPath() ?? Infinity)) {
        throw new ChainError("path_too_long");
      }
      await signedBy(lower2, upper2.key(), verify4, this.#accepted);
    }
  }
  /**
   * That a root of the check signed `last`, the chain's last certificate, which is the key's own
   * where `own`: a {@link ChainError} of `no_root` where none did.
   */
  async #rooted(verify4, last, own) {
    for (const root2 of this.#roots) {
      const itself = own && last.subject().is(root2.subject()) && last.key().equals(root2.key());
      if (last.issuer().is(root2.subject()) && !itself) {
        try {
          await signedBy(last, root2.key(), verify4, this.#accepted);
          return;
        } catch {
        }
      }
    }
    throw new ChainError("no_root");
  }
};
async function signedBy(certificate2, key, verify4, accepted2) {
  const algorithm = certificate2.signedWith(key);
  if (algorithm === void 0 || !accepted2.includes(algorithm)) {
    throw new ChainError("unaccepted_algorithm");
  }
  const { signed: signed5, signature } = partsOf(certificate2);
  const curve = curveOf(key.kind());
  const fixed = curve === void 0 ? signature : signatureFromDer(curve, signature);
  let holds7 = false;
  try {
    holds7 = fixed !== void 0 && await verify4(algorithm, key, new Uint8Array(signed5), new Uint8Array(fixed));
  } catch {
  }
  if (!holds7) {
    throw new ChainError("unsigned");
  }
}
function malformed() {
  throw new X509Error("malformed");
}
function parsed(extensions, oid2, parse2) {
  const found = extensions.find((extension2) => extension2.oid() === oid2);
  return found === void 0 ? void 0 : parse2(found.value()) ?? malformed();
}
function name(reader) {
  const element = reader.any();
  const read7 = element?.tag === SEQUENCE ? Name.read(element.encoded, element.content) : void 0;
  if (read7 === void 0) {
    return malformed();
  }
  if (read7.attributes().length > MOST_PARTS) {
    throw new X509Error("too_large");
  }
  return read7;
}
function extensionsOf(written6) {
  const list2 = new Reader2(whole(written6, SEQUENCE) ?? malformed());
  const read7 = [];
  while (!list2.empty()) {
    if (read7.length === MOST_PARTS) {
      throw new X509Error("too_large");
    }
    const extension2 = extensionOf(list2.element(SEQUENCE)) ?? malformed();
    if (read7.some((other) => other.oid() === extension2.oid())) {
      return malformed();
    }
    read7.push(extension2);
  }
  return read7.length === 0 ? malformed() : read7;
}
function extensionOf(content2) {
  const reader = new Reader2(content2);
  const oid2 = dotted(reader.element(OID));
  const flag = reader.optional(BOOLEAN);
  const critical = flag === void 0 ? false : boolean(flag);
  const value = reader.element(OCTET_STRING);
  return oid2 === void 0 || critical === void 0 || value === void 0 || !reader.empty() ? void 0 : new Extension(oid2, critical, value);
}
function basicConstraints(value) {
  const content2 = whole(value, SEQUENCE);
  if (content2 === void 0) {
    return void 0;
  }
  const reader = new Reader2(content2);
  const flag = reader.optional(BOOLEAN);
  let authority = false;
  if (flag !== void 0) {
    authority = boolean(flag) === true ? true : void 0;
  }
  const written6 = reader.optional(INTEGER2);
  const digits = unsigned(written6);
  if (authority === void 0 || written6 !== void 0 && (digits === void 0 || digits.length > 4 || !authority) || !reader.empty()) {
    return void 0;
  }
  const longest = digits?.reduce((sum, byte) => sum * 256 + byte, 0);
  return new BasicConstraints(authority, longest);
}
function purposesOf(value) {
  const reader = new Reader2(whole(value, SEQUENCE));
  const named5 = [];
  while (!reader.empty()) {
    const purpose = dotted(reader.element(OID));
    if (named5.length === MOST_PARTS || purpose === void 0) {
      return void 0;
    }
    named5.push(purpose);
  }
  return named5.length === 0 ? void 0 : named5;
}

// packages/ts/crypto/src/ed25519.ts
var WEAK = new RegExp(
  "^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$"
);
function ed25519Weak(point) {
  const last = ED25519_LENGTH - 1;
  const unsigned4 = Uint8Array.from(point, (byte, at3) => at3 === last ? byte & 127 : byte);
  return WEAK.test(hex(unsigned4));
}

// packages/ts/crypto/src/private.ts
var ED25519_SEED_LENGTH = 32;
var VERSION_0 = Uint8Array.of(2, 1, 0);
var EC_VERSION = Uint8Array.of(2, 1, 1);
var PrivateKey = class _PrivateKey extends HoldsSecret {
  #kind;
  constructor(kind, der) {
    super(der);
    this.#kind = kind;
  }
  /**
   * The key the one PEM block in `text` holds: a `PRIVATE KEY`, which is PKCS#8, an `RSA PRIVATE
   * KEY`, which is PKCS#1, or an `EC PRIVATE KEY`, which is SEC1. It is named after the secret.
   * An encrypted key is refused: its block has headers, or is an `ENCRYPTED PRIVATE KEY`, and the
   * password is the caller's to apply.
   */
  static fromPem(text2) {
    return naming(text2.name, () => {
      if (longerThan(text2.expose(), MOST_TEXT_BYTES)) {
        throw new KeyError("too_large");
      }
      const [label, der] = unarmour(text2.expose()) ?? notArmoured();
      if (label === PRIVATE_KEY) {
        return _PrivateKey.#pkcs8(der, text2.name);
      }
      if (label === RSA_PRIVATE_KEY) {
        return _PrivateKey.#pkcs1(der, text2.name);
      }
      return label === EC_PRIVATE_KEY ? _PrivateKey.#sec1(der, text2.name) : notArmoured();
    });
  }
  /**
   * The key the DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` in `der` holds (RFC 5958): an
   * RSA key, an EC key on P-256 or P-384, or an Ed25519 key (RFC 8410). It is named after the
   * secret.
   */
  static fromPkcs8(der) {
    return naming(der.name, () => _PrivateKey.#pkcs8(der.expose(), der.name));
  }
  /**
   * The RSA key the DER PKCS#1 `RSAPrivateKey` in `der` holds (RFC 8017, appendix A.1.2), which
   * is how some services hand out a key they made. It is named after the secret.
   */
  static fromPkcs1(der) {
    return naming(der.name, () => _PrivateKey.#pkcs1(der.expose(), der.name));
  }
  /**
   * The elliptic curve key the DER SEC1 `ECPrivateKey` in `der` holds (RFC 5915), on P-256 or
   * P-384, which is how OpenSSL writes a key it makes with `ecparam`. It is named after the
   * secret. The structure has to name its curve: outside PKCS#8 nothing else says which one the
   * key is on.
   */
  static fromSec1(der) {
    return naming(der.name, () => _PrivateKey.#sec1(der.expose(), der.name));
  }
  /**
   * The RSA key of the big-endian numbers of a PKCS#1 key, in its order: the modulus, the public
   * and private exponents, the two primes, the exponents modulo each prime less one, and the
   * inverse of the second prime modulo the first. For {@link Jwk}.
   */
  static rsaNumbers(numbers, name3) {
    const integers2 = numbers.map(integer);
    try {
      return _PrivateKey.#pkcs1(write(SEQUENCE, VERSION_0, ...integers2), name3);
    } finally {
      for (const one2 of integers2) {
        one2.fill(0);
      }
    }
  }
  /**
   * The key on `curve` whose private value is `secret` and whose public point is `point`, written
   * as RFC 5915 writes it, in PKCS#8. For {@link Jwk}.
   */
  static ec(curve, secret, point, name3) {
    const half = write(CONTEXT_1, write(BIT_STRING, Uint8Array.of(0), point));
    return wiping(
      write(OCTET_STRING, secret),
      (value) => wiping(
        write(SEQUENCE, EC_VERSION, value, half),
        (key) => _PrivateKey.#pkcs8(wrap(ecAlgorithm(curve), key), name3)
      )
    );
  }
  /** The Ed25519 key whose seed is `seed`, written as RFC 8410 writes it. For {@link Jwk}. */
  static ed25519(seed, name3) {
    const algorithm = write(SEQUENCE, oid(ED25519));
    return wiping(
      write(OCTET_STRING, seed),
      (key) => _PrivateKey.#pkcs8(wrap(algorithm, key), name3)
    );
  }
  // Each of these is handed a copy of a key's DER that is its own, and wipes it once the key
  // holds a copy of its own.
  static #pkcs8(der, name3) {
    return wiping(
      der,
      (owned) => new _PrivateKey(kindOfPkcs8(owned), new SecretBytes(owned, name3))
    );
  }
  static #pkcs1(der, name3) {
    return wiping(der, (owned) => {
      rsa(owned);
      const algorithm = write(SEQUENCE, oid(RSA_ENCRYPTION), write(NULL));
      return _PrivateKey.#pkcs8(wrap(algorithm, owned), name3);
    });
  }
  static #sec1(der, name3) {
    return wiping(
      der,
      (owned) => _PrivateKey.#pkcs8(wrap(ecAlgorithm(namedCurve(owned)), owned), name3)
    );
  }
  /** The kind of the key. */
  kind() {
    return this.#kind;
  }
  /**
   * The key as PKCS#8 DER, for the code that signs with it and nothing else: whatever reads the
   * bytes says so by calling this. It is a copy, which the caller may wipe once it has signed.
   */
  exposePkcs8() {
    return this.exposeSecret().expose();
  }
  /**
   * The public point an EC key carries beside its private value, as RFC 5915 tags it `[1]`, and
   * nothing where it carries none or is a key of another kind. It was read as a point on the
   * key's curve when the key was, so it is one. For a VAPID key.
   */
  ecPoint() {
    const info = new Reader2(whole(this.exposePkcs8(), SEQUENCE));
    info.version();
    info.element(SEQUENCE);
    const key = new Reader2(whole(info.element(OCTET_STRING), SEQUENCE));
    key.version();
    key.element(OCTET_STRING);
    key.optional(CONTEXT_0);
    return bits(whole(key.optional(CONTEXT_1), BIT_STRING))?.slice();
  }
  /** The key as a `PRIVATE KEY` PEM block, a secret named as the key is. */
  toPem() {
    return new Secret(armour(this.exposePkcs8(), PRIVATE_KEY), this.name());
  }
};
var SharedKey = class _SharedKey extends HoldsSecret {
  constructor(secret) {
    super(secret);
  }
  /**
   * The key whose bytes are `secret`'s, named after it; refused as `invalid` where there are
   * none: an HMAC under no key is one anybody can make.
   */
  static of(secret) {
    if (secret.expose().length === 0) {
      throw new KeyError("invalid", secret.name);
    }
    return new _SharedKey(secret);
  }
  /** The key whose bytes are those of the text `secret` holds, as a webhook's signing secret is written. */
  static fromText(secret) {
    return _SharedKey.of(new SecretBytes(utf8(secret.expose()), secret.name));
  }
  /** The key's bytes, for the code that signs with them and nothing else. A copy. */
  exposeBytes() {
    return this.exposeSecret().expose();
  }
};
function ecAlgorithm(curve) {
  return write(SEQUENCE, oid(EC_PUBLIC_KEY), oid(oidOf(curve)));
}
function wiping(bytes4, use) {
  try {
    return use(bytes4);
  } finally {
    bytes4.fill(0);
  }
}
function wrap(algorithm, key) {
  return wiping(
    write(OCTET_STRING, key),
    (octets) => write(SEQUENCE, VERSION_0, algorithm, octets)
  );
}
function kindOfPkcs8(der) {
  if (der.length > MOST_KEY_BYTES) {
    throw new KeyError("too_large");
  }
  const info = new Reader2(whole(der, SEQUENCE) ?? encoding());
  const version = info.version() ?? encoding();
  const algorithm = new Reader2(info.element(SEQUENCE) ?? encoding());
  const key = info.element(OCTET_STRING) ?? encoding();
  info.optional(CONTEXT_0);
  if (version === 1 && info.optional(CONTEXT_1) === void 0) {
    info.optional(IMPLICIT_1);
  } else if (version > 1) {
    encoding();
  }
  ended(info);
  const identifier2 = algorithm.element(OID) ?? encoding();
  if (same(identifier2, RSA_ENCRYPTION)) {
    const parameters = algorithm.optional(NULL);
    ended(algorithm);
    if (parameters !== void 0 && parameters.length > 0) {
      encoding();
    }
    rsa(key);
    return "rsa";
  }
  if (same(identifier2, EC_PUBLIC_KEY)) {
    const curve = curveOfOid(algorithm.element(OID) ?? encoding());
    ended(algorithm);
    ecKey(key, curve);
    return kindOf(curve);
  }
  if (same(identifier2, ED25519)) {
    ended(algorithm);
    const seed = whole(key, OCTET_STRING) ?? encoding();
    if (seed.length !== ED25519_SEED_LENGTH) {
      throw new KeyError("invalid");
    }
    return "ed25519";
  }
  throw new KeyError("unsupported");
}
function rsa(der) {
  if (der.length > MOST_KEY_BYTES) {
    throw new KeyError("too_large");
  }
  const numbers = new Reader2(whole(der, SEQUENCE) ?? encoding());
  const version = numbers.version() ?? encoding();
  if (version === 1) {
    throw new KeyError("unsupported");
  }
  if (version !== 0) {
    encoding();
  }
  const modulus = numbers.unsigned() ?? encoding();
  const exponent = numbers.unsigned() ?? encoding();
  for (let number3 = 0; number3 < 6; number3++) {
    if (numbers.unsigned() === void 0) {
      encoding();
    }
  }
  ended(numbers);
  PublicKey.rsa(modulus, exponent);
}
function namedCurve(der) {
  const key = new Reader2(whole(der, SEQUENCE) ?? encoding());
  key.version();
  key.element(OCTET_STRING);
  const named5 = key.optional(CONTEXT_0) ?? encoding();
  return curveOfOid(whole(named5, OID) ?? encoding());
}
function ecKey(der, curve) {
  const key = new Reader2(whole(der, SEQUENCE) ?? encoding());
  if ((key.version() ?? encoding()) !== 1) {
    encoding();
  }
  const secret = key.element(OCTET_STRING) ?? encoding();
  const named5 = key.optional(CONTEXT_0);
  if (named5 !== void 0 && curveOfOid(whole(named5, OID) ?? encoding()) !== curve) {
    throw new KeyError("invalid");
  }
  const point = key.optional(CONTEXT_1);
  if (point !== void 0) {
    PublicKey.ec(curve, bits(whole(point, BIT_STRING)) ?? encoding());
  }
  ended(key);
  if (secret.length !== curveLength(curve)) {
    throw new KeyError("invalid");
  }
}

// packages/ts/crypto/src/jwk.ts
var BYTES = 256 * 1024;
var KEYS = 64;
var Limits4 = class _Limits {
  #bytes;
  #keys;
  /**
   * At most `bytes` bytes of JSON, at most `keys` keys.
   *
   * @throws {RangeError} where either is not a whole number, or is negative
   */
  constructor(bytes4 = BYTES, keys = KEYS) {
    [this.#bytes, this.#keys] = counts(bytes4, keys);
  }
  /**
   * The same limits, reading at most `bytes` bytes of JSON.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  bytes(bytes4) {
    return new _Limits(bytes4, this.#keys);
  }
  /**
   * The same limits, reading a set of at most `keys` keys, those passed over among them.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  keys(keys) {
    return new _Limits(this.#bytes, keys);
  }
  /** The most bytes of JSON. */
  mostBytes() {
    return this.#bytes;
  }
  /** The most keys in the set, those passed over among them. */
  mostKeys() {
    return this.#keys;
  }
};
var fromMembers;
var Jwk = class _Jwk {
  #id;
  #algorithm;
  #usage;
  #key;
  #private;
  constructor([key, half], [id, algorithm, usage] = []) {
    this.#id = id;
    this.#algorithm = algorithm;
    this.#usage = usage;
    this.#key = key;
    this.#private = half;
  }
  /**
   * The JWK `json` holds. It throws a {@link KeyError} where `json` is longer than
   * {@link MOST_TEXT_BYTES}, is not a JSON object, or is not a key of type `RSA`, `EC` on P-256
   * or P-384, `OKP` on Ed25519, or `oct`, with the members that type requires.
   */
  static read(json) {
    return _Jwk.#text(typeof json === "string" ? utf8(json) : json, void 0);
  }
  /** The JWK the secret `json` holds, as a private or shared key is kept, named after the secret. */
  static readSecret(json) {
    return _Jwk.#text(utf8(json.expose()), json.name);
  }
  static #text(json, name3) {
    return naming(name3, () => {
      if (json.length > MOST_TEXT_BYTES) {
        throw new KeyError("too_large");
      }
      return fromMembers(jsonObject(json) ?? refused("json"), name3);
    });
  }
  static {
    fromMembers = (members, name3) => {
      const id = member(members, "kid");
      const algorithm = member(members, "alg");
      const usage = member(members, "use");
      const type = member(members, "kty") ?? refused("json");
      return new _Jwk(held(type, members, name3), [id, algorithm, usage]);
    };
  }
  /**
   * The JWK of the public key `key`, with no `kid`, `alg` or `use`, for a set that is published;
   * nothing for an ML-DSA key, which JWS gives no form.
   */
  static publicOf(key) {
    return key.toJwk() === void 0 ? void 0 : new _Jwk([key, void 0]);
  }
  /** The same key, named `id` by its `kid`. */
  withId(id) {
    return new _Jwk([this.#key, this.#private], [id, this.#algorithm, this.#usage]);
  }
  /**
   * The same key, for `algorithm` alone by its `alg`: its JWS name, and none where JWS gives it
   * none, since a JWK names an algorithm by that name alone.
   */
  withAlgorithm(algorithm) {
    return new _Jwk([this.#key, this.#private], [this.#id, jwsNameOf(algorithm), this.#usage]);
  }
  /**
   * The same key, for `usage` alone by its `use`: `sig` for a key that signs, `enc` for one that
   * encrypts.
   */
  withUsage(usage) {
    return new _Jwk([this.#key, this.#private], [this.#id, this.#algorithm, usage]);
  }
  /**
   * The key as a set publishes it: the public members its type requires, and its `kid`, `alg`
   * and `use` where it has them, in the order of their names and with no white space, as the
   * Rust crate writes it; nothing for a shared key or an ML-DSA key, neither of which is
   * published. A private key is written as its public half alone.
   */
  toPublicJson() {
    const written6 = this.public()?.toJwk();
    if (written6 === void 0) {
      return void 0;
    }
    const members = new Map(Object.entries(JSON.parse(written6)));
    for (const [name3, value] of [
      ["alg", this.#algorithm],
      ["kid", this.#id],
      ["use", this.#usage]
    ]) {
      if (value !== void 0) {
        members.set(name3, value);
      }
    }
    const names2 = [...members.keys()].sort(byUnits);
    return `{${names2.map((name3) => `${JSON.stringify(name3)}:${JSON.stringify(members.get(name3))}`).join(",")}}`;
  }
  /** The key's id, its `kid`, where it has one. */
  id() {
    return this.#id;
  }
  /** The algorithm the key is for, its `alg`, where its writer names one. */
  algorithm() {
    return this.#algorithm;
  }
  /** What the key is for, its `use`: `sig` or `enc`, where its writer says. */
  usage() {
    return this.#usage;
  }
  /** The kind of the key. */
  kind() {
    return this.#key instanceof PublicKey ? this.#key.kind() : "shared";
  }
  /** The public key, of a key that has one: the key a JWK of public members is, and the public half of a private one. */
  public() {
    return this.#key instanceof PublicKey ? this.#key : void 0;
  }
  /** The private key, of a JWK with private members. */
  private() {
    return this.#private;
  }
  /** The shared key, of a JWK of type `oct`. */
  shared() {
    return this.#key instanceof SharedKey ? this.#key : void 0;
  }
  /** The key a signature is made with: the shared or the private key. */
  signing() {
    return this.#private ?? this.shared();
  }
  /** The key a signature is checked with: the shared or the public key. */
  verifying() {
    return this.#key;
  }
  /**
   * Whether the key may sign or verify under `algorithm`: it is of the kind the algorithm takes,
   * its `alg` names that algorithm or nothing, and its `use` is `sig` or nothing. Taking the
   * algorithm from the token or the request alone would let its sender choose how it is checked,
   * so a verifier asks this of the key it found.
   */
  fits(algorithm) {
    return fits(algorithm, this.kind()) && (this.#algorithm === void 0 || fromJws(this.#algorithm) === algorithm) && (this.#usage === void 0 || this.#usage === "sig");
  }
  /** What a JWK shows of itself: its kind and its id, and never a key. */
  toString() {
    return `Jwk { kind: ${this.kind()}, id: ${this.#id ?? "-"} }`;
  }
};
var JwkSet = class _JwkSet {
  #keys;
  #skipped;
  constructor(keys, skipped) {
    this.#keys = keys;
    this.#skipped = skipped;
  }
  /**
   * The keys of the set `json` holds, within `limits`. It throws a {@link KeyError} of
   * `too_large` where `json` passes a limit, and of `json` where it is not a JSON object with a
   * list of `keys`.
   */
  static read(json, limits = new Limits4()) {
    const bytes4 = typeof json === "string" ? utf8(json) : json;
    if (bytes4.length > limits.mostBytes()) {
      refused("too_large");
    }
    const listed2 = (jsonObject(bytes4) ?? refused("json"))["keys"];
    if (!Array.isArray(listed2)) {
      refused("json");
    }
    if (listed2.length > limits.mostKeys()) {
      refused("too_large");
    }
    const keys = [];
    const skipped = [];
    for (const member2 of listed2) {
      const one2 = member2 ?? {};
      try {
        keys.push(fromMembers(one2, void 0));
      } catch {
        const id = one2["kid"];
        skipped.push(typeof id === "string" ? id : void 0);
      }
    }
    return new _JwkSet(keys, skipped);
  }
  /** A set of `keys`, in their order, to be published with {@link JwkSet.toJson}. */
  static of(keys) {
    return new _JwkSet([...keys], []);
  }
  /** The same set with `key` after its keys. */
  with(key) {
    return new _JwkSet([...this.#keys, key], this.#skipped);
  }
  /**
   * The set as an issuer publishes it, `{"keys":[…]}`: each key as {@link Jwk.toPublicJson}
   * writes it, in the order of the set, with no white space, and a shared key or an ML-DSA key
   * left out, as the Rust crate writes it.
   */
  toJson() {
    const keys = this.#keys.flatMap((key) => key.toPublicJson() ?? []);
    return `{"keys":[${keys.join(",")}]}`;
  }
  /** The first key whose `kid` is `id`. */
  find(id) {
    return this.#keys.find((key) => key.id() === id);
  }
  /** Every key that was read, in the order of the set. */
  keys() {
    return this.#keys;
  }
  /** The one key that was read, where the set holds exactly one. */
  only() {
    return this.#keys.length === 1 ? this.#keys[0] : void 0;
  }
  /** How many keys of the set were passed over. */
  skipped() {
    return this.#skipped.length;
  }
  /** Whether a member the set passed over has the `kid` `id`. */
  skips(id) {
    return this.#skipped.includes(id);
  }
  /** What a set shows of itself: how many keys it read and passed over, and never a key. */
  toString() {
    return `JwkSet { keys: ${this.#keys.length}, skipped: ${this.#skipped.length} }`;
  }
};
function held(type, members, name3) {
  switch (type) {
    case "RSA":
      return rsa2(members, name3);
    case "EC":
      return ec(members, name3);
    case "OKP":
      return okp(members, name3);
    case "oct":
      return [SharedKey.of(new SecretBytes(required(members, "k"), name3)), void 0];
    default:
      return refused("unsupported");
  }
}
function rsa2(members, name3) {
  const modulus = required(members, "n");
  const exponent = required(members, "e");
  const public_ = PublicKey.rsa(modulus, exponent);
  const secret = bytes(members, "d");
  if (secret === void 0) {
    return [public_, void 0];
  }
  if (Object.hasOwn(members, "oth")) {
    refused("unsupported");
  }
  const numbers = ["p", "q", "dp", "dq", "qi"].map((one2) => bytes(members, one2));
  const given2 = numbers.filter((number3) => number3 !== void 0);
  if (given2.length !== numbers.length) {
    refused("unsupported");
  }
  return [public_, PrivateKey.rsaNumbers([modulus, exponent, secret, ...given2], name3)];
}
function ec(members, name3) {
  const named5 = member(members, "crv") ?? refused("json");
  const curve = named5 === "P-256" || named5 === "P-384" ? named5 : refused("unsupported");
  const x = required(members, "x");
  const y = required(members, "y");
  const length = curveLength(curve);
  if (x.length !== length || y.length !== length) {
    refused("invalid");
  }
  const point = new Uint8Array(1 + 2 * length);
  point.set([4]);
  point.set(x, 1);
  point.set(y, 1 + length);
  const public_ = PublicKey.ec(curve, point);
  const secret = bytes(members, "d");
  return [public_, secret === void 0 ? void 0 : PrivateKey.ec(curve, secret, point, name3)];
}
function okp(members, name3) {
  if ((member(members, "crv") ?? refused("json")) !== "Ed25519") {
    refused("unsupported");
  }
  const public_ = PublicKey.ed25519(required(members, "x"));
  const seed = bytes(members, "d");
  return [public_, seed === void 0 ? void 0 : PrivateKey.ed25519(seed, name3)];
}
function refused(kind) {
  throw new KeyError(kind);
}
function member(members, name3) {
  if (!Object.hasOwn(members, name3)) {
    return void 0;
  }
  const value = members[name3];
  return typeof value === "string" ? value : refused("json");
}
function bytes(members, name3) {
  const text2 = member(members, name3);
  return text2 === void 0 ? void 0 : fromBase64url(text2) ?? refused("encoding");
}
function required(members, name3) {
  return bytes(members, name3) ?? refused("json");
}

// packages/ts/crypto/src/key.ts
var Key = class _Key {
  #key;
  constructor(key) {
    this.#key = key;
  }
  /**
   * The key `text` holds for signing under `algorithm`: for an HMAC, the bytes of the text, as a
   * webhook's signing secret is written ({@link SharedKey.fromText}); for any other algorithm, the
   * one PEM block of a private key ({@link PrivateKey.fromPem}). It is named after the secret, and
   * refused with the `KeyError` those refuse the text with.
   *
   * The algorithm says which of the two the text is, and no more: a private key of another kind
   * than the algorithm takes is refused where it signs, as `wrong_key`. A key written as a JWK,
   * which names its own kind, is read by `Jwk.readSecret`.
   */
  static read(algorithm, text2) {
    return new _Key(
      keyOf(algorithm) === "shared" ? SharedKey.fromText(text2) : PrivateKey.fromPem(text2)
    );
  }
  /** The key a key already read is, owned. */
  static of(key) {
    return new _Key(key);
  }
  /** The key, to sign with. */
  signing() {
    return this.#key;
  }
  /** The kind of the key. */
  kind() {
    return this.#key instanceof SharedKey ? "shared" : this.#key.kind();
  }
  /** The name of the secret the key was read from, where it has one. */
  name() {
    return this.#key.name();
  }
  /** How it is shown wherever its bytes would be: its key's redaction. */
  redacted() {
    return this.#key.redacted();
  }
  /** The redaction. */
  toString() {
    return this.redacted();
  }
  /** The redaction. */
  toJSON() {
    return this.redacted();
  }
};
inspectedAsRedacted(Key);

// packages/ts/crypto/src/pkcs8.ts
var ED25519_PKCS8_PREFIX = fromLenientBase64("MC4CAQAwBQYDK2VwBCIEIA==");
var P256_UNPAIRED_PKCS8_PREFIX = fromLenientBase64(
  "MEECAQAwEwYHKoZIzj0CAQYIKoZIzj0DAQcEJzAlAgEBBCA="
);
var SEED_LENGTH = 32;
var Ed25519Pkcs8 = class _Ed25519Pkcs8 extends HoldsSecret {
  #public;
  constructor(seed, carried3) {
    super(seed);
    this.#public = carried3;
  }
  /**
   * The Ed25519 key the PKCS#8 `der` holds (RFC 5958 and RFC 8410): version 0, or version 1 with
   * the public key where it carries one, tagged `[1]` in place of a `BIT STRING` as RFC 5958 has
   * it or a `BIT STRING` wrapped in `[1]` as some writers write it; the algorithm Ed25519 with no
   * parameters; the seed in an octet string in the octet string of the key; and any attributes,
   * which say nothing a signature needs, passed over.
   *
   * It throws a `KeyError` of `too_large` where `der` is longer than `MOST_KEY_BYTES`;
   * `unsupported` where it holds a key of another algorithm; `invalid` where the seed is not 32
   * bytes; and `encoding` where it is not that structure in DER, the public key of version 1 is
   * not a `BIT STRING` of 32 bytes, version 0 carries one, or anything follows.
   */
  static read(der) {
    if (der.length > MOST_KEY_BYTES) {
      throw new KeyError("too_large");
    }
    const info = new Reader2(whole(der, SEQUENCE) ?? encoding());
    const version = info.version() ?? encoding();
    const algorithm = new Reader2(info.element(SEQUENCE) ?? encoding());
    const key = info.element(OCTET_STRING) ?? encoding();
    info.optional(CONTEXT_0);
    let carried3;
    if (version === 1) {
      const wrapped = info.optional(CONTEXT_1);
      carried3 = wrapped === void 0 ? info.optional(IMPLICIT_1) : whole(wrapped, BIT_STRING) ?? encoding();
    } else if (version !== 0) {
      encoding();
    }
    ended(info);
    if (!same(algorithm.element(OID) ?? encoding(), ED25519)) {
      throw new KeyError("unsupported");
    }
    ended(algorithm);
    const seed = whole(key, OCTET_STRING) ?? encoding();
    if (seed.length !== SEED_LENGTH) {
      throw new KeyError("invalid");
    }
    let public_;
    if (carried3 !== void 0) {
      const point = bits(carried3);
      if (point?.length !== ED25519_LENGTH) {
        encoding();
      }
      public_ = point.slice();
    }
    return new _Ed25519Pkcs8(new SecretBytes(seed), public_);
  }
  /** The seed, which the key is made from, for the code that signs with it. A copy. */
  exposeSeed() {
    return this.exposeSecret().expose();
  }
  /** The public key the PKCS#8 carries beside the seed, where it carries one, as it is written. */
  public() {
    return this.#public?.slice();
  }
};

// packages/ts/crypto/src/jws.ts
var MOST_COMPACT_BYTES = 16 * 1024;
var MOST_SIGNATURE_BYTES = MOST_RSA_BITS / 8;
var SAYS5 = {
  malformed: "the token is not a JWS in its compact form",
  algorithm: "the token is signed with an algorithm that is not accepted",
  critical: "the token marks a member of its header as critical, an extension that is not understood",
  unknown_key: "the token names a key that is not among the keys given",
  unfit_key: "the key the token names is not one for the algorithm it is signed with",
  unusable_key: "the key the token names cannot be read or is refused; check the keys that were given",
  wrong_signature: "the token's signature is not its key's"
};
var JwsError = class extends Error {
  name = "JwsError";
  /** Why, by the name a vector expects. */
  kind;
  /** Where the certificates the token carries do not vouch for its key, why. */
  chain;
  constructor(kind) {
    super(
      kind instanceof ChainError ? `the token's certificates do not vouch for its key: ${kind.message}` : SAYS5[kind]
    );
    this.kind = kind instanceof ChainError ? kind.kind : kind;
    this.chain = kind instanceof ChainError ? kind : void 0;
  }
};
function signingInput(header3, payload) {
  return `${base64url(header3)}.${base64url(payload)}`;
}
function compact(input, signature) {
  return `${input}.${base64url(signature)}`;
}
async function sign(signer, algorithm, key, header3, payload) {
  const input = signingInput(header3, payload);
  return Secret.of(compact(input, await signer(algorithm, key, utf8(input))));
}
var Compact = class _Compact {
  #signed;
  #header;
  #payload;
  #signature;
  constructor(signed5, header3, [payload, signature]) {
    this.#signed = signed5;
    this.#header = header3;
    this.#payload = payload;
    this.#signature = signature;
  }
  /**
   * The token `token`, of at most `most` bytes. It throws a {@link JwsError} of `malformed`
   * where it is longer, is not three parts each in base64url without padding, or has a header
   * that is not a JSON object or whose `kid` is there and not text.
   */
  static read(token2, most = MOST_COMPACT_BYTES) {
    if (longerThan(token2, most)) {
      malformed2();
    }
    const parts2 = token2.split(".");
    if (parts2.length !== 3) {
      malformed2();
    }
    const [head, body, written6] = parts2.map((part) => fromBase64url(part) ?? malformed2());
    const header3 = jsonObject(head) ?? malformed2();
    if (Object.hasOwn(header3, "kid") && typeof header3["kid"] !== "string") {
      malformed2();
    }
    const signed5 = token2.slice(0, token2.lastIndexOf("."));
    return new _Compact(signed5, header3, [body, written6]);
  }
  /** What the signature is made over: the header and the payload as they were presented, and the dot between them. */
  signingInput() {
    return this.#signed;
  }
  /** The header's member `name`, where it is text. */
  member(name3) {
    const value = Object.hasOwn(this.#header, name3) ? this.#header[name3] : void 0;
    return typeof value === "string" ? value : void 0;
  }
  /** The key the header names, its `kid`, where it names one. */
  keyId() {
    return this.member("kid");
  }
  /** The payload's bytes, a copy: what a caller changes in it is not what is checked. */
  payload() {
    return this.#payload.slice();
  }
  /** The signature's bytes, a copy: what a caller changes in it is not what is checked. */
  signature() {
    return this.#signature.slice();
  }
  /**
   * The claims the token makes of itself, its payload as a JSON object, read without its
   * signature checked: for a party that hands a token on and has to know what it says of itself
   * first, such as which audience it names. Nothing it says is taken on its word here: whoever the
   * token is for checks its signature. A token with no signature at all is not taken for one. It
   * throws a {@link JwsError} of `malformed` where the signature is empty or the payload is not
   * a JSON object.
   */
  unverifiedClaims() {
    const claims = this.#signature.length === 0 ? void 0 : jsonObject(this.#payload);
    return claims ?? malformed2();
  }
  /**
   * The algorithm the header names, where it is one of `accepted` and the header marks no member
   * as critical. It is asked before a key is looked for, so that no token chooses how it is
   * checked, and throws a {@link JwsError} of `critical` where the header has a `crit`, whatever
   * it lists, and of `algorithm` otherwise.
   */
  algorithm(accepted2) {
    if (Object.hasOwn(this.#header, "crit")) {
      throw new JwsError("critical");
    }
    const named5 = this.member("alg");
    const algorithm = named5 === void 0 ? void 0 : fromJws(named5);
    if (algorithm === void 0 || !accepted2.includes(algorithm)) {
      throw new JwsError("algorithm");
    }
    return algorithm;
  }
  /**
   * The key of `keys` the token is checked with under `algorithm`: the one its `kid` names, or
   * with no `kid` the only key the set holds. It throws a {@link JwsError} of `unknown_key` where
   * the set holds no key by that id, or with no id holds other than one key; of `unusable_key`
   * where the id names a member the set passed over; and of `unfit_key` where the key does not
   * fit `algorithm`.
   */
  key(keys, algorithm) {
    const id = this.keyId();
    let key;
    if (id === void 0) {
      key = keys.only();
    } else {
      key = keys.find(id);
      if (key === void 0 && keys.skips(id)) {
        throw new JwsError("unusable_key");
      }
    }
    if (key === void 0) {
      throw new JwsError("unknown_key");
    }
    if (!key.fits(algorithm)) {
      throw new JwsError("unfit_key");
    }
    return key;
  }
  /**
   * That the token's signature is `key`'s under `algorithm`, as `verify` checks it. It throws a
   * {@link JwsError} of `unfit_key` where the key does not fit the algorithm, of `malformed`
   * where the signature is longer than {@link MOST_SIGNATURE_BYTES}, of `unusable_key` where
   * `verify` refuses the key or the algorithm, and of `wrong_signature` where the signature does
   * not hold.
   */
  async verify(verify4, algorithm, key) {
    if (!key.fits(algorithm)) {
      throw new JwsError("unfit_key");
    }
    await this.#holds(verify4, algorithm, key.verifying());
  }
  /**
   * The certificates the header's `x5c` carries, the key's own first. It throws a
   * {@link JwsError} of `unknown_key` where the header carries none, and of `malformed` where
   * `x5c` is not a list of one to {@link MOST_CHAIN} certificates, each in base64 with its
   * padding.
   */
  certificates() {
    if (!Object.hasOwn(this.#header, "x5c")) {
      throw new JwsError("unknown_key");
    }
    const listed2 = this.#header["x5c"];
    if (!Array.isArray(listed2) || listed2.length === 0 || listed2.length > MOST_CHAIN) {
      return malformed2();
    }
    return listed2.map((written6) => {
      const der = typeof written6 === "string" ? fromBase64(written6) : void 0;
      try {
        return Certificate.read(der ?? malformed2());
      } catch {
        return malformed2();
      }
    });
  }
  /**
   * That the token's signature is under `algorithm` by the key of the first certificate its
   * `x5c` carries, once `check` finds the chain vouches for that key, as `verify` checks both.
   * It answers that certificate, whose subject says whose key it is.
   *
   * It throws as {@link Compact.certificates}; a {@link JwsError} of the chain's own kind where
   * the chain does not vouch for its key; and as {@link Compact.verify}, where the key does not
   * fit the algorithm or does not hold.
   */
  async verifyChained(verify4, algorithm, check2) {
    const chain2 = this.certificates();
    try {
      await check2.verify(verify4, chain2);
    } catch (error) {
      throw new JwsError(error);
    }
    const [own] = chain2;
    if (own.key().kind() !== keyOf(algorithm)) {
      throw new JwsError("unfit_key");
    }
    await this.#holds(verify4, algorithm, own.key());
    return own;
  }
  /** That the signature is `key`'s under `algorithm`: a signature longer than any algorithm makes is no signature. */
  async #holds(verify4, algorithm, key) {
    if (this.#signature.length > MOST_SIGNATURE_BYTES) {
      malformed2();
    }
    let holds7;
    try {
      holds7 = await verify4(algorithm, key, utf8(this.#signed), this.signature());
    } catch {
      throw new JwsError("unusable_key");
    }
    if (!holds7) {
      throw new JwsError("wrong_signature");
    }
  }
  /** What a token shows of itself: the algorithm and the key it names. */
  toString() {
    return `Compact { alg: ${this.member("alg") ?? "-"}, kid: ${this.keyId() ?? "-"} }`;
  }
  toJSON() {
    return { alg: this.member("alg") ?? null, kid: this.keyId() ?? null };
  }
};
function malformed2() {
  throw new JwsError("malformed");
}

// packages/ts/crypto/src/jwt.ts
var JwtClaims = class _JwtClaims {
  #members = [];
  /** It, with the claim `name` set to the text `value`, after those it has. */
  text(name3, value) {
    if (typeof value !== "string") {
      throw new RangeError("a claim of a text is a string");
    }
    return this.#with(name3, value);
  }
  /**
   * It, with the claim `name` set to the whole number `value`, after those it has: such as a time,
   * in seconds since 1970, as RFC 7519's `NumericDate` counts it. A number that is no safe
   * integer is a `RangeError`: it would be written otherwise than the crate writes it.
   */
  number(name3, value) {
    if (!Number.isSafeInteger(value)) {
      throw new RangeError("a claim of a number is a whole one, written as it is");
    }
    return this.#with(name3, value);
  }
  /** The claims as a token's payload: a JSON object of each claim in the order it was added, with no space. */
  written() {
    return object(this.#members);
  }
  /** The names of its claims, and nothing they say. */
  toString() {
    return `JwtClaims { ${this.#members.map(([name3]) => JSON.stringify(name3)).join(", ")} }`;
  }
  /** The names of its claims, and nothing they say. */
  toJSON() {
    return { names: this.#members.map(([name3]) => name3) };
  }
  /** It, with the claim `name` set to `value`, where it has none of that name. */
  #with(name3, value) {
    if (typeof name3 !== "string") {
      throw new RangeError("a claim is named by a string");
    }
    if (this.#members.some(([named5]) => named5 === name3)) {
      throw new RangeError("a claim is named once");
    }
    const claims = new _JwtClaims();
    claims.#members = [...this.#members, [name3, value]];
    return claims;
  }
};
inspectedAs(JwtClaims, "JwtClaims", (one2) => one2.toJSON());
function jwtHeader(algorithm, keyId2) {
  if (keyId2 !== void 0 && typeof keyId2 !== "string") {
    throw new RangeError("a key is named by a string");
  }
  const alg = jwsNameOf(algorithm);
  if (alg === void 0) {
    throw new RangeError("JWS gives the algorithm no name");
  }
  return object([
    ["alg", alg],
    ["typ", "JWT"],
    ...keyId2 === void 0 ? [] : [["kid", keyId2]]
  ]);
}
function object(members) {
  const written6 = members.map(
    ([name3, value]) => `${JSON.stringify(name3)}:${JSON.stringify(value)}`
  );
  return `{${written6.join(",")}}`;
}

// packages/ts/crypto/src/parts.ts
var DIGEST_LENGTH = 32;
var WORDS2 = 2 ** 32;
function framed(framing, part) {
  if (framing === "netstring") {
    return [utf8(`${part.length}:`), part, utf8(",")];
  }
  const length = new Uint8Array(8);
  new DataView(length.buffer).setBigUint64(0, BigInt(part.length), framing === "little_endian");
  return [length, part];
}
var Parts = class _Parts {
  #framing;
  #hash = new Sha256();
  /**
   * A digest under `tag`, which names what is digested and the version of how, such as
   * `app/fingerprint/1`; under none where it is null, as {@link Parts.untagged} is.
   */
  constructor(framing, tag2) {
    this.#framing = framing;
    if (tag2 !== null) {
      this.part(tag2);
    }
  }
  /**
   * A digest of the parts alone, under no tag: only for a program that keeps digests it took before
   * it named a tag, which cannot change. The list is still framed, but nothing tells such a digest
   * from another kind's of the same parts, so a new use names a tag.
   */
  static untagged(framing) {
    return new _Parts(framing, null);
  }
  /** Adds `part` after those before it, and answers this digest for the next. */
  part(part) {
    for (const written6 of framed(this.#framing, typeof part === "string" ? utf8(part) : part)) {
      this.#hash.update(written6);
    }
    return this;
  }
  /** The SHA-256 of the tag and the parts as they were framed; more parts may follow it. */
  digest() {
    return new Digest(this.#hash.digest());
  }
};
var Digest = class _Digest {
  #bytes;
  /**
   * The SHA-256 of `bytes` as they are, a text as its bytes of UTF-8, with no tag and no framing:
   * the digest of one whole text or file, such as a body a header carries the digest of.
   */
  static of(bytes4) {
    return new _Digest(sha256(typeof bytes4 === "string" ? utf8(bytes4) : bytes4));
  }
  /** The digest whose 32 bytes are `bytes`, such as one kept as bytes. */
  constructor(bytes4) {
    if (bytes4.length !== DIGEST_LENGTH) {
      throw new RangeError(`a digest is 32 bytes, not ${bytes4.length}`);
    }
    this.#bytes = Uint8Array.from(bytes4);
  }
  /** A copy of the digest's 32 bytes. */
  bytes() {
    return Uint8Array.from(this.#bytes);
  }
  /** The digest as 64 lower-case hexadecimal digits. */
  hex() {
    return hex(this.#bytes);
  }
  /** Its first 16 bytes as 32 lower-case hexadecimal digits, the first half of {@link hex}. */
  halfHex() {
    return hex(this.#bytes.subarray(0, DIGEST_LENGTH / 2));
  }
  toString() {
    return this.hex();
  }
  /**
   * The digest read as a number from 0 to `count` - 1 with no bias, as the Rust crate reads it:
   * its eight 32-bit words, most significant byte first, and the first below the largest multiple
   * of `count` within 2^32, by its remainder. Below that multiple every bucket has as many words
   * as every other. Where all eight are past it, the words of the SHA-256 of the digest's bytes
   * are read the same way, and so on; each word is taken with a chance above one half, so the
   * loop ends.
   */
  bucket(count2) {
    if (!Number.isInteger(count2) || count2 < 1 || count2 >= WORDS2) {
      throw new RangeError(`a count of buckets is from 1 to 4294967295, not ${count2}`);
    }
    const limit = WORDS2 - WORDS2 % count2;
    let digest = this.#bytes;
    for (; ; ) {
      const view = new DataView(digest.buffer, digest.byteOffset, DIGEST_LENGTH);
      for (let at3 = 0; at3 < DIGEST_LENGTH; at3 += 4) {
        const word2 = view.getUint32(at3);
        if (word2 < limit) {
          return word2 % count2;
        }
      }
      digest = sha256(digest);
    }
  }
};
var BUCKET_TAG = "lunarlight-crypto/bucket/1";
var ROLLOUT_TAG = "lunarlight-crypto/rollout/1";
function bucket(experiment, subject, count2) {
  return new Parts("big_endian", BUCKET_TAG).part(experiment).part(subject).digest().bucket(count2);
}
function rollout(name3, subject, percent) {
  if (!Number.isInteger(percent) || percent < 0) {
    throw new RangeError(`a share is a whole percent from 0, not ${percent}`);
  }
  return new Parts("big_endian", ROLLOUT_TAG).part(name3).part(subject).digest().bucket(100) < percent;
}

// packages/ts/crypto/src/sealing.ts
var CIPHERS = ["AES-256-GCM", "ChaCha20-Poly1305"];
function cipherNamed(name3) {
  return CIPHERS.find((cipher) => cipher === name3);
}
function sealingInfo(purpose, cipher) {
  const named5 = utf8(purpose);
  return cipher === "AES-256-GCM" ? named5 : joined([named5, Uint8Array.of(0), utf8(cipher)]);
}

// packages/ts/crypto/src/vapid.ts
var MOST_LIFETIME = 24 * 3600;
var LIFETIME = 12 * 3600;
var MOST_SUBJECT_BYTES = 512;
var MOST_AUDIENCE_BYTES = 512;
var HEADER = '{"typ":"JWT","alg":"ES256"}';
var MAILTO = "mailto:";
var HTTPS = "https://";
var UNENCODED = /^[A-Za-z0-9\-._~:/?#[\]@!$&'()*+,;=%]*$/u;
var SAYS6 = {
  curve: "the key is not an EC key on P-256, which ES256 signs with",
  unpaired: "the key carries no public half beside it; give it as a JWK, as the base64url pair, or as PEM written with its public point",
  subject: `the contact is not a mailto: address or an https: address of at most ${MOST_SUBJECT_BYTES} bytes`,
  audience: `the push service is not named by an https origin of at most ${MOST_AUDIENCE_BYTES} bytes`,
  lifetime: `a token is good for at least a second and at most ${MOST_LIFETIME / 3600} hours`
};
var VapidError = class extends TypeError {
  name = "VapidError";
  /** Why, by the name a vector expects. */
  kind;
  constructor(kind) {
    super(SAYS6[kind]);
    this.kind = kind;
  }
};
function heldOf(key) {
  const der = key.exposePkcs8();
  try {
    return new SecretBytes(der, key.name());
  } finally {
    der.fill(0);
  }
}
var VapidKey = class _VapidKey extends HoldsSecret {
  #private;
  #public;
  #written;
  constructor(key, point) {
    super(heldOf(key));
    this.#private = key;
    this.#public = PublicKey.ec("P-256", point);
    this.#written = base64url(point);
  }
  /**
   * The key whose private half is `key`, which carries its public point: a JWK, PEM or PKCS#8
   * written with it, as most tools write a key they made. It throws a {@link VapidError} of
   * `curve` where it is not on P-256, and of `unpaired` where it carries no public point.
   */
  static of(key) {
    if (key.kind() !== "ec_p256") {
      throw new VapidError("curve");
    }
    return new _VapidKey(key, key.ecPoint() ?? unpaired());
  }
  /**
   * The key of the pair a Web Push library hands out: the public point and the private scalar,
   * each in base64url, the scalar a secret. The pair is written into PKCS#8 with its point, so
   * that the implementation that signs refuses halves that are not one key's. It throws a
   * `KeyError` of `encoding` where either is not base64url, of `unsupported` where the point is
   * compressed, and of `invalid` where the point or the scalar is not as long as one on P-256; a
   * refusal of the scalar names its secret.
   */
  static fromBase64url(point, scalar2) {
    const bytes4 = fromBase64url(point) ?? refused2("encoding");
    PublicKey.ec("P-256", bytes4);
    const value = fromBase64url(scalar2.expose()) ?? refused2("encoding", scalar2.name);
    if (value.length !== curveLength("P-256")) {
      refused2("invalid", scalar2.name);
    }
    const key = PrivateKey.ec("P-256", value, bytes4, scalar2.name);
    value.fill(0);
    return new _VapidKey(key, bytes4);
  }
  /** The private key, for the implementation that signs with it. */
  private() {
    return this.#private;
  }
  /** The public half. */
  public() {
    return this.#public;
  }
  /**
   * The public point in base64url without padding: the `applicationServerKey` a browser
   * subscribes with, and the `k` of each request.
   */
  applicationServerKey() {
    return this.#written;
  }
};
var Subject = class _Subject {
  #text;
  constructor(text2) {
    this.#text = text2;
  }
  /**
   * The contact `text`: `mailto:` and a mailbox with an `@` that is neither first nor last, or
   * `https://` and a host, with no login, in at most {@link MOST_SUBJECT_BYTES} bytes. It throws
   * a {@link VapidError} of `subject` where it is not one.
   */
  static of(text2) {
    const at3 = text2.startsWith(MAILTO) ? text2.indexOf("@", MAILTO.length) : 0;
    const addressed2 = at3 > MAILTO.length && at3 + 1 < text2.length;
    const site = text2.startsWith(HTTPS) && host(text2.slice(HTTPS.length)) !== void 0;
    if (utf8(text2).length <= MOST_SUBJECT_BYTES && UNENCODED.test(text2) && (addressed2 || site)) {
      return new _Subject(text2);
    }
    throw new VapidError("subject");
  }
  /** The contact as it was given. */
  text() {
    return this.#text;
  }
};
var Claims = class _Claims {
  #audience;
  #expires;
  #subject;
  constructor(audience, expires, subject) {
    this.#audience = audience;
    this.#expires = expires;
    this.#subject = subject;
  }
  /**
   * The claims of a token for the push service at `audience` that lasts `lifetime` seconds from
   * `now`, the time the caller's clock gives, counted in whole seconds.
   *
   * A push service refuses a token whose `aud` is not the origin of the endpoint it was sent to,
   * so it is `https://` and a host, with a port where the endpoint names one, and nothing after;
   * and one that lasts longer than a day, so it lasts {@link LIFETIME} by default and
   * {@link MOST_LIFETIME} at most. It throws a {@link VapidError} of `audience` where the audience
   * is not an origin of at most {@link MOST_AUDIENCE_BYTES} bytes, and of `lifetime` where the
   * token would last less than a second or longer than a day; a lifetime with a fraction of a
   * second is counted in its whole seconds. It throws a `RangeError` where `now` holds no time.
   */
  static of(audience, subject, now, lifetime = LIFETIME) {
    const found = audience.startsWith(HTTPS) ? host(audience.slice(HTTPS.length)) : void 0;
    const origin = found !== void 0 && found.length + HTTPS.length === audience.length;
    if (longerThan(audience, MOST_AUDIENCE_BYTES) || !UNENCODED.test(audience) || !origin) {
      throw new VapidError("audience");
    }
    if (!(Math.floor(lifetime) >= 1 && lifetime <= MOST_LIFETIME)) {
      throw new VapidError("lifetime");
    }
    const seconds2 = secondInDate(now);
    if (Number.isNaN(seconds2)) {
      throw new RangeError("a token is made at a time a clock reads, not at an invalid date");
    }
    return new _Claims(audience, seconds2 + Math.floor(lifetime), subject);
  }
  /** The push service's origin, the `aud`. */
  audience() {
    return this.#audience;
  }
  /** When the token stops being good, in seconds since 1970, the `exp`. */
  expires() {
    return this.#expires;
  }
  /** Whom to contact, the `sub`. */
  subject() {
    return this.#subject;
  }
  /**
   * The claims as the token's payload: `aud`, `exp` and `sub`, in that order and without spaces,
   * written as {@link JwtClaims} writes any JWT's. Neither text holds a character JSON escapes.
   */
  payload() {
    return new JwtClaims().text("aud", this.#audience).number("exp", this.#expires).text("sub", this.#subject.text()).written();
  }
};
function vapidToken(signer, key, claims) {
  return sign(signer, "EcdsaP256Sha256", key.private(), utf8(HEADER), utf8(claims.payload()));
}
function vapidAuthorization(token2, key) {
  return SecretText.of("vapid t=").andSecret(token2).and(`, k=${key.applicationServerKey()}`);
}
function host(rest) {
  const end2 = rest.search(/[/?#]/u);
  const found = end2 === -1 ? rest : rest.slice(0, end2);
  return found === "" || found.includes("@") ? void 0 : found;
}
function unpaired() {
  throw new VapidError("unpaired");
}
function refused2(reason, name3) {
  throw new KeyError(reason, name3);
}

// packages/ts/session/src/index.ts
var src_exports4 = {};
__export(src_exports4, {
  ABSOLUTE: () => ABSOLUTE,
  CrossSite: () => CrossSite,
  Form: () => Form,
  FormToken: () => FormToken,
  IDLE: () => IDLE,
  ID_BYTES: () => ID_BYTES,
  KEY_PREFIX: () => KEY_PREFIX,
  KINDS: () => KINDS3,
  Limits: () => Limits5,
  ModuleRequired: () => ModuleRequired,
  SAFE_METHODS: () => SAFE_METHODS,
  SessionError: () => SessionError,
  SessionId: () => SessionId,
  SessionKey: () => SessionKey,
  TOUCH: () => TOUCH,
  VERSION: () => VERSION,
  holds: () => holds,
  refused: () => refused3,
  requireWasm: () => requireWasm,
  says: () => says,
  useWasm: () => useWasm,
  whyNot: () => whyNot
});

// packages/ts/problem/src/code.ts
function uri({ index, code }) {
  return `${index}#${lower(code)}`;
}

// packages/ts/problem/src/problem.ts
var Problem = class _Problem extends Error {
  name = "Problem";
  /** The kind of problem it is. */
  code;
  /** What happened, in one plain sentence. */
  what;
  /** What it means for the reader. */
  means;
  /** What to do about it, phrased as something to do rather than something to know. */
  todo;
  /** The underlying technical detail, any credential in it withheld. */
  detail;
  /** Whole seconds until asking again may succeed, where that is known. */
  retryAfter;
  /** @throws TypeError where the wait is not a number of milliseconds of none or more. */
  constructor(code, what, means, todo, detail, { retryAfterMs, cause } = {}) {
    super(`${code.toString()}: ${what}`, cause === void 0 ? void 0 : { cause });
    this.code = code;
    this.what = what;
    this.means = means;
    this.todo = todo;
    this.detail = detail === void 0 ? void 0 : withheldText(detail);
    if (retryAfterMs !== void 0 && !(Number.isFinite(retryAfterMs) && retryAfterMs >= 0)) {
      throw new TypeError(`a wait of ${String(retryAfterMs)} ms is no wait`);
    }
    this.retryAfter = retryAfterMs === void 0 ? void 0 : Math.ceil(retryAfterMs / 1e3);
  }
  /** What it carries beside its explanation, to make another like it. */
  #beside() {
    const { retryAfter, cause } = this;
    return { retryAfterMs: retryAfter === void 0 ? void 0 : retryAfter * 1e3, cause };
  }
  /**
   * The problem with the underlying technical detail, any credential in it withheld.
   *
   * Detail is where a service's own words are quoted, and a service that echoes its
   * configuration back in an error is ordinary. So the withholding happens here rather than at
   * each place that quotes one.
   */
  withDetail(detail) {
    return new _Problem(this.code, this.what, this.means, this.todo, detail, this.#beside());
  }
  /**
   * The problem, saying that asking again may succeed once `milliseconds` have passed, and not
   * before.
   *
   * A value the problem carries and nothing more: {@link respond} says it as a `Retry-After`
   * header, and whoever tries again decides whether to. A wait is said in whole seconds, as that
   * header says it, so a part of a second is rounded up: asking a moment late costs a moment,
   * and asking a moment early costs another refusal.
   *
   * @throws TypeError where the wait is not a number of milliseconds of none or more.
   */
  withRetryAfter(milliseconds) {
    return this.#again({ ...this.#beside(), retryAfterMs: milliseconds });
  }
  /**
   * The problem, led to by `cause`.
   *
   * Several problems often share one root: twenty requests fail because one name does not
   * resolve. Each says what happened to it, and the cause says why, once, where every one of
   * them can point at it.
   */
  causedBy(cause) {
    return this.#again({ ...this.#beside(), cause });
  }
  /** The problem, carrying `beside`. Its detail is withheld already, and is not again. */
  #again(beside) {
    const made = new _Problem(this.code, this.what, this.means, this.todo, void 0, beside);
    return Object.assign(made, { detail: this.detail });
  }
  /** How much it matters: its code's severity. */
  get severity() {
    return this.code.severity;
  }
  /** What a process that ends on it exits with: the number its code is declared with. */
  get exit() {
    return this.code.exit;
  }
  /** The HTTP status it is said with: the one its code is declared with. */
  get status() {
    return this.code.declaration.status;
  }
  /** The code and what happened, on one line, for a log. */
  toString() {
    return this.message;
  }
  /**
   * The problem document, without the detail. A wait and a cause are in it only where there is
   * one: a member that is there with nothing in it reads as a wait of no time, or a cause that is
   * empty.
   */
  toJSON() {
    const { declaration } = this.code;
    return {
      type: uri(declaration),
      title: declaration.title,
      status: declaration.status,
      detail: this.what,
      code: declaration.code,
      means: this.means,
      todo: this.todo,
      severity: this.severity,
      ...this.retryAfter === void 0 ? {} : { retry_after: this.retryAfter },
      ...this.cause === void 0 ? {} : { cause: this.cause.toJSON() }
    };
  }
  /**
   * The problem document as the text a surface answers with: its members in their order, its
   * cause a document of its own, and the detail given with `withDetail` left out, as the Rust
   * crate's `document` writes it; `what` is the document's `detail`.
   */
  document() {
    return JSON.stringify(this);
  }
};

// packages/ts/session/src/error.ts
var SAYS7 = {
  cross_origin: "the request was sent by another site's page",
  form_token: "the request does not carry its session's form token",
  bad_key: "a kept key is not `sha256:` and 64 lowercase hex digits",
  bad_origin: "an origin is no URL of https or http with a host",
  unrandom: "no random bytes could be drawn"
};
var KINDS3 = Object.keys(SAYS7);
var REFUSED = "Nothing the request asked for was done.";
var UNMADE = "No session was begun, found or checked.";
function explained(kind) {
  switch (kind) {
    case "cross_origin":
      return [
        "Another site's page sent the request.",
        REFUSED,
        "Send it again from the application's own page."
      ];
    case "form_token":
      return [
        "The request does not carry its form's token.",
        REFUSED,
        "Reload the page and send the form again."
      ];
    case "bad_key":
      return [
        "A session's kept key is not written as one.",
        UNMADE,
        "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256."
      ];
    case "bad_origin":
      return [
        "An origin the application names as its own is not one.",
        UNMADE,
        "Name each origin as a browser does, such as `https://notes.example`."
      ];
    default:
      return [
        "No random bytes could be drawn.",
        UNMADE,
        "Check that the host has a source of random bytes; no id is made from a weaker one."
      ];
  }
}
function says(kind) {
  return SAYS7[kind];
}
function refused3(kind) {
  return kind === "cross_origin" || kind === "form_token";
}
var SessionError = class extends Error {
  name = "SessionError";
  /** What went wrong, the same in every language. */
  kind;
  /** @internal */
  constructor(kind, cause) {
    super(cause === void 0 ? SAYS7[kind] : `${SAYS7[kind]}: ${cause}`);
    this.kind = kind;
  }
  explain(code) {
    const [what, means, todo] = explained(this.kind);
    return new Problem(code, what, means, todo, this.message);
  }
};

// packages/ts/session/src/wasm.ts
var VERSION = "0.0.0";
var taken = handoff("session", VERSION, [
  "sessionDraw",
  "sessionKey",
  "sessionStanding",
  "sessionCheck"
]);
async function useWasm(given2, options) {
  if (options?.required === true) {
    await taken.require(given2);
    return true;
  }
  return taken.use(given2);
}
async function requireWasm(given2) {
  await taken.require(given2);
}
function whyNot() {
  return taken.whyNot();
}
function handed() {
  return taken.module();
}
function refusal(kind) {
  return KINDS3.includes(kind) ? new SessionError(kind) : void 0;
}
function asking(call) {
  return JSON.parse(through(call, refusal));
}
function drawn(asked3, count2, random = HOST_RANDOM) {
  let bytes4 = new Uint8Array(count2);
  try {
    random(bytes4);
  } catch {
    bytes4 = new Uint8Array();
  }
  try {
    return asking(() => asked3.sessionDraw(bytes4)).id;
  } finally {
    bytes4.fill(0);
  }
}
function keyed2(asked3, request) {
  if ("presented" in request) {
    const secrets = [request.presented];
    const named5 = JSON.stringify({ presented: { secret: 0 } });
    return asking(() => asked3.sessionKey(named5, secrets)).key;
  }
  return asking(() => asked3.sessionKey(JSON.stringify(request), [])).key;
}
function stood(asked3, request) {
  return asking(() => asked3.sessionStanding(JSON.stringify(request)));
}
function header2(carried3) {
  return carried3 ?? null;
}
function checked(asked3, origins, method, site, origin, tokens) {
  const secrets = [];
  const form = tokens === void 0 ? void 0 : {
    expected: { secret: secrets.push(tokens[0]) - 1 },
    presented: tokens[1] === void 0 ? null : { secret: secrets.push(tokens[1]) - 1 }
  };
  const request = { origins, method, site: header2(site), origin: header2(origin), form };
  return asking(() => asked3.sessionCheck(JSON.stringify(request), secrets)).sent;
}

// packages/ts/http/src/field.ts
var TOKEN = /[!#$%&'*+\-.^_`|~0-9A-Za-z]+/y;
function tokenAt(text2, at3) {
  TOKEN.lastIndex = at3;
  const found = TOKEN.exec(text2)?.[0];
  return found === void 0 ? void 0 : [found, at3 + found.length];
}
function quotedAt(text2, at3) {
  let end2 = at3;
  for (; ; ) {
    const character = text2[end2];
    if (character === void 0) {
      return void 0;
    }
    if (character === '"') {
      break;
    }
    end2 += character === "\\" ? 2 : 1;
  }
  const value = text2.slice(at3, end2).replace(/\\(.)/gsu, "$1");
  return /[^\P{Cc}\t]/u.test(value) ? void 0 : [value, end2 + 1];
}
function parameterIn(parameters, name3) {
  const wanted = lower(name3);
  return parameters.find(([held3]) => held3 === wanted)?.[1];
}

// packages/ts/http/src/authorization.ts
function parametersAt(text2, from) {
  const parameters = [];
  let at3 = skip(text2, from, BETWEEN);
  while (at3 < text2.length) {
    const name3 = tokenAt(text2, at3);
    const equals = name3 === void 0 ? at3 : skip(text2, name3[1], SPACE2);
    if (name3 === void 0 || text2[equals] !== "=") {
      return void 0;
    }
    const start = skip(text2, equals + 1, SPACE2);
    const said = text2[start] === '"' ? quotedAt(text2, start + 1) : tokenAt(text2, start);
    const named5 = lower(name3[0]);
    if (said === void 0 || parameters.some(([held3]) => held3 === named5) || parameters.length === Authorization.MOST_PARAMETERS) {
      return void 0;
    }
    parameters.push([named5, Secret.of(said[0])]);
    const after2 = skip(text2, said[1], SPACE2);
    if (after2 < text2.length && text2[after2] !== ",") {
      return void 0;
    }
    at3 = skip(text2, after2, BETWEEN);
  }
  return parameters;
}
var Authorization = class _Authorization {
  /** The most bytes of an `Authorization` value that are read. */
  static MOST_BYTES = 16 << 10;
  /** The most parameters read on one credential. */
  static MOST_PARAMETERS = 16;
  #scheme;
  #token68;
  #parameters;
  constructor(scheme2, token68, parameters) {
    this.#scheme = scheme2;
    this.#token68 = token68;
    this.#parameters = parameters;
  }
  /**
   * One `Authorization` value read as RFC 9110 writes credentials; nothing where it is longer than
   * {@link Authorization.MOST_BYTES}, has more than {@link Authorization.MOST_PARAMETERS}
   * parameters or one named twice, or is not wholly in the grammar.
   */
  static parse(value) {
    if (longerThan(value, _Authorization.MOST_BYTES)) {
      return void 0;
    }
    const text2 = trimmed(value, " 	");
    const scheme2 = tokenAt(text2, 0);
    if (scheme2 === void 0) {
      return void 0;
    }
    let at3 = scheme2[1];
    if (at3 === text2.length) {
      return new _Authorization(scheme2[0], void 0, []);
    }
    if (text2[at3] !== " " && text2[at3] !== "	") {
      return void 0;
    }
    at3 = skip(text2, at3, SPACE2);
    const rest = text2.slice(at3);
    if (/^[A-Za-z0-9\-._~+/]+=*$/.test(rest)) {
      return new _Authorization(scheme2[0], Secret.of(rest), []);
    }
    const parameters = parametersAt(text2, at3);
    return parameters === void 0 ? void 0 : new _Authorization(scheme2[0], void 0, parameters);
  }
  /**
   * The credentials `headers` carry: those of the one `Authorization` field, and nothing where
   * there is none, where there are two, or where it is no credential.
   */
  static read(headers) {
    const sent = headers.filter(([name3]) => lower(name3) === "authorization");
    const [one2] = sent;
    return one2 === void 0 || sent.length > 1 ? void 0 : _Authorization.parse(one2[1]);
  }
  /** The scheme, as it was written. */
  scheme() {
    return this.#scheme;
  }
  /** Whether the credentials are of `scheme`, whatever the case of either. */
  is(scheme2) {
    return lower(this.#scheme) === lower(scheme2);
  }
  /** The token68 the credentials carry in place of parameters, where they carry one. */
  token68() {
    return this.#token68;
  }
  /** The value of the parameter `name`, whatever its case, where it was written. */
  parameter(name3) {
    return parameterIn(this.#parameters, name3);
  }
  /** Every parameter, in the order written, each name in lower case. */
  parameters() {
    return [...this.#parameters];
  }
  /** The bearer token: the token68 of credentials of the `Bearer` scheme, in any case. */
  bearer() {
    return this.is("Bearer") ? this.#token68 : void 0;
  }
  /**
   * The value of an `Authorization` field of the `Basic` scheme (RFC 7617): `Basic `, then `user`,
   * `:` and `password` as UTF-8 in base64, padded. Nothing where `user` holds a `:`, which a service
   * reads as the end of the user, or where either holds one of ASCII's control characters, which
   * RFC 7617 refuses in both. The encoded pair holds the password, so it is a secret, shown by the
   * password's name where it has one.
   */
  static basicHeader(user, password) {
    if (user.includes(":") || controlled(user) || controlled(password.expose())) {
      return void 0;
    }
    const encoded2 = base64(utf8(`${user}:${password.expose()}`));
    return SecretText.of("Basic ").andSecret(new Secret(encoded2, password.name));
  }
  /**
   * The user and the password of credentials of the `Basic` scheme, in any case: its token68 read
   * as base64, padded as it writes it, and parted at the first `:`; nothing where it is no such
   * pair in UTF-8.
   */
  basic() {
    const token2 = this.is("Basic") ? this.#token68?.expose() : void 0;
    const decoded5 = token2 === void 0 ? void 0 : fromBase64(token2);
    const text2 = decoded5 === void 0 ? void 0 : textOf(decoded5);
    const pair = text2 === void 0 ? void 0 : cut(text2, ":");
    return pair === void 0 ? void 0 : [Secret.of(pair[0]), Secret.of(pair[1])];
  }
};
function controlled(text2) {
  for (const character of text2) {
    const point = Number(character.codePointAt(0));
    if (point < 32 || point === 127) {
      return true;
    }
  }
  return false;
}
var SPACE2 = /* @__PURE__ */ new Set([" ", "	"]);
var BETWEEN = /* @__PURE__ */ new Set([" ", "	", ","]);
function skip(text2, at3, these) {
  let end2 = at3;
  while (these.has(text2.charAt(end2))) {
    end2++;
  }
  return end2;
}

// packages/ts/http/src/reference.ts
function split(text2) {
  const at3 = text2.search(/[:/?#]/);
  const schemed = at3 > 0 && text2[at3] === ":";
  const scheme2 = schemed ? text2.slice(0, at3) : void 0;
  let rest = schemed ? text2.slice(at3 + 1) : text2;
  let authority;
  if (rest.startsWith("//")) {
    const after2 = rest.slice(2);
    const end2 = after2.search(/[/?#]/);
    authority = end2 < 0 ? after2 : after2.slice(0, end2);
    rest = end2 < 0 ? "" : after2.slice(end2);
  }
  const [before, fragment] = parted(rest, "#");
  const [path2, query] = parted(before, "?");
  return { scheme: scheme2, authority, path: path2, query, fragment };
}
function parted(text2, mark) {
  const at3 = text2.indexOf(mark);
  return at3 < 0 ? [text2, void 0] : [text2.slice(0, at3), text2.slice(at3 + 1)];
}

// packages/ts/http/src/base.ts
var READ_AS_WRITTEN = /^[\x21-\x5b\x5d-\x7e]*$/;
var READ_OTHERWISE = /[%<>[\]^|]/;
var ADDRESS = /^\[[\da-fA-F:.]+\]/;
var OWN_PORTS = /* @__PURE__ */ new Map([
  ["https", 443],
  ["http", 80]
]);
var C0_AND_SPACE = String.fromCharCode(...Array.from({ length: 33 }, (_, unit) => unit));
function originOf(url) {
  const found = agreed(url);
  if (found === void 0) {
    return void 0;
  }
  const [scheme2, host2, port] = found;
  const shownPort = port === void 0 || port === OWN_PORTS.get(scheme2) ? "" : `:${port}`;
  return `${scheme2}://${lower(host2)}${shownPort}`;
}
function agreed(url) {
  const { scheme: written6, authority } = split(url);
  if (written6 === void 0 || authority === void 0) {
    return void 0;
  }
  const scheme2 = lower(written6);
  if (!OWN_PORTS.has(scheme2) || !READ_AS_WRITTEN.test(authority)) {
    return void 0;
  }
  const found = authorityOf(authority.slice(authority.lastIndexOf("@") + 1));
  if (typeof found === "string") {
    return void 0;
  }
  const [host2, port] = found;
  const alike = host2.startsWith("[") ? ADDRESS.test(host2) : !READ_OTHERWISE.test(host2);
  return alike ? [scheme2, host2, port] : void 0;
}
function authorityOf(authority) {
  const parts2 = authority.startsWith("[") ? bracketed(authority) : named(authority);
  if (typeof parts2 === "string") {
    return parts2;
  }
  const [host2, port] = parts2;
  if (host2 === "" || host2 === "[]") {
    return "host";
  }
  if (port === void 0) {
    return [host2, void 0];
  }
  const number3 = Number(port);
  return /^\d+$/.test(port) && number3 <= 65535 ? [host2, number3] : "port";
}
function bracketed(authority) {
  const end2 = authority.indexOf("]");
  if (end2 === -1) {
    return "host";
  }
  const after2 = authority.slice(end2 + 1);
  if (after2 !== "" && !after2.startsWith(":")) {
    return "port";
  }
  return [authority.slice(0, end2 + 1), after2 === "" ? void 0 : after2.slice(1)];
}
function named(authority) {
  const at3 = authority.indexOf(":");
  return at3 < 0 ? [authority, void 0] : [authority.slice(0, at3), authority.slice(at3 + 1)];
}

// packages/ts/http/src/header.ts
var SAYS8 = {
  name: "a header's name is a token of RFC 9110",
  value: "a header's value is ASCII, with no control byte but a tab and no white space at either end"
};
var HeaderError = class extends RefusedAt {
  name = "HeaderError";
  /**
   * The name of the secret the fault is in, where the value was given as a `SecretText` and the
   * byte the fault is at is one of a secret that has a name: nothing where the fault is in plain
   * text, in a secret with no name, or in a header's name, and nothing from {@link unwritable},
   * which is given the value as text.
   */
  secretName;
  /** @internal */
  constructor(kind, at3, secret) {
    super(kind, SAYS8[kind], at3);
    this.secretName = secret;
    if (secret !== void 0) {
      this.message = `${this.message}, in the secret ${secret}`;
    }
  }
};
function unwritable(name3, value) {
  return faultOf(name3, value, /(?:^[ \t])|[^\t\x20-\x7e]|(?:[ \t]$)/);
}
function faultOf(name3, value, refused6) {
  const named5 = name3 === "" ? 0 : /[^!#$%&'*+\-.^_`|~0-9A-Za-z]/.exec(name3)?.index;
  if (named5 !== void 0) {
    return new HeaderError("name", named5);
  }
  const at3 = refused6.exec(value)?.index;
  return at3 === void 0 ? void 0 : new HeaderError("value", utf8(value.slice(0, at3)).length);
}

// packages/ts/units/src/time.ts
var LENGTHS = {
  ms: 1,
  s: 1e3,
  m: 6e4,
  h: 36e5,
  d: 864e5,
  w: 6048e5
};
var TIME_UNITS = Object.keys(LENGTHS);
function millisecondsOf(unit) {
  return LENGTHS[unit];
}
var MOST_MILLISECONDS = Number.MAX_SAFE_INTEGER;
var SAYS9 = {
  empty: "the text holds no length of time or rate",
  too_long: "the text is longer than any length of time or rate is written in",
  number: "the number is not decimal digits alone, with no sign and no point",
  unit: "the unit is none of ms, s, m, h, d and w",
  ambiguous: "the unit is written in another case and could mean another length: write ms, s, m, h, d or w",
  too_large: "the length of time is more than 9007199254740991 milliseconds",
  rate: "a rate is a count, a slash and a unit, as 5/m",
  zero: "a rate counts at least one",
  too_many: "a rate counts at most 4294967295"
};
var TIME_KINDS = Object.entries(SAYS9);

// packages/ts/units/src/decimal.ts
var PLACES_BELOW_A_MILLISECOND = 6;
var NUMBER = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/u;
var LONGEST = (1n << 64n) * 1000000000n - 1n;
var PLACES_OF_LONGEST = 28;
function readDecimalDuration(number3, unit) {
  const parts2 = NUMBER.exec(number3);
  if (parts2 === null) {
    return void 0;
  }
  const whole7 = String(parts2[2]);
  const written6 = whole7 + (parts2[3] ?? "");
  const first2 = written6.search(/[^0]/u);
  if (first2 < 0) {
    return 0n;
  }
  if (parts2[1] === "-") {
    return void 0;
  }
  const lead2 = Number(parts2[4] ?? "") + whole7.length - first2 - 1 + PLACES_BELOW_A_MILLISECOND;
  if (lead2 > PLACES_OF_LONGEST) {
    return void 0;
  }
  const digits = written6.slice(first2);
  const nanos = times(digits, lead2 - digits.length + 1, millisecondsOf(unit));
  return nanos <= LONGEST ? nanos : void 0;
}
function times(digits, shift, factor) {
  const above = [];
  let below = false;
  let carry = 0;
  for (let at3 = digits.length - 1, place2 = shift; at3 >= 0 || carry > 0; at3 -= 1, place2 += 1) {
    const value = (at3 >= 0 ? Number(digits[at3]) * factor : 0) + carry;
    const digit2 = value % 10;
    carry = Math.floor(value / 10);
    if (place2 >= 0) {
      above.push(digit2);
    } else if (digit2 !== 0) {
      below = true;
    }
  }
  const zeros = "0".repeat(Math.max(shift, 0));
  const head = above.toReversed().join("") + zeros;
  return BigInt(head) + (below ? 1n : 0n);
}

// packages/ts/http/src/percent.ts
function formFields(written6) {
  const bytes4 = typeof written6 === "string" ? utf8(written6) : written6;
  const fields2 = [];
  for (let at3 = 0; ; ) {
    const ampersand = bytes4.indexOf(38, at3);
    const end2 = ampersand === -1 ? bytes4.length : ampersand;
    const field2 = bytes4.subarray(at3, end2);
    if (field2.length > 0) {
      const equals = field2.indexOf(61);
      fields2.push(
        equals < 0 ? [formDecoded(field2), ""] : [
          formDecoded(field2.subarray(0, equals)),
          formDecoded(field2.subarray(equals + 1))
        ]
      );
    }
    if (end2 === bytes4.length) {
      return fields2;
    }
    at3 = end2 + 1;
  }
}
function formDecoded(part) {
  return lossy(decoded2(part, true).bytes);
}
function decoded2(written6, plus) {
  const bytes4 = new Uint8Array(written6.length);
  let length = 0;
  let broken;
  for (let at3 = 0; at3 < written6.length; at3 += 1) {
    const byte = Number(written6[at3]);
    const high2 = digit(written6[at3 + 1]);
    const low2 = digit(written6[at3 + 2]);
    if (byte === 37 && high2 !== void 0 && low2 !== void 0) {
      bytes4[length] = high2 * 16 + low2;
      at3 += 2;
    } else {
      if (byte === 37) {
        broken ??= at3;
      }
      bytes4[length] = plus && byte === 43 ? 32 : byte;
    }
    length += 1;
  }
  return { bytes: bytes4.subarray(0, length), broken };
}
function digit(byte) {
  if (byte === void 0) {
    return void 0;
  }
  if (byte >= 48 && byte <= 57) {
    return byte - 48;
  }
  const lower2 = byte | 32;
  return lower2 >= 97 && lower2 <= 102 ? lower2 - 87 : void 0;
}

// packages/ts/session/src/site.ts
var SAFE_METHODS = ["GET", "HEAD", "OPTIONS", "TRACE"];
var WRITTEN = /^[\t\x20-\x7e]*$/;
function read(carried3) {
  if (carried3 === void 0 || carried3 === null) {
    return { absent: true };
  }
  const values = typeof carried3 === "string" ? [carried3] : carried3;
  if (values.length === 0) {
    return { absent: true };
  }
  const [one2] = values;
  return values.length === 1 && one2 !== void 0 && WRITTEN.test(one2) ? { absent: false, text: one2 } : { absent: false };
}
var Form = class {
  #expected;
  #presented;
  /**
   * The session's token `expected`, and the one the request carried, where it carried one: plain
   * text as it was read, or a secret, which is taken as it is.
   */
  constructor(expected, presented) {
    this.#expected = expected;
    this.#presented = presented === void 0 || presented === null ? void 0 : new Secret(SecretText.of(presented).expose());
  }
  /**
   * Whether the request carried back its session's token, compared whatever the first difference.
   * An empty token is none: a session kept without one, or with one read back as nothing, is held
   * by no request, rather than by every request that carries an empty field.
   */
  holds() {
    const presented = this.#presented;
    return this.#expected.expose() !== "" && presented !== void 0 && this.#expected.matches(utf8(presented.expose()));
  }
  /** Each token, the one carried back where there is one, to hand the module. @internal */
  tokens() {
    return [this.#expected.expose(), this.#presented?.expose()];
  }
  /** The redaction of each token, and `null` where the request carried none. */
  toJSON() {
    return {
      expected: this.#expected.redacted(),
      presented: this.#presented === void 0 ? null : REDACTED
    };
  }
};
inspectedAs(Form, "Form", (form) => form.toJSON());
var CrossSite = class _CrossSite {
  #origins;
  constructor(origins) {
    this.#origins = origins;
  }
  /**
   * The check for an application whose pages are served from `origins`, each such as
   * `https://notes.example`: a request whose `Origin` is one of them is its own. Refused as
   * `bad_origin` where one is no URL of `https` or `http` with a host.
   */
  static of(origins) {
    const read7 = [...origins].map(
      (origin) => originOf(origin) ?? thrown(new SessionError("bad_origin"))
    );
    return new _CrossSite(read7);
  }
  /** The origins it takes as the application's own, each as an `Origin` names one. */
  origins() {
    return this.#origins;
  }
  /**
   * Where a request of `method` that carries `site` of `Sec-Fetch-Site` and `origin` of `Origin`
   * was sent from, as the browser says: a safe method, compared as written, changes nothing and is
   * `own`; a `Sec-Fetch-Site` of `same-origin` or `none` is `own`; an `Origin` is `own` where it is
   * one of the application's and `elsewhere` where it is not, `null`, twice or not text among
   * them; a `Sec-Fetch-Site` with no `Origin` is `elsewhere`; and a request that says neither is
   * `unsaid`.
   */
  sent(method, site, origin) {
    if (SAFE_METHODS.includes(method)) {
      return "own";
    }
    const fetched = read(site);
    if (fetched.text === "same-origin" || fetched.text === "none") {
      return "own";
    }
    const from = read(origin);
    if (from.text !== void 0 && this.#trusts(from.text)) {
      return "own";
    }
    if (!from.absent || !fetched.absent) {
      return "elsewhere";
    }
    return "unsaid";
  }
  /**
   * Whether a request of `method` that carries `site` and `origin` may change something: where it
   * is the application's own, and where it says neither, where it carries no session, so `form` is
   * none, or carries back its session's token. Refused as `cross_origin` where the browser says
   * another site sent it, and as `form_token` where it says nothing, carries a session, and does
   * not carry back its token.
   */
  check(method, site, origin, form) {
    const asked3 = handed();
    if (asked3 !== void 0) {
      return checked(asked3, this.#origins, method, site, origin, form?.tokens());
    }
    const sent = this.sent(method, site, origin);
    if (sent === "elsewhere") {
      throw new SessionError("cross_origin");
    }
    if (sent === "unsaid" && form !== void 0 && !form.holds()) {
      throw new SessionError("form_token");
    }
    return sent;
  }
  /** Whether `origin`, as a browser's `Origin` writes it, is one of the application's. */
  #trusts(origin) {
    const read7 = originOf(origin);
    return read7 !== void 0 && this.#origins.includes(read7);
  }
};
function thrown(error) {
  throw error;
}

// packages/ts/session/src/id.ts
var ID_BYTES = 32;
var KEY_PREFIX = "sha256:";
var DIGEST_BYTES = 32;
var SessionId = class _SessionId extends Secret {
  constructor(id) {
    super(id);
  }
  /**
   * A new id, its bytes drawn from `random`, the host's own where none is given: one is drawn at
   * every sign-in and at every change of the session's rights, and nothing a browser presents is
   * ever taken as one. Refused as `unrandom` where `random` had no bytes to give.
   */
  static draw(random = HOST_RANDOM) {
    const asked3 = handed();
    if (asked3 !== void 0) {
      return new _SessionId(drawn(asked3, ID_BYTES, random));
    }
    return new _SessionId(drawn64(random));
  }
  /** The key the store keeps the session under. */
  key() {
    return SessionKey.of(this.expose());
  }
};
var FormToken = class _FormToken extends Secret {
  constructor(token2) {
    super(token2);
  }
  /**
   * A new token, its bytes drawn from `random`, the host's own where none is given, at the
   * session's beginning and wherever its id is drawn anew. Refused as `unrandom` where `random`
   * had no bytes to give.
   */
  static draw(random = HOST_RANDOM) {
    return new _FormToken(drawn64(random));
  }
  /**
   * The token a session's record keeps, as the store gave it back. An empty one is none, and no
   * request carries it back.
   */
  static kept(token2) {
    return new _FormToken(token2);
  }
  /** The token, and the one a request carried back, where it carried one, for `CrossSite.check`. */
  form(presented) {
    return new Form(this, presented);
  }
};
function drawn64(random) {
  const bytes4 = new Uint8Array(ID_BYTES);
  try {
    random(bytes4);
  } catch (error) {
    throw new SessionError("unrandom", String(error));
  }
  const written6 = base64url(bytes4);
  bytes4.fill(0);
  return written6;
}
var SessionKey = class _SessionKey {
  #digest;
  constructor(digest) {
    this.#digest = digest;
  }
  /**
   * The key of the id `presented`, as a cookie carried it: the SHA-256 of its UTF-8, whatever it
   * is, so an id the store does not hold is looked up and found missing, and never begun.
   */
  static of(presented) {
    const asked3 = handed();
    if (asked3 !== void 0) {
      return _SessionKey.#written(keyed2(asked3, { presented }));
    }
    return new _SessionKey(sha256(utf8(presented)));
  }
  /** The key `written` names, as `toString` writes one; refused as `bad_key` where it is not so. */
  static read(written6) {
    const asked3 = handed();
    if (asked3 !== void 0) {
      return _SessionKey.#written(keyed2(asked3, { written: written6 }));
    }
    return _SessionKey.#written(written6);
  }
  /** The key `written` names; refused as `bad_key` where it is not so. */
  static #written(written6) {
    const digits = written6.slice(KEY_PREFIX.length);
    const digest = written6.startsWith(KEY_PREFIX) && isLowerHex(digits) ? fromHex(digits) : void 0;
    if (digest?.length !== DIGEST_BYTES) {
      throw new SessionError("bad_key");
    }
    return new _SessionKey(digest);
  }
  /** Its 64 lowercase hex digits, without the prefix. */
  hex() {
    return hex(this.#digest);
  }
  /** Whether the two are the same key, compared in constant time. */
  equals(other) {
    return same2(this.#digest, other.#digest);
  }
  /** `sha256:` and the hex digits. */
  toString() {
    return KEY_PREFIX + this.hex();
  }
  /** As `toString` writes it: a key is no secret. */
  toJSON() {
    return this.toString();
  }
};
inspectedAs(SessionKey, "SessionKey", (key) => ({ key: key.toString() }));

// packages/ts/session/src/limits.ts
var IDLE = 7200;
var ABSOLUTE = 86400;
var TOUCH = 60;
function holds(standing) {
  return standing === "live" || standing === "touch";
}
function whole3(seconds2, what) {
  if (!Number.isSafeInteger(seconds2)) {
    throw new RangeError(`${what} is no whole number of seconds`);
  }
  return seconds2;
}
function kept(created, absolute, now) {
  const left = BigInt(created) + BigInt(absolute) - BigInt(now);
  return Math.max(Number(left), 0);
}
var Limits5 = class _Limits {
  #idle;
  #absolute;
  constructor(idle, absolute) {
    this.#idle = idle;
    this.#absolute = absolute;
  }
  /** Sessions kept {@link IDLE} unused and {@link ABSOLUTE} at most. */
  static of() {
    return new _Limits(IDLE, ABSOLUTE);
  }
  /** The same, a session kept `idle` seconds unused. */
  idle(idle) {
    if (whole3(idle, "an idle time") < 0) {
      throw new RangeError("an idle time is no shorter than none");
    }
    return new _Limits(idle, this.#absolute);
  }
  /** The same, a session kept `absolute` seconds at most from its sign-in. */
  absolute(absolute) {
    if (whole3(absolute, "a lifetime") < 0) {
      throw new RangeError("a lifetime is no shorter than none");
    }
    return new _Limits(this.#idle, absolute);
  }
  /** How long a session is kept unused, in seconds. */
  mostIdle() {
    return this.#idle;
  }
  /** How long a session is kept from its sign-in, in seconds. */
  mostAbsolute() {
    return this.#absolute;
  }
  /**
   * Where a session signed in to at `created` and last written as used at `seen` stands at `now`,
   * each in whole seconds since the Unix epoch: `expired` from its sign-in and its absolute
   * lifetime on, which is asked first, so a session used all along still ends; `idle` from its
   * last use and its idle time on; and live otherwise, `touch` where its last use was written
   * {@link TOUCH} ago or more, or half its idle time where that is less, and is written again now.
   */
  standing(created, seen, now) {
    whole3(created, "a sign-in");
    whole3(seen, "a last use");
    whole3(now, "the time");
    const asked3 = handed();
    if (asked3 !== void 0) {
      return stood(asked3, { ...this.#asked(), created, seen, now }).standing;
    }
    if (BigInt(now) >= BigInt(created) + BigInt(this.#absolute)) {
      return "expired";
    }
    if (BigInt(now) >= BigInt(seen) + BigInt(this.#idle)) {
      return "idle";
    }
    return BigInt(now) - BigInt(seen) >= BigInt(this.#touch()) ? "touch" : "live";
  }
  /**
   * How long a session signed in to at `created` is kept from `now`, each in whole seconds, at
   * most: what its cookie's `Max-Age` says, none where it has expired. An answer past
   * `Number.MAX_SAFE_INTEGER` is the number nearest the exact one, as JSON reads the crate's.
   */
  left(created, now) {
    whole3(created, "a sign-in");
    whole3(now, "the time");
    const asked3 = handed();
    if (asked3 !== void 0) {
      return stood(asked3, { ...this.#asked(), created, seen: created, now }).left;
    }
    return kept(created, this.#absolute, now);
  }
  /** The limits, as the module reads them. */
  #asked() {
    return { idle: this.#idle, absolute: this.#absolute };
  }
  /** How long a session goes unused before its use is written again. */
  #touch() {
    return Math.min(TOUCH, Math.floor(this.#idle / 2));
  }
};

// packages/ts/token/src/index.ts
var src_exports5 = {};
__export(src_exports5, {
  CODE_LABEL: () => CODE_LABEL,
  Claims: () => Claims2,
  Code: () => Code,
  Codes: () => Codes,
  DIGITS: () => DIGITS,
  DRAWN_BYTES: () => DRAWN_BYTES,
  ED25519_BYTES: () => ED25519_BYTES,
  FEWEST_DIGITS: () => FEWEST_DIGITS,
  FEWEST_KEY_BYTES: () => FEWEST_KEY_BYTES,
  HASH_PREFIX: () => HASH_PREFIX,
  HMAC_BYTES: () => HMAC_BYTES,
  Hash: () => Hash,
  KEPT_PREFIX: () => KEPT_PREFIX,
  KINDS: () => KINDS4,
  KeptCode: () => KeptCode,
  Keys: () => Keys,
  LABEL: () => LABEL,
  LEEWAY: () => LEEWAY,
  MOST_DIGITS: () => MOST_DIGITS,
  MOST_DRAWS: () => MOST_DRAWS,
  MOST_LIFE: () => MOST_LIFE,
  MOST_NAME_BYTES: () => MOST_NAME_BYTES,
  MOST_SECOND: () => MOST_SECOND,
  MOST_SUBJECT_BYTES: () => MOST_SUBJECT_BYTES2,
  MOST_TOKEN_BYTES: () => MOST_TOKEN_BYTES,
  ModuleRequired: () => ModuleRequired,
  NONCE_BYTES: () => NONCE_BYTES,
  RANDOM_BYTES: () => RANDOM_BYTES,
  Signing: () => Signing,
  TOKEN_VERSION: () => TOKEN_VERSION,
  TOTP_DIGITS: () => TOTP_DIGITS,
  TOTP_FEWEST_SECRET_BYTES: () => TOTP_FEWEST_SECRET_BYTES,
  TOTP_MOST_DIGITS: () => TOTP_MOST_DIGITS,
  TOTP_MOST_SECRET_BYTES: () => TOTP_MOST_SECRET_BYTES,
  TOTP_MOST_STEP: () => TOTP_MOST_STEP,
  TOTP_SECRET_BYTES: () => TOTP_SECRET_BYTES,
  TOTP_STEP: () => TOTP_STEP,
  TOTP_WINDOW: () => TOTP_WINDOW,
  Token: () => Token,
  TokenError: () => TokenError,
  Totp: () => Totp,
  VERSION: () => VERSION2,
  VERSION_PREFIX: () => VERSION_PREFIX,
  refused: () => refused4,
  requireWasm: () => requireWasm2,
  says: () => says2,
  useWasm: () => useWasm2,
  whyNot: () => whyNot2
});

// packages/ts/token/src/bounds.ts
var VERSION_PREFIX = "llt";
var TOKEN_VERSION = "llt1";
var LABEL = "lunarlight-token\n";
var MOST_TOKEN_BYTES = 512;
var MOST_NAME_BYTES = 64;
var MOST_SUBJECT_BYTES2 = 128;
var NONCE_BYTES = 16;
var HMAC_BYTES = 32;
var ED25519_BYTES = 64;
var MOST_LIFE = 3456e4;
var MOST_SECOND = 99999999999;
var FEWEST_KEY_BYTES = 32;
var LEEWAY = 60;
var RANDOM_BYTES = 32;
var HASH_PREFIX = "sha256:";
var FEWEST_DIGITS = 6;
var MOST_DIGITS = 10;
var TOTP_STEP = 30;
var TOTP_WINDOW = 1;
var TOTP_DIGITS = 6;
var TOTP_MOST_DIGITS = 8;
var TOTP_SECRET_BYTES = 20;
var TOTP_FEWEST_SECRET_BYTES = 16;
var TOTP_MOST_SECRET_BYTES = 64;
var TOTP_MOST_STEP = 9007199254740991;

// packages/ts/crypto-rustcrypto/src/wiping.ts
async function withBytes(bytes4, use) {
  try {
    return await use(bytes4);
  } finally {
    bytes4.fill(0);
  }
}

// packages/ts/crypto-rustcrypto/src/ed25519.ts
var SIGNATURE_LENGTH = 64;
async function ed25519Verifies(key, message3, signature) {
  const material = key.material();
  if (material.kind !== "ed25519" || signature.length !== SIGNATURE_LENGTH || ed25519Weak(material.key) || ed25519Weak(signature.subarray(0, 32))) {
    return false;
  }
  try {
    const imported = await crypto.subtle.importKey("raw", material.key, "Ed25519", false, [
      "verify"
    ]);
    return await crypto.subtle.verify("Ed25519", imported, signature, message3);
  } catch {
    return false;
  }
}
function ed25519Imported(key) {
  const der = key.exposePkcs8();
  let read7;
  try {
    read7 = Ed25519Pkcs8.read(der);
  } catch {
    return void 0;
  } finally {
    der.fill(0);
  }
  const seed = read7.exposeSeed();
  const pkcs8 = joined([ED25519_PKCS8_PREFIX, seed]);
  seed.fill(0);
  return { pkcs8, carried: read7.public() };
}
async function ed25519Signed(key, message3) {
  const imported = ed25519Imported(key);
  if (imported === void 0) {
    return void 0;
  }
  const { pkcs8, carried: carried3 } = imported;
  let signature;
  try {
    const made = await crypto.subtle.importKey("pkcs8", pkcs8, "Ed25519", false, ["sign"]);
    signature = new Uint8Array(await crypto.subtle.sign("Ed25519", made, message3));
  } finally {
    pkcs8.fill(0);
  }
  const holds7 = carried3 === void 0 || await ed25519Verifies(PublicKey.ed25519(carried3), message3, signature);
  return holds7 ? signature : void 0;
}

// packages/ts/crypto-rustcrypto/src/shake.ts
var ROUNDS = 24;
var OFFSETS = Uint8Array.of(
  0,
  1,
  62,
  28,
  27,
  36,
  44,
  6,
  55,
  20,
  3,
  10,
  43,
  25,
  39,
  41,
  45,
  15,
  21,
  8,
  18,
  2,
  61,
  56,
  14
);
var CONSTANTS = (() => {
  let register2 = 1;
  const rounds = Array.from({ length: ROUNDS }, () => {
    const constant = new Uint32Array(2);
    for (let j = 0; j < 7; j++) {
      if ((register2 & 1) === 1) {
        const bit = (1 << j) - 1;
        const word2 = bit >>> 5;
        constant[word2] = word32(constant, word2) ^ 1 << (bit & 31);
      }
      register2 = (register2 << 1 ^ (register2 >>> 7) * 113) & 255;
    }
    return [...constant];
  });
  return Uint32Array.from(rounds.flat());
})();
var ROWS = [0, 5, 10, 15, 20];
function word32(words2, at3) {
  return Number(words2[at3]);
}
function permute(state) {
  const columns = new Uint32Array(10);
  const turned = new Uint32Array(50);
  for (let round2 = 0; round2 < ROUNDS; round2++) {
    theta(state, columns);
    rhoPi(state, turned);
    chi(state, turned);
    state[0] = word32(state, 0) ^ word32(CONSTANTS, 2 * round2);
    state[1] = word32(state, 1) ^ word32(CONSTANTS, 2 * round2 + 1);
  }
}
function theta(state, columns) {
  for (const at3 of columns.keys()) {
    columns[at3] = word32(state, at3) ^ word32(state, at3 + 10) ^ word32(state, at3 + 20) ^ word32(state, at3 + 30) ^ word32(state, at3 + 40);
  }
  for (let x = 0; x < 5; x++) {
    const [before, after2] = [2 * ((x + 4) % 5), 2 * ((x + 1) % 5)];
    const [high2, low2] = turned64(word32(columns, after2 + 1), word32(columns, after2), 1);
    const addedLow = word32(columns, before) ^ low2;
    const addedHigh = word32(columns, before + 1) ^ high2;
    for (const row2 of ROWS) {
      const lane = row2 + x;
      state[2 * lane] = word32(state, 2 * lane) ^ addedLow;
      state[2 * lane + 1] = word32(state, 2 * lane + 1) ^ addedHigh;
    }
  }
}
function rhoPi(state, turned) {
  for (let lane = 0; lane < 25; lane++) {
    const [x, y] = [lane % 5, Math.floor(lane / 5)];
    const offset = Number(OFFSETS[lane]);
    const [high2, low2] = turned64(word32(state, 2 * lane + 1), word32(state, 2 * lane), offset);
    const to = y + 5 * ((2 * x + 3 * y) % 5);
    turned[2 * to] = low2;
    turned[2 * to + 1] = high2;
  }
}
function chi(state, turned) {
  for (const lane of OFFSETS.keys()) {
    const row2 = lane - lane % 5;
    const next = 2 * (row2 + (lane + 1) % 5);
    const nextButOne = 2 * (row2 + (lane + 2) % 5);
    state[2 * lane] = word32(turned, 2 * lane) ^ ~word32(turned, next) & word32(turned, nextButOne);
    state[2 * lane + 1] = word32(turned, 2 * lane + 1) ^ ~word32(turned, next + 1) & word32(turned, nextButOne + 1);
  }
}
var Shake = class {
  /** The 25 lanes, each as its low word and then its high one. */
  #state = new Uint32Array(50);
  /** How many bytes of the state a block is: 168 for SHAKE128, 136 for SHAKE256. */
  #rate;
  /** Where in the block the next byte is absorbed or squeezed. */
  #at = 0;
  #squeezing = false;
  /** A SHAKE of `strength` bits of security: 128 or 256. */
  constructor(strength) {
    this.#rate = 200 - strength / 4;
  }
  /** Adds `bytes` after those before them, and answers this SHAKE for the next. */
  absorb(bytes4) {
    for (const byte of bytes4) {
      this.#add(this.#at, byte);
      this.#at += 1;
      if (this.#at === this.#rate) {
        permute(this.#state);
        this.#at = 0;
      }
    }
    return this;
  }
  /** The next `length` bytes of output. */
  squeeze(length) {
    if (!this.#squeezing) {
      this.#add(this.#at, 31);
      this.#add(this.#rate - 1, 128);
      this.#at = this.#rate;
      this.#squeezing = true;
    }
    const output = new Uint8Array(length);
    for (let at3 = 0; at3 < length; at3++) {
      if (this.#at === this.#rate) {
        permute(this.#state);
        this.#at = 0;
      }
      output[at3] = word32(this.#state, this.#at >>> 2) >>> 8 * (this.#at & 3);
      this.#at += 1;
    }
    return output;
  }
  /** `byte` added to the byte of the state at `at`, a lane's bytes running from its lowest. */
  #add(at3, byte) {
    const word2 = at3 >>> 2;
    this.#state[word2] = word32(this.#state, word2) ^ byte << 8 * (at3 & 3);
  }
};
function shake256(length, ...parts2) {
  const shake = new Shake(256);
  for (const part of parts2) {
    shake.absorb(part);
  }
  return shake.squeeze(length);
}

// packages/ts/crypto-rustcrypto/src/mldsa.ts
var Q = 8380417;
var N = 256;
var DROPPED = 13;
var SEED = 32;
var T1_BYTES = 320;
var SETS = {
  ml_dsa_44: {
    rows: 4,
    columns: 4,
    ones: 39,
    commitment: 32,
    gamma1Bits: 17,
    gamma2: (Q - 1) / 88,
    beta: 78,
    hints: 80
  },
  ml_dsa_65: {
    rows: 6,
    columns: 5,
    ones: 49,
    commitment: 48,
    gamma1Bits: 19,
    gamma2: (Q - 1) / 32,
    beta: 196,
    hints: 55
  },
  ml_dsa_87: {
    rows: 8,
    columns: 7,
    ones: 60,
    commitment: 64,
    gamma1Bits: 19,
    gamma2: (Q - 1) / 32,
    beta: 120,
    hints: 75
  }
};
var ZETAS = (() => {
  let power = 1;
  const powers = Int32Array.from({ length: N }, () => {
    const held3 = power;
    power = power * 1753 % Q;
    return held3;
  });
  return Int32Array.from({ length: N }, (_, m) => {
    const reversed = Number.parseInt(
      Array.from(m.toString(2).padStart(8, "0")).reverse().join(""),
      2
    );
    return at(powers, reversed);
  });
})();
var INVERSE_N = 8347681;
function at(poly, place2) {
  return poly[place2] ?? 0;
}
function mlDsaHolds(kind, key, message3, signature) {
  return mlDsaHoldsIn(kind, key, new Uint8Array(), message3, signature);
}
function mlDsaHoldsIn(kind, key, context, message3, signature) {
  const set = SETS[kind];
  if (set === void 0 || context.length > 255) {
    return false;
  }
  const zBits = set.gamma1Bits + 1;
  const zBytes = set.columns * 32 * zBits;
  const encoded2 = SEED + set.rows * T1_BYTES;
  if (key.length !== encoded2 || signature.length !== set.commitment + zBytes + set.hints + set.rows) {
    return false;
  }
  const commitment = signature.subarray(0, set.commitment);
  const hints = hintsOf(signature.subarray(set.commitment + zBytes), set.rows, set.hints);
  const response = [];
  for (let column = 0; column < set.columns; column++) {
    const written6 = unpacked(signature, set.commitment + column * 32 * zBits, zBits);
    const z = responseOf(written6, set.gamma1Bits, set.beta);
    if (z === void 0) {
      return false;
    }
    response.push(ntt(z));
  }
  if (hints === void 0) {
    return false;
  }
  const tr = shake256(64, key.subarray(0, encoded2));
  const prefix = Uint8Array.of(0, context.length);
  const mu = shake256(64, tr, prefix, context, message3);
  const challenge = ntt(ball(commitment, set.ones));
  const seed = key.subarray(0, SEED);
  const w1Bits = set.gamma2 === (Q - 1) / 88 ? 6 : 4;
  const w1 = new Uint8Array(set.rows * N * w1Bits / 8);
  hints.forEach((hinted, row2) => {
    let sum = new Int32Array(N);
    response.forEach((z, column) => {
      const entry = uniform(seed, column, row2);
      sum = sum.map((value, i) => (value + product2(at(entry, i), at(z, i))) % Q);
    });
    const t1 = unpacked(key, SEED + row2 * T1_BYTES, 10).map((value) => (value << DROPPED) % Q);
    const shifted = ntt(t1);
    sum = sum.map((value, i) => (value - product2(at(challenge, i), at(shifted, i)) + Q) % Q);
    const approximate = inverseNtt(sum);
    const high2 = approximate.map((r, i) => highBits(r, hinted.has(i), set.gamma2));
    packInto(w1, row2 * (N * w1Bits / 8), high2, w1Bits);
  });
  const again = shake256(set.commitment, mu, w1);
  return again.every((byte, i) => byte === at(commitment, i));
}
function product2(a, b) {
  return a * b % Q;
}
function unpacked(bytes4, from, bits2) {
  const mask = (1 << bits2) - 1;
  return Int32Array.from({ length: N }, (_, i) => {
    const start = i * bits2;
    const first2 = from + (start >>> 3);
    const window = at(bytes4, first2) | at(bytes4, first2 + 1) << 8 | at(bytes4, first2 + 2) << 16;
    return window >>> (start & 7) & mask;
  });
}
function packInto(bytes4, from, coefficients, bits2) {
  let [held3, count2, next] = [0, 0, from];
  for (const coefficient of coefficients) {
    held3 |= coefficient << count2;
    count2 += bits2;
    while (count2 >= 8) {
      bytes4[next] = held3;
      next += 1;
      held3 >>>= 8;
      count2 -= 8;
    }
  }
}
function responseOf(written6, gamma1Bits, beta) {
  const gamma1 = 1 << gamma1Bits;
  const z = written6.map((value) => gamma1 - value);
  if (z.some((coefficient) => Math.abs(coefficient) >= gamma1 - beta)) {
    return void 0;
  }
  return z.map((coefficient) => (coefficient + Q) % Q);
}
function hintsOf(written6, rows, most) {
  const read7 = [];
  let index = 0;
  for (let row2 = 0; row2 < rows; row2++) {
    const end2 = at(written6, most + row2);
    if (end2 < index || end2 > most) {
      return void 0;
    }
    const places = /* @__PURE__ */ new Set();
    for (const first2 = index; index < end2; index++) {
      if (index > first2 && at(written6, index - 1) >= at(written6, index)) {
        return void 0;
      }
      places.add(at(written6, index));
    }
    read7.push(places);
  }
  return written6.subarray(index, most).every((byte) => byte === 0) ? read7 : void 0;
}
function ball(commitment, ones) {
  const shake = new Shake(256).absorb(commitment);
  const signs3 = shake.squeeze(8);
  const challenge = new Int32Array(N);
  Array.from({ length: ones }, (_, sign5) => N - ones + sign5).forEach((i, sign5) => {
    let j = N;
    while (j > i) {
      j = at(shake.squeeze(1), 0);
    }
    challenge[i] = at(challenge, j);
    challenge[j] = (at(signs3, sign5 >>> 3) >>> (sign5 & 7) & 1) === 1 ? Q - 1 : 1;
  });
  return challenge;
}
function uniform(seed, column, row2) {
  const shake = new Shake(128).absorb(seed).absorb(Uint8Array.of(column, row2));
  return Int32Array.from({ length: N }, () => {
    for (; ; ) {
      const three = shake.squeeze(3);
      const drawn6 = fromThreeBytes(at(three, 0), at(three, 1), at(three, 2));
      if (drawn6 !== void 0) {
        return drawn6;
      }
    }
  });
}
function fromThreeBytes(first2, second2, third) {
  const drawn6 = first2 | second2 << 8 | (third & 127) << 16;
  return drawn6 < Q ? drawn6 : void 0;
}
function ntt(poly) {
  const w = Int32Array.from(poly);
  let m = 0;
  for (let length = 128; length >= 1; length >>>= 1) {
    for (let start = 0; start < N; start += 2 * length) {
      m += 1;
      const zeta = at(ZETAS, m);
      for (let j = start; j < start + length; j++) {
        const t = product2(zeta, at(w, j + length));
        w[j + length] = (at(w, j) - t + Q) % Q;
        w[j] = (at(w, j) + t) % Q;
      }
    }
  }
  return w;
}
function inverseNtt(poly) {
  const w = Int32Array.from(poly);
  let m = N;
  for (const length of [1, 2, 4, 8, 16, 32, 64, 128]) {
    for (let start = 0; start < N; start += 2 * length) {
      m -= 1;
      const zeta = Q - at(ZETAS, m);
      for (let j = start; j < start + length; j++) {
        const t = at(w, j);
        w[j] = (t + at(w, j + length)) % Q;
        w[j + length] = product2(zeta, (t - at(w, j + length) + Q) % Q);
      }
    }
  }
  return w.map((coefficient) => product2(coefficient, INVERSE_N));
}
function highBits(r, hint, gamma2) {
  const steps = (Q - 1) / (2 * gamma2);
  let low2 = r % (2 * gamma2);
  if (low2 > gamma2) {
    low2 -= 2 * gamma2;
  }
  const high2 = r - low2 === Q - 1 ? 0 : (r - low2) / (2 * gamma2);
  if (!hint) {
    return high2;
  }
  return low2 > 0 ? (high2 + 1) % steps : (high2 - 1 + steps) % steps;
}

// packages/ts/crypto-rustcrypto/src/signing.ts
async function mac(hash, key, message3) {
  return new Uint8Array(await crypto.subtle.sign("HMAC", await hmacKey(hash, key), message3));
}
async function macHolds(hash, key, message3, signature) {
  return crypto.subtle.verify("HMAC", await hmacKey(hash, key), signature, message3);
}
async function hmac(key, hash, message3) {
  return withBytes(key.exposeBytes(), (bytes4) => mac(named2(hash), bytes4, message3));
}
async function hmacHolds(key, hash, message3, tag2) {
  return withBytes(key.exposeBytes(), (bytes4) => macHolds(named2(hash), bytes4, message3, tag2));
}
function named2(hash) {
  const found = digestHashNamed(hash);
  if (found === void 0) {
    throw new TypeError(`no hash is named ${JSON.stringify(hash)}`);
  }
  return found;
}
async function sign2(algorithm, key, message3) {
  const name3 = key.name();
  if (!fits(algorithm, kindOf2(key))) {
    throw new CryptoError("wrong_key", name3, algorithm);
  }
  if (!signs(algorithm)) {
    throw new CryptoError("unsupported", void 0, algorithm);
  }
  const signature = await signedWith(algorithm, key, message3).catch(() => void 0);
  return signature ?? reject(new CryptoError("refused", name3));
}
async function signedWith(algorithm, key, message3) {
  if (key instanceof SharedKey) {
    return withBytes(key.exposeBytes(), (secret) => mac(hashOf(algorithm), secret, message3));
  }
  return algorithm === "Ed25519" ? ed25519Signed(key, message3) : signedBy2(algorithm, key, message3);
}
async function verify(algorithm, key, message3, signature, fewestRsaBits = FEWEST_RSA_BITS) {
  if (!fits(algorithm, kindOf2(key))) {
    throw new CryptoError(
      "wrong_key",
      key instanceof SharedKey ? key.name() : void 0,
      algorithm
    );
  }
  if (key instanceof SharedKey) {
    return withBytes(
      key.exposeBytes(),
      (secret) => macHolds(hashOf(algorithm), secret, message3, signature)
    );
  }
  if (algorithm === "Ed25519") {
    return ed25519Verifies(key, message3, signature);
  }
  const material = key.material();
  if (material.kind === "ml_dsa") {
    return mlDsaHolds(material.parameters, material.key, message3, signature);
  }
  if (!key.takesFrom(fewestRsaBits)) {
    throw new CryptoError("refused");
  }
  return holds2(schemeOf(algorithm), key, message3, signature);
}
async function publicOf(key) {
  const kind = key.kind();
  const refused6 = new CryptoError("refused", key.name());
  const ed255193 = kind === "ed25519" ? ed25519Imported(key) ?? reject(refused6) : void 0;
  let half;
  try {
    const imported = await withBytes(
      ed255193?.pkcs8 ?? key.exposePkcs8(),
      (pkcs8) => crypto.subtle.importKey("pkcs8", pkcs8, importedAs(kind), true, ["sign"])
    );
    const jwk = await crypto.subtle.exportKey("jwk", imported);
    const number3 = (member2) => fromLenientBase64(String(jwk[member2]).replaceAll("-", "+").replaceAll("_", "/"));
    const curve = curveOf(kind);
    if (kind === "rsa") {
      half = PublicKey.rsa(number3("n"), number3("e"));
    } else if (curve === void 0) {
      half = PublicKey.ed25519(number3("x"));
      const carried3 = ed255193?.carried;
      if (carried3 !== void 0 && !half.equals(PublicKey.ed25519(carried3))) {
        return reject(refused6);
      }
    } else {
      half = PublicKey.ec(curve, Uint8Array.from([4, ...number3("x"), ...number3("y")]));
    }
  } catch (error) {
    const unsupported2 = error instanceof DOMException && error.name === "NotSupportedError";
    throw unsupported2 ? new CryptoError("unsupported_key", key.name(), void 0, kind) : refused6;
  }
  return half.takes() ? half : reject(refused6);
}
async function signedBy2(algorithm, key, message3) {
  const half = await publicOf(key);
  const scheme2 = schemeOf(algorithm);
  const made = await withBytes(
    key.exposePkcs8(),
    (pkcs8) => crypto.subtle.importKey("pkcs8", pkcs8, scheme2[0], false, ["sign"])
  );
  const signature = new Uint8Array(await crypto.subtle.sign(scheme2[1], made, message3));
  return await holds2(scheme2, half, message3, signature) ? signature : void 0;
}
async function holds2(scheme2, key, message3, signature) {
  const curve = curveOf(key.kind());
  if (curve !== void 0 && signature.length !== 2 * curveLength(curve)) {
    return false;
  }
  let imported;
  try {
    imported = await crypto.subtle.importKey("spki", key.toSpki(), scheme2[0], false, [
      "verify"
    ]);
  } catch {
    if (curve === void 0) {
      throw new CryptoError("refused");
    }
    return false;
  }
  if (curve === void 0 && signature.length !== Math.ceil(key.bits() / 8)) {
    return false;
  }
  try {
    return await crypto.subtle.verify(scheme2[1], imported, signature, message3);
  } catch {
    return false;
  }
}
function schemeOf(algorithm) {
  const hash = hashOf(algorithm);
  const curve = curveOf(keyOf(algorithm));
  if (curve !== void 0) {
    return [
      { name: "ECDSA", namedCurve: curve },
      { name: "ECDSA", hash }
    ];
  }
  if (algorithm.startsWith("RsaPss")) {
    return [
      { name: "RSA-PSS", hash },
      { name: "RSA-PSS", saltLength: Number(hash.slice(4)) / 8 }
    ];
  }
  return [{ name: "RSASSA-PKCS1-v1_5", hash }, "RSASSA-PKCS1-v1_5"];
}
function importedAs(kind) {
  const curve = curveOf(kind);
  if (kind === "rsa") {
    return { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" };
  }
  return curve === void 0 ? "Ed25519" : { name: "ECDSA", namedCurve: curve };
}
function kindOf2(key) {
  return key instanceof SharedKey ? "shared" : key.kind();
}
function hmacKey(hash, key) {
  const raw = key.length === 0 ? new Uint8Array(1) : key;
  return crypto.subtle.importKey("raw", raw, { name: "HMAC", hash }, false, ["sign", "verify"]);
}
function reject(error) {
  throw error;
}

// packages/ts/token/src/error.ts
var SAYS10 = {
  malformed: "the token is not written as a token is",
  unknown_version: "the token is of a version this does not read",
  unknown_key: "the token names a key that is not held",
  bad_signature: "the token's signature does not hold",
  wrong_purpose: "the token was made for another purpose",
  not_yet_valid: "the token is not valid yet",
  expired: "the token has expired",
  already_used: "the token was used before",
  bad_key_id: `a key id is not 1 to ${MOST_NAME_BYTES} ASCII letters, digits, \`-\` and \`_\`, or names two keys`,
  weak_key: `a shared key is shorter than the ${FEWEST_KEY_BYTES} bytes a token is signed with`,
  wrong_key: "the key is not an Ed25519 key",
  bad_purpose: `the purpose is not 1 to ${MOST_NAME_BYTES} ASCII letters, digits, \`-\` and \`_\``,
  bad_lasts: `a token lasts from a second to ${MOST_LIFE} seconds`,
  bad_subject: `the subject is empty, or longer than ${MOST_SUBJECT_BYTES2} bytes`,
  bad_time: "the clock reads a time no token is written at",
  bad_hash: "a kept hash is not `sha256:` and 64 lowercase hex digits",
  bad_digits: `a code has ${FEWEST_DIGITS} to ${MOST_DIGITS} digits, and a TOTP code ${TOTP_DIGITS} to ${TOTP_MOST_DIGITS}`,
  bad_code: "the code is not as many ASCII digits as the codes have",
  bad_kept: "a kept code is not `hmac-sha256:` and 64 lowercase hex digits",
  bad_secret: `a TOTP secret is not base32 of ${TOTP_FEWEST_SECRET_BYTES} to ${TOTP_MOST_SECRET_BYTES} bytes`,
  bad_step: `a TOTP step is not a whole number from 0 to ${TOTP_MOST_STEP}`,
  crypto: "the key could not sign or check the token",
  unrandom: "no random bytes could be drawn"
};
var KINDS4 = Object.keys(SAYS10);
var REFUSALS = new Set(KINDS4.slice(0, 8));
var REFUSED2 = "Whoever presented it is not let in, and nothing it opens was done.";
var ASK_AGAIN = "Ask for a new link or token, and use it before it expires.";
var UNMADE2 = "No token was made or read.";
function explained2(kind) {
  switch (kind) {
    case "malformed":
    case "unknown_version":
    case "unknown_key":
    case "bad_signature":
      return [
        "The token is not one this application made.",
        REFUSED2,
        "Use the link or the token as it was sent, whole; a link made under a key since retired opens nothing."
      ];
    case "wrong_purpose":
      return [
        "The token was made for something else.",
        REFUSED2,
        "Use the link that was sent for this."
      ];
    case "not_yet_valid":
      return [
        "The token is not valid yet.",
        REFUSED2,
        "Check that the clocks of the host that made it and of this one are set."
      ];
    case "expired":
      return ["The token has expired.", REFUSED2, ASK_AGAIN];
    case "already_used":
      return ["The token was used before, and is used once.", REFUSED2, ASK_AGAIN];
    case "bad_key_id":
    case "weak_key":
    case "wrong_key":
      return [
        "A key is not one tokens are signed or read with.",
        UNMADE2,
        "Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes or more, or an Ed25519 key."
      ];
    case "bad_purpose":
    case "bad_lasts":
    case "bad_subject":
      return [
        "What a token was asked to carry is outside what a token carries.",
        UNMADE2,
        "Name the purpose by 1 to 64 letters, digits, `-` and `_`, let it last from a second to 400 days, and keep a subject from 1 to 128 bytes."
      ];
    case "bad_time":
      return [
        "The clock reads a time no token is written at.",
        UNMADE2,
        "Check the host's clock."
      ];
    case "bad_hash":
      return [
        "A kept hash of a token is not written as one.",
        UNMADE2,
        "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256."
      ];
    case "bad_digits":
    case "bad_code":
    case "bad_kept":
      return [
        "A one-time code is not written as one.",
        UNMADE2,
        "Give codes 6 to 10 digits, and TOTP codes 6 to 8, and keep a code as `hmac-sha256:` and the 64 lowercase hex digits its keeping wrote."
      ];
    case "bad_secret":
      return [
        "A TOTP secret is not written as one.",
        UNMADE2,
        "Give the secret as the base32 an authenticator app shows, of 16 to 64 bytes; draw a new one as 20 random bytes."
      ];
    case "bad_step":
      return [
        "A TOTP step is not one a code is worked out at.",
        UNMADE2,
        "Give a step as a whole number from 0 to 2^53 - 1: the step a check answered, kept as it was answered."
      ];
    case "crypto":
      return [
        "The key could not sign or check a token here.",
        UNMADE2,
        "Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take."
      ];
    default:
      return [
        "No random bytes could be drawn.",
        UNMADE2,
        "Check that the host has a source of random bytes; no token is made from a weaker one."
      ];
  }
}
function says2(kind) {
  return SAYS10[kind];
}
function refused4(kind) {
  return REFUSALS.has(kind);
}
var TokenError = class extends Error {
  name = "TokenError";
  /** What went wrong, the same in every language. */
  kind;
  /** @internal */
  constructor(kind, cause) {
    super(cause === void 0 ? SAYS10[kind] : `${SAYS10[kind]}: ${cause}`);
    this.kind = kind;
  }
  explain(code) {
    const [what, means, todo] = explained2(this.kind);
    return new Problem(code, what, means, todo, this.message);
  }
};

// packages/ts/token/src/format.ts
var NAME2 = /^[A-Za-z0-9_-]{1,64}$/;
var VERSIONED = new RegExp(`^${VERSION_PREFIX}[0-9]+$`);
var SECOND = /^(?:0|[1-9]\d{0,10})$/;
function read2(token2) {
  if (longerThan(token2, MOST_TOKEN_BYTES)) {
    throw new TokenError("malformed");
  }
  const parts2 = token2.split(".");
  const [version] = parts2;
  if (version !== TOKEN_VERSION) {
    throw new TokenError(VERSIONED.test(version) ? "unknown_version" : "malformed");
  }
  if (!eight(parts2)) {
    throw new TokenError("malformed");
  }
  const [, keyId2, purpose, issuedText, expiresText, nonce2, subjectText, written6] = parts2;
  if (!name2(keyId2) || !name2(purpose)) {
    throw new TokenError("malformed");
  }
  const issued = second(issuedText);
  const expires = second(expiresText);
  if (issued === void 0 || expires === void 0 || expires - issued < 1 || expires - issued > MOST_LIFE || fromBase64url(nonce2)?.length !== NONCE_BYTES) {
    throw new TokenError("malformed");
  }
  const subject = subjectText === "" ? void 0 : subjectOf(subjectText);
  const signature = fromBase64url(written6);
  if (signature === void 0 || signature.length === 0) {
    throw new TokenError("malformed");
  }
  return {
    keyId: keyId2,
    purpose,
    issued,
    expires,
    subject,
    signed: token2.slice(0, token2.lastIndexOf(".")),
    signature
  };
}
function unsigned2(keyId2, purpose, issued, expires, nonce2, subject) {
  const written6 = subject === void 0 ? "" : base64url(utf8(subject));
  return `${TOKEN_VERSION}.${keyId2}.${purpose}.${issued}.${expires}.${base64url(nonce2)}.${written6}`;
}
function signed(unsigned4) {
  return utf8(LABEL + unsigned4);
}
function name2(text2) {
  return NAME2.test(text2);
}
function second(text2) {
  return SECOND.test(text2) ? Number(text2) : void 0;
}
function eight(parts2) {
  return parts2.length === 8;
}
function subjectOf(text2) {
  const bytes4 = fromBase64url(text2);
  const read7 = bytes4 === void 0 || bytes4.length > MOST_SUBJECT_BYTES2 ? void 0 : textOf(bytes4);
  if (read7 === void 0) {
    throw new TokenError("malformed");
  }
  return read7;
}
function at2(second2) {
  return new Date(second2 * 1e3);
}

// packages/ts/token/src/hash.ts
var WRITTEN2 = /^sha256:[0-9a-f]{64}$/;
var Hash = class _Hash {
  #hex;
  constructor(hexDigits) {
    this.#hex = hexDigits;
  }
  /** The hash of `token`, as it is presented. */
  static of(token2) {
    return new _Hash(hex(sha256(utf8(token2))));
  }
  /** The hash a store kept, as `toString` writes it; refused as `bad_hash` where it is not so. */
  static read(written6) {
    if (!WRITTEN2.test(written6)) {
      throw new TokenError("bad_hash");
    }
    return new _Hash(written6.slice(HASH_PREFIX.length));
  }
  /**
   * The first of `hashes` that `token` is the hash of, where one is, each compared in constant
   * time: what a caller that keeps a few hashes of one owner looks a presented token up by.
   */
  static among(hashes, token2) {
    const presented = _Hash.of(token2);
    for (const hash of hashes) {
      if (hash.equals(presented)) {
        return hash;
      }
    }
    return void 0;
  }
  /** The 64 lowercase hex digits, without the prefix. */
  hex() {
    return this.#hex;
  }
  /** Whether this is the hash of `token`, compared in constant time. */
  holds(token2) {
    return this.equals(_Hash.of(token2));
  }
  /** Whether the two are the same hash, compared in constant time. */
  equals(other) {
    return new Secret(this.#hex).sameAs(new Secret(other.#hex));
  }
  /** `sha256:` and the hex digits. */
  toString() {
    return HASH_PREFIX + this.#hex;
  }
  /** As `toString` writes it: a hash is no secret. */
  toJSON() {
    return this.toString();
  }
};
inspectedAs(Hash, "Hash", (hash) => ({ hash: hash.toString() }));

// packages/ts/token/src/wasm.ts
var VERSION2 = "0.0.0";
var taken2 = handoff("token", VERSION2, [
  "tokenMint",
  "tokenRead",
  "tokenRandom",
  "codeMint",
  "codeKept",
  "codeHolds",
  "totpCode",
  "totpCheck"
]);
async function useWasm2(given2, options) {
  if (options?.required === true) {
    await taken2.require(given2);
    return true;
  }
  return taken2.use(given2);
}
async function requireWasm2(given2) {
  await taken2.require(given2);
}
function whyNot2() {
  return taken2.whyNot();
}
function handed2() {
  return taken2.module();
}
function refusal2(kind) {
  return KINDS4.includes(kind) ? new TokenError(kind) : void 0;
}
async function asking2(call) {
  try {
    return JSON.parse(await call());
  } catch (error) {
    throw translated(error, refusal2);
  }
}
function drawn2(random, count2) {
  const bytes4 = new Uint8Array(count2);
  try {
    random(bytes4);
  } catch {
    return new Uint8Array();
  }
  return bytes4;
}
function draws(random) {
  const all2 = new Uint8Array(DRAWN_BYTES * MOST_DRAWS);
  let given2 = 0;
  while (given2 < MOST_DRAWS) {
    const one2 = drawn2(random, DRAWN_BYTES);
    if (one2.length === 0) {
      break;
    }
    all2.set(one2, given2 * DRAWN_BYTES);
    one2.fill(0);
    given2++;
  }
  return all2.slice(0, given2 * DRAWN_BYTES);
}
function sharedJwk(key) {
  const bytes4 = key.exposeBytes();
  const written6 = JSON.stringify({ kty: "oct", k: base64url(bytes4) });
  bytes4.fill(0);
  return written6;
}
function lent(value, secrets) {
  secrets.push(value);
  return { secret: secrets.length - 1 };
}
function millis(clock) {
  const now = clock.now().getTime();
  return Number.isFinite(now) ? now : -1e3;
}
async function minted(asked3, id, key, clock, mint, random = HOST_RANDOM) {
  const secrets = [];
  const lasts = Math.floor(mint.lasts);
  const request = {
    signing: key instanceof SharedKey ? { id, jwk: lent(sharedJwk(key), secrets) } : { id, pem: lent(key.toPem().expose(), secrets) },
    purpose: mint.purpose,
    // A number no token lasts is refused as one that lasts none.
    lasts: Number.isSafeInteger(lasts) ? Math.max(lasts, 0) : 0,
    subject: mint.subject,
    now: millis(clock)
  };
  const nonce2 = drawn2(random, NONCE_BYTES);
  const answer = await asking2(
    () => asked3.tokenMint(JSON.stringify(request), nonce2, secrets)
  );
  return {
    token: new Token(String(answer["token"])),
    hash: Hash.read(String(answer["hash"])),
    issued: at2(Number(answer["issued"])),
    expires: at2(Number(answer["expires"]))
  };
}
function read3(asked3, keys, clock, presented, purpose, leeway) {
  const secrets = [];
  const request = {
    keys: keys.map(([id, key]) => ({
      id,
      // An Ed25519 key, the only public key a token is read under, always writes its JWK.
      jwk: lent(key instanceof SharedKey ? sharedJwk(key) : String(key.toJwk()), secrets)
    })),
    purpose,
    leeway,
    now: millis(clock),
    token: lent(presented, secrets)
  };
  return asking2(() => asked3.tokenRead(JSON.stringify(request), secrets));
}
function randomToken(asked3, random = HOST_RANDOM) {
  const bytes4 = drawn2(random, RANDOM_BYTES);
  const written6 = through(() => asked3.tokenRandom(bytes4), refusal2);
  bytes4.fill(0);
  return new Token(String(JSON.parse(written6)["token"]));
}
function coding(key, digits, purpose, subject, secrets) {
  return { key: lent(sharedJwk(key), secrets), digits, purpose, subject };
}
async function codeMinted(asked3, key, digits, purpose, subject, random = HOST_RANDOM) {
  const secrets = [];
  const request = coding(key, digits, purpose, subject, secrets);
  const bytes4 = draws(random);
  try {
    return await asking2(() => asked3.codeMint(JSON.stringify(request), bytes4, secrets));
  } finally {
    bytes4.fill(0);
  }
}
function codeKept(asked3, key, digits, purpose, subject, code) {
  const secrets = [];
  const request = {
    ...coding(key, digits, purpose, subject, secrets),
    code: lent(code, secrets)
  };
  return asking2(() => asked3.codeKept(JSON.stringify(request), secrets));
}
function codeHolds(asked3, key, digits, kept5, purpose, subject, presented) {
  const secrets = [];
  const request = {
    ...coding(key, digits, purpose, subject, secrets),
    kept: kept5,
    presented: lent(presented, secrets)
  };
  return asking2(() => asked3.codeHolds(JSON.stringify(request), secrets));
}
function totping(secret, digits, secrets) {
  return { secret: lent(secret.expose(), secrets), digits };
}
function totpCoded(asked3, secret, digits, step2) {
  const secrets = [];
  const request = { ...totping(secret, digits, secrets), step: step2 };
  return asking2(() => asked3.totpCode(JSON.stringify(request), secrets));
}
async function totpChecked(asked3, secret, digits, clock, presented, after2) {
  const secrets = [];
  const request = {
    ...totping(secret, digits, secrets),
    now: millis(clock),
    presented: lent(presented, secrets),
    after: after2
  };
  const held3 = await asking2(
    () => asked3.totpCheck(JSON.stringify(request), secrets)
  );
  return held3 ?? void 0;
}

// packages/ts/token/src/token.ts
function drawn3(random, count2) {
  const bytes4 = new Uint8Array(count2);
  try {
    (random ?? HOST_RANDOM)(bytes4);
  } catch (error) {
    throw new TokenError("unrandom", String(error));
  }
  return bytes4;
}
var Token = class _Token {
  #secret;
  /** @internal */
  constructor(token2) {
    this.#secret = new Secret(token2);
  }
  /**
   * A token of `RANDOM_BYTES` drawn from `random`, the host's own where none is given, and nothing
   * else, in base64url: one that carries no claim, for a caller that keeps its `Hash` and finds
   * what it opens by that, such as an API token. Refused as `unrandom` where `random` had no
   * bytes to give.
   */
  static random(random) {
    const asked3 = handed2();
    if (asked3 !== void 0) {
      return randomToken(asked3, random);
    }
    const bytes4 = drawn3(random, RANDOM_BYTES);
    const token2 = new _Token(base64url(bytes4));
    bytes4.fill(0);
    return token2;
  }
  /** The token, to write into the link or the cookie it is sent in. */
  expose() {
    return this.#secret.expose();
  }
  /** The hash its owner keeps in its place. */
  hash() {
    return Hash.of(this.#secret.expose());
  }
  /** The redaction. */
  redacted() {
    return this.#secret.redacted();
  }
  /** The redaction. */
  toString() {
    return this.redacted();
  }
  /** The redaction. */
  toJSON() {
    return this.redacted();
  }
};
inspectedAsRedacted(Token);

// packages/ts/token/src/signing.ts
function keyId(id) {
  if (!name2(id)) {
    throw new TokenError("bad_key_id");
  }
  return id;
}
function strong(key) {
  const bytes4 = key.exposeBytes();
  const long = bytes4.length >= FEWEST_KEY_BYTES;
  bytes4.fill(0);
  if (!long) {
    throw new TokenError("weak_key");
  }
  return key;
}
var Signing = class _Signing {
  #id;
  #key;
  constructor(id, key) {
    this.#id = id;
    this.#key = key;
  }
  /**
   * The shared key `key`, by `id`, that signs with HMAC-SHA-256; refused as `bad_key_id` where
   * `id` is no key id, and as `weak_key` where `key` is shorter than `FEWEST_KEY_BYTES`.
   */
  static hmac(id, key) {
    return new _Signing(keyId(id), strong(key));
  }
  /**
   * The private key `key`, by `id`, that signs with Ed25519; refused as `bad_key_id` where `id` is
   * no key id, and as `wrong_key` where `key` is not an Ed25519 key.
   */
  static ed25519(id, key) {
    const checked3 = keyId(id);
    if (key.kind() !== "ed25519") {
      throw new TokenError("wrong_key");
    }
    return new _Signing(checked3, key);
  }
  /** The id written into every token it signs. */
  id() {
    return this.#id;
  }
  /** The algorithm its key signs with. */
  algorithm() {
    return this.#key instanceof SharedKey ? "HmacSha256" : "Ed25519";
  }
  /**
   * A token as `mint` asks, signed with this key, issued at the second `clock` reads, with its
   * nonce drawn from `random`, the host's own where none is given.
   *
   * It is refused, in the order they are asked, as `bad_purpose`, `bad_lasts` and `bad_subject`
   * where `mint` is outside what a token carries, `bad_time` where the clock reads before 1970 or
   * so late that the token would expire past `MOST_SECOND`, `unrandom` where `random` had no
   * bytes to give, and `crypto` where the key could not sign.
   */
  async mint(clock, mint, random) {
    const asked3 = handed2();
    if (asked3 !== void 0) {
      return minted(asked3, this.#id, this.#key, clock, mint, random);
    }
    const { purpose, subject } = mint;
    const lasts = Math.floor(mint.lasts);
    if (!name2(purpose)) {
      throw new TokenError("bad_purpose");
    }
    if (!(lasts >= 1 && lasts <= MOST_LIFE)) {
      throw new TokenError("bad_lasts");
    }
    if (subject !== void 0 && (subject === "" || longerThan(subject, MOST_SUBJECT_BYTES2) || wellFormed(subject) !== subject)) {
      throw new TokenError("bad_subject");
    }
    const issued = secondInDate(clock.now());
    if (!(issued >= 0 && issued <= MOST_SECOND - lasts)) {
      throw new TokenError("bad_time");
    }
    const expires = issued + lasts;
    const nonce2 = drawn3(random, NONCE_BYTES);
    const written6 = unsigned2(this.#id, purpose, issued, expires, nonce2, subject);
    let signature;
    try {
      signature = await sign2(this.algorithm(), this.#key, signed(written6));
    } catch (error) {
      throw new TokenError("crypto", String(error));
    }
    const token2 = new Token(`${written6}.${base64url(signature)}`);
    return { token: token2, hash: token2.hash(), issued: at2(issued), expires: at2(expires) };
  }
  /** Its id and its algorithm, never its key. */
  toJSON() {
    return { id: this.#id, algorithm: this.algorithm() };
  }
};

// packages/ts/token/src/code.ts
var CODE_LABEL = "lunarlight-token-code\n";
var DIGITS = 6;
var KEPT_PREFIX = "hmac-sha256:";
var DRAWN_BYTES = 8;
var MOST_DRAWS = 4;
var DRAWABLE = 2n ** 64n;
var TAG_BYTES = 32;
var Code = class {
  #secret;
  /** @internal */
  constructor(code) {
    this.#secret = new Secret(code);
  }
  /** The code's digits, to write into the mail it is sent in. */
  expose() {
    return this.#secret.expose();
  }
  /** The redaction. */
  redacted() {
    return this.#secret.redacted();
  }
  /** The redaction. */
  toString() {
    return this.redacted();
  }
  /** The redaction. */
  toJSON() {
    return this.redacted();
  }
};
inspectedAsRedacted(Code);
var tagOf;
var KeptCode = class _KeptCode {
  /** The HMAC's 32 bytes, decoded once where it is made or read. */
  #tag;
  static {
    tagOf = (kept5) => kept5.#tag;
  }
  /** @internal */
  constructor(tag2) {
    this.#tag = tag2;
  }
  /**
   * The kept code `written` names, as `toString` writes one; refused as `bad_kept` where it is
   * not `hmac-sha256:` and 64 lowercase hex digits.
   */
  static read(written6) {
    const digits = written6.slice(KEPT_PREFIX.length);
    const tag2 = written6.startsWith(KEPT_PREFIX) && isLowerHex(digits) ? fromHex(digits) : void 0;
    if (tag2?.length !== TAG_BYTES) {
      throw new TokenError("bad_kept");
    }
    return new _KeptCode(tag2);
  }
  /** Whether the two are the same kept code, compared in constant time. */
  equals(other) {
    return same2(this.#tag, other.#tag);
  }
  /** `hmac-sha256:` and the hex digits. */
  toString() {
    return KEPT_PREFIX + hex(this.#tag);
  }
  /** As `toString` writes it. */
  toJSON() {
    return this.toString();
  }
};
inspectedAs(KeptCode, "KeptCode", (kept5) => ({ kept: kept5.toString() }));
var Codes = class _Codes {
  #key;
  #digits;
  constructor(key, digits) {
    this.#key = key;
    this.#digits = digits;
  }
  /** Codes of `DIGITS` digits under `key`; refused as `weak_key` where it is too short. */
  static of(key) {
    return new _Codes(strong(key), DIGITS);
  }
  /** The same codes, of `digits` digits; refused as `bad_digits` outside 6 to 10. */
  digits(digits) {
    if (!(Number.isInteger(digits) && digits >= FEWEST_DIGITS && digits <= MOST_DIGITS)) {
      throw new TokenError("bad_digits");
    }
    return new _Codes(this.#key, digits);
  }
  /** How many digits a code has. */
  length() {
    return this.#digits;
  }
  /**
   * A code for `purpose` and `subject`, its digits drawn from `random`, the host's own where none
   * is given, and what the application keeps of it.
   *
   * Each draw is `DRAWN_BYTES` bytes read as a big-endian number, and the code its remainder by
   * ten to the power of the digits, with its leading zeros. A draw in the last, shorter run of
   * the remainders is put back, so every code is as likely as any other. Refused as
   * `bad_purpose` and `bad_subject` as `kept` says, and as `unrandom` where `random` had no bytes
   * to give, or gave `MOST_DRAWS` that were put back.
   */
  async mint(purpose, subject, random) {
    const module = handed2();
    if (module !== void 0) {
      const minted2 = await codeMinted(
        module,
        this.#key,
        this.#digits,
        purpose,
        subject,
        random
      );
      return { code: new Code(minted2.code), kept: KeptCode.read(minted2.kept) };
    }
    asked(purpose, subject);
    const code = new Code(this.#drawn(random));
    const kept5 = await this.kept(purpose, subject, code.expose());
    return { code, kept: kept5 };
  }
  /**
   * What is kept of `code` for `purpose` and `subject`: the HMAC-SHA-256 under the key of
   * `CODE_LABEL`, the purpose, a line feed, the code, a line feed and the subject's UTF-8.
   * Refused as `bad_purpose` where the purpose is not a name, `bad_subject` where the subject is
   * empty or longer than `MOST_SUBJECT_BYTES`, `bad_code` where `code` is not as many ASCII
   * digits as these codes have, and `crypto` where the HMAC came back of another length than a
   * SHA-256 digest: no tag is made up in its place.
   */
  async kept(purpose, subject, code) {
    const module = handed2();
    if (module !== void 0) {
      return KeptCode.read(
        await codeKept(module, this.#key, this.#digits, purpose, subject, code)
      );
    }
    asked(purpose, subject);
    if (!this.#fits(code)) {
      throw new TokenError("bad_code");
    }
    const tag2 = await hmac(this.#key, "SHA-256", message(purpose, subject, code));
    if (tag2.length !== TAG_BYTES) {
      throw new TokenError("crypto");
    }
    return new KeptCode(tag2);
  }
  /**
   * Whether `presented` is the code `kept` keeps for `purpose` and `subject`, checked by the HMAC
   * itself in constant time, so a fault in working it out holds nothing. A presented code that is not as many ASCII digits as these codes have holds
   * nothing and is no error: it is what a person typed. Refused as `bad_purpose` and
   * `bad_subject` as `kept` says.
   */
  async holds(kept5, purpose, subject, presented) {
    const module = handed2();
    if (module !== void 0) {
      const written6 = kept5.toString();
      return codeHolds(module, this.#key, this.#digits, written6, purpose, subject, presented);
    }
    asked(purpose, subject);
    if (!this.#fits(presented)) {
      return false;
    }
    const tag2 = tagOf(kept5);
    return await hmacHolds(this.#key, "SHA-256", message(purpose, subject, presented), tag2);
  }
  /** How many digits, never the key. */
  toJSON() {
    return { digits: this.#digits };
  }
  #fits(code) {
    return code.length === this.#digits && /^\d*$/.test(code);
  }
  #drawn(random) {
    const codes = 10n ** BigInt(this.#digits);
    const whole7 = DRAWABLE - DRAWABLE % codes;
    for (let draw2 = 0; draw2 < MOST_DRAWS; draw2++) {
      const bytes4 = drawn3(random, DRAWN_BYTES);
      const number3 = new DataView(bytes4.buffer).getBigUint64(0);
      bytes4.fill(0);
      if (number3 < whole7) {
        return (number3 % codes).toString().padStart(this.#digits, "0");
      }
    }
    throw new TokenError("unrandom");
  }
};
inspectedAs(Codes, "Codes", (codes) => codes.toJSON());
function message(purpose, subject, code) {
  return utf8(`${CODE_LABEL}${purpose}
${code}
${subject}`);
}
function asked(purpose, subject) {
  if (!name2(purpose)) {
    throw new TokenError("bad_purpose");
  }
  if (subject === "" || longerThan(subject, MOST_SUBJECT_BYTES2) || wellFormed(subject) !== subject) {
    throw new TokenError("bad_subject");
  }
}

// packages/ts/token/src/keys.ts
var Claims2 = class {
  /** The id of the key it was signed under. */
  keyId;
  /** What it is for: the purpose that was expected. */
  purpose;
  /** The second it was issued at. */
  issued;
  /** The second it expires at. */
  expires;
  /** What it is about, in the words of whoever minted it, where they wrote it. */
  subject;
  /** How it is spent, where it is used once. */
  spend;
  /** @internal */
  constructor(keyId2, purpose, issued, expires, subject, spend) {
    this.keyId = keyId2;
    this.purpose = purpose;
    this.issued = issued;
    this.expires = expires;
    this.subject = subject;
    this.spend = spend;
  }
  /** The hash of the token, which its owner kept in its place. */
  hash() {
    return this.spend.hash;
  }
  /**
   * The claims, where the token is used for the first time: `written` is whether the caller's
   * store took `spend.hash` as the first to write it, by one compare-and-set, never a read and
   * then a write, which two requests at once would both pass. Refused as `already_used` where it
   * did not.
   */
  once(written6) {
    if (!written6) {
      throw new TokenError("already_used");
    }
    return this;
  }
};
var Keys = class _Keys {
  #keys;
  constructor(keys) {
    this.#keys = keys;
  }
  /** No keys yet: every token is refused as `unknown_key` until one is added. */
  static none() {
    return new _Keys([]);
  }
  /**
   * These keys and the shared key `key`, by `id`, that reads HMAC-SHA-256; refused as
   * `bad_key_id` where `id` is no key id or names a key already here, and as `weak_key` where
   * `key` is shorter than `FEWEST_KEY_BYTES`.
   */
  hmac(id, key) {
    return this.#with(this.#fresh(id), strong(key));
  }
  /**
   * These keys and the public key `key`, by `id`, that reads Ed25519; refused as `bad_key_id`
   * where `id` is no key id or names a key already here, and as `wrong_key` where `key` is not an
   * Ed25519 key.
   */
  ed25519(id, key) {
    const fresh = this.#fresh(id);
    if (key.kind() !== "ed25519") {
      throw new TokenError("wrong_key");
    }
    return this.#with(fresh, key);
  }
  /** The ids of the keys, in the order they were added. */
  ids() {
    return this.#keys.map(([id]) => id);
  }
  /** How many keys there are. */
  get size() {
    return this.#keys.length;
  }
  /**
   * The claims of `presented`, where it is a token for what `expect` says, signed under one of
   * these keys, at the time `clock` reads.
   *
   * It is read in this order, and refused at the first step it fails: the purpose expected
   * (`bad_purpose`), the form (`malformed`), the version (`unknown_version`), the key id
   * (`unknown_key`), the signature (`bad_signature`), the purpose (`wrong_purpose`) and the times
   * (`not_yet_valid`, `expired`). Nothing a token claims is believed before its signature holds.
   */
  async read(clock, presented, expect) {
    const asked3 = handed2();
    if (asked3 !== void 0) {
      const leeway2 = leewayOf(expect.leeway ?? LEEWAY);
      const said = await read3(
        asked3,
        this.#keys,
        clock,
        presented,
        expect.purpose,
        leeway2
      );
      return new Claims2(
        said.key_id,
        said.purpose,
        at2(said.issued),
        at2(said.expires),
        said.subject ?? void 0,
        { hash: Hash.read(said.hash), until: at2(said.until) }
      );
    }
    if (!name2(expect.purpose)) {
      throw new TokenError("bad_purpose");
    }
    const parts2 = read2(presented);
    const key = this.#key(parts2.keyId);
    if (key === void 0) {
      throw new TokenError("unknown_key");
    }
    if (!await holds3(key, signed(parts2.signed), parts2.signature)) {
      throw new TokenError("bad_signature");
    }
    if (parts2.purpose !== expect.purpose) {
      throw new TokenError("wrong_purpose");
    }
    const now = secondInDate(clock.now());
    const leeway = leewayOf(expect.leeway ?? LEEWAY);
    if (now + leeway < parts2.issued) {
      throw new TokenError("not_yet_valid");
    }
    const until = parts2.expires + leeway;
    if (!(now < until)) {
      throw new TokenError("expired");
    }
    return new Claims2(
      parts2.keyId,
      parts2.purpose,
      at2(parts2.issued),
      at2(parts2.expires),
      parts2.subject,
      {
        hash: Hash.of(presented),
        until: at2(until)
      }
    );
  }
  /** Each id and the algorithm its key reads, never a key. */
  toJSON() {
    return Object.fromEntries(
      this.#keys.map(([id, key]) => [
        id,
        key instanceof SharedKey ? "HmacSha256" : "Ed25519"
      ])
    );
  }
  #key(id) {
    return this.#keys.find(([held3]) => held3 === id)?.[1];
  }
  #fresh(id) {
    if (this.#key(keyId(id)) !== void 0) {
      throw new TokenError("bad_key_id");
    }
    return id;
  }
  #with(id, key) {
    return new _Keys([...this.#keys, [id, key]]);
  }
};
async function holds3(key, message3, signature) {
  const shared2 = key instanceof SharedKey;
  if (signature.length !== (shared2 ? HMAC_BYTES : ED25519_BYTES)) {
    return false;
  }
  try {
    return await verify(shared2 ? "HmacSha256" : "Ed25519", key, message3, signature);
  } catch (error) {
    throw new TokenError("crypto", String(error));
  }
}
function leewayOf(asked3) {
  return Number.isNaN(asked3) ? 0 : Math.min(Math.max(Math.floor(asked3), 0), MOST_LIFE);
}
inspectedAs(Keys, "Keys", (keys) => keys.toJSON());

// packages/ts/token/src/totp.ts
var ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
var EITHER_CASE = `${ALPHABET}${ALPHABET.toLowerCase()}`;
var Totp = class _Totp {
  #secret;
  #digits;
  constructor(secret, digits) {
    this.#secret = secret;
    this.#digits = digits;
  }
  /**
   * The codes of the bytes `secret` holds, of `TOTP_DIGITS` digits; refused as `bad_secret` where
   * they are fewer than `TOTP_FEWEST_SECRET_BYTES` or more than `TOTP_MOST_SECRET_BYTES`.
   */
  static of(secret) {
    const length = secret.expose().length;
    if (length < TOTP_FEWEST_SECRET_BYTES || length > TOTP_MOST_SECRET_BYTES) {
      throw new TokenError("bad_secret");
    }
    return new _Totp(SharedKey.of(secret), TOTP_DIGITS);
  }
  /**
   * A new secret of `TOTP_SECRET_BYTES` bytes drawn from `random`, the host's own where none is
   * given; refused as `unrandom` where it had none to give.
   */
  static draw(random) {
    return _Totp.of(new SecretBytes(drawn3(random, TOTP_SECRET_BYTES)));
  }
  /**
   * The secret `text` writes in base32 (RFC 4648), as an app's setup shows it or a person types
   * it: letters in either case, spaces anywhere, and `=` only at its end. Refused as `bad_secret`
   * where it is not base32, its last letter carries bits past the last byte, or it is not a
   * secret of 16 to 64 bytes.
   */
  static fromBase32(text2) {
    const bytes4 = unbase32(text2);
    if (bytes4 === void 0) {
      throw new TokenError("bad_secret");
    }
    return _Totp.of(new SecretBytes(bytes4));
  }
  /**
   * The step `at` falls in: its whole seconds since 1970 divided by `TOTP_STEP`. Refused as
   * `bad_time` before 1970, or where `at` is no time.
   */
  static stepOf(at3) {
    const step2 = stepAt(at3.getTime());
    if (step2 === void 0) {
      throw new TokenError("bad_time");
    }
    return step2;
  }
  /** The same secret, its codes of `digits` digits; refused as `bad_digits` outside 6 to 8. */
  digits(digits) {
    if (!(Number.isInteger(digits) && digits >= TOTP_DIGITS && digits <= TOTP_MOST_DIGITS)) {
      throw new TokenError("bad_digits");
    }
    return new _Totp(this.#secret, digits);
  }
  /** How many digits a code has. */
  length() {
    return this.#digits;
  }
  /**
   * The secret in base32, upper case and without padding: what the application shows once, and
   * writes into the `otpauth://` address of a QR code. A `Secret`: it prints as its redaction.
   */
  base32() {
    const bytes4 = this.#secret.exposeBytes();
    try {
      return new Secret(base32(bytes4));
    } finally {
      bytes4.fill(0);
    }
  }
  /**
   * The code of `step`: the HMAC-SHA-1 of the step's eight big-endian bytes under the secret,
   * truncated as RFC 4226 says, written in decimal with its leading zeros. Refused as
   * `bad_step` where `step` is no whole number from 0 to `TOTP_MOST_STEP`.
   */
  async code(step2) {
    stepped(step2);
    const module = handed2();
    if (module !== void 0) {
      return new Code(await totpCoded(module, this.base32(), this.#digits, step2));
    }
    return new Code(await this.#workedOut(step2));
  }
  /**
   * The step `presented` holds at against `clock`: the latest of the step now and the
   * `TOTP_WINDOW` either side whose code it is, past `after`, or nothing.
   *
   * `after` is the last step the caller took for this secret, so a code is taken once: one at or
   * before it holds nothing, though it is the code shown. Each code of the window is compared in
   * constant time. A presented code that is not as many ASCII digits as the codes have holds
   * nothing and is no error: it is what a person typed.
   *
   * An `after` that is no whole number from 0 to `TOTP_MOST_STEP`, `null`, text, a fraction or
   * one below zero among them, is refused as `bad_step` before any code is worked out, here and
   * through the module alike: a step taken is never read as none or as another step, so no code
   * is taken twice.
   */
  async check(clock, presented, after2) {
    if (after2 !== void 0) {
      stepped(after2);
    }
    const module = handed2();
    if (module !== void 0) {
      return totpChecked(module, this.base32(), this.#digits, clock, presented, after2);
    }
    const now = stepAt(clock.now().getTime());
    if (now === void 0) {
      return void 0;
    }
    const typed = utf8(presented);
    let held3;
    for (let step2 = Math.max(0, now - TOTP_WINDOW); step2 <= now + TOTP_WINDOW; step2++) {
      const code = utf8(await this.#workedOut(step2));
      if (same2(code, typed) && (after2 === void 0 || step2 > after2)) {
        held3 = step2;
      }
    }
    return held3;
  }
  /** How many digits, never the secret. */
  toJSON() {
    return { digits: this.#digits };
  }
  async #workedOut(step2) {
    const counter = new Uint8Array(8);
    new DataView(counter.buffer).setBigUint64(0, BigInt(step2));
    const tag2 = await hmac(this.#secret, "SHA-1", counter);
    const read7 = new DataView(tag2.buffer, tag2.byteOffset, tag2.byteLength);
    const offset = read7.getUint8(tag2.byteLength - 1) & 15;
    const number3 = read7.getUint32(offset) & 2147483647;
    tag2.fill(0);
    return String(number3 % 10 ** this.#digits).padStart(this.#digits, "0");
  }
};
inspectedAs(Totp, "Totp", (totp) => totp.toJSON());
function stepped(step2) {
  if (typeof step2 !== "number" || !Number.isSafeInteger(step2) || step2 < 0) {
    throw new TokenError("bad_step");
  }
}
function stepAt(millis3) {
  const seconds2 = Math.trunc(millis3 / 1e3);
  if (!(seconds2 >= 0)) {
    return void 0;
  }
  return Math.floor(seconds2 / TOTP_STEP) + 0;
}
function base32(bytes4) {
  let written6 = "";
  let buffer = 0;
  let bits2 = 0;
  for (const byte of bytes4) {
    buffer = (buffer << 8 | byte) & 65535;
    bits2 += 8;
    while (bits2 > 4) {
      bits2 -= 5;
      written6 += ALPHABET.charAt(buffer >> bits2 & 31);
    }
    buffer &= (1 << bits2) - 1;
  }
  if (bits2 > 0) {
    written6 += ALPHABET.charAt(buffer << 5 - bits2 & 31);
  }
  return written6;
}
function unbase32(text2) {
  const spaced = text2.replaceAll(" ", "");
  let end2 = spaced.length;
  while (spaced.endsWith("=", end2)) {
    end2--;
  }
  const letters = spaced.slice(0, end2);
  const bytes4 = [];
  let buffer = 0;
  let bits2 = 0;
  for (const letter of letters) {
    const value = EITHER_CASE.indexOf(letter) % ALPHABET.length;
    if (value < 0) {
      return void 0;
    }
    buffer = buffer << 5 | value;
    bits2 += 5;
    if (bits2 >= 8) {
      bits2 -= 8;
      bytes4.push(buffer >> bits2 & 255);
      buffer &= (1 << bits2) - 1;
    }
  }
  return bits2 < 5 && buffer === 0 ? Uint8Array.from(bytes4) : void 0;
}

// packages/ts/webauthn/src/index.ts
var src_exports6 = {};
__export(src_exports6, {
  ALGORITHMS: () => ALGORITHMS2,
  ANDROID_ATTESTATION_ROOTS: () => ANDROID_ATTESTATION_ROOTS,
  APP_ATTESTATION_ROOT: () => APP_ATTESTATION_ROOT,
  AndroidAttest: () => AndroidAttest,
  AppAttest: () => AppAttest,
  AppKey: () => AppKey,
  AuthenticationResponse: () => AuthenticationResponse,
  AuthenticatorData: () => AuthenticatorData,
  Begun: () => Begun,
  CHALLENGE_LENGTH: () => CHALLENGE_LENGTH,
  Ceremony: () => Ceremony,
  CredentialRecord: () => CredentialRecord,
  ENVIRONMENTS: () => ENVIRONMENTS,
  FEWEST_CHALLENGE_BYTES: () => FEWEST_CHALLENGE_BYTES,
  FEWEST_LIFETIME: () => FEWEST_LIFETIME,
  KINDS: () => KINDS5,
  LIFETIME: () => LIFETIME2,
  MOST_APP_ID_BYTES: () => MOST_APP_ID_BYTES,
  MOST_CEREMONY_BYTES: () => MOST_CEREMONY_BYTES,
  MOST_CHALLENGE_BYTES: () => MOST_CHALLENGE_BYTES,
  MOST_CLIENT_DATA_BYTES: () => MOST_CLIENT_DATA_BYTES,
  MOST_CONFIGURATION_BYTES: () => MOST_CONFIGURATION_BYTES,
  MOST_EXTENSION_BYTES: () => MOST_EXTENSION_BYTES,
  MOST_ID_BYTES: () => MOST_ID_BYTES,
  MOST_LIFETIME: () => MOST_LIFETIME2,
  MOST_LISTED: () => MOST_LISTED,
  MOST_NAME_BYTES: () => MOST_NAME_BYTES2,
  MOST_RECORD_BYTES: () => MOST_RECORD_BYTES,
  MOST_RESPONSE_BYTES: () => MOST_RESPONSE_BYTES,
  MOST_SKEW: () => MOST_SKEW,
  MOST_STATEMENTS: () => MOST_STATEMENTS,
  MOST_TRANSPORTS: () => MOST_TRANSPORTS,
  MOST_TRANSPORT_CHARS: () => MOST_TRANSPORT_CHARS,
  MOST_USER_BYTES: () => MOST_USER_BYTES,
  ModuleRequired: () => ModuleRequired,
  RegistrationResponse: () => RegistrationResponse,
  RelyingParty: () => RelyingParty,
  SECURITY_LEVELS: () => SECURITY_LEVELS,
  StatusList: () => StatusList,
  VERSION: () => VERSION3,
  WebAuthnError: () => WebAuthnError,
  requireWasm: () => requireWasm3,
  says: () => says3,
  useWasm: () => useWasm3,
  whyNot: () => whyNot3
});

// packages/ts/webauthn/src/error.ts
var SAYS11 = {
  configuration: "the configuration is not a JSON object of the names a configuration has, each of its type",
  rp_id: "the relying party's id is not a domain written in lower case",
  app_id: "the App IDs are none, or one is not a Team ID, a dot and a bundle ID, or is given twice",
  android_apps: "the Android apps are none, or one is not a package name with its signing certificates' SHA-256, or is given twice",
  origins: "the origins are none, or one is not an https origin, http on localhost or an Android app's, or is given twice",
  top_origins: "a top origin is not an https origin or http on localhost, or is given twice",
  algorithms: "the algorithms are none, or one is given twice or is not one a passkey signs with here",
  formats: "the formats are none but compound, or one is given twice or is not an attestation format read here",
  roots: "a root is not a certificate or is given twice, is given for a format not allowed or with no chain, or a format of chains alone has none",
  status_list: "the status list is not an object of entries named by serial numbers, or is given where android-key is not allowed",
  lifetime: "a challenge stands for 30 seconds at the least and 10 minutes at most",
  user: "a name is empty or longer than 1024 bytes, or the user's handle is not 1 to 64 bytes",
  listed: "more than 64 passkeys are listed",
  random: "the host gave no random bytes for the challenge",
  record: "the passkey's stored record cannot be read",
  app_key: "the app's stored key cannot be read",
  response: "the response is not the JSON of a passkey's response to this ceremony",
  ceremony: "the pending ceremony cannot be read, or is of the other ceremony",
  expired: "the challenge was issued longer ago than it stands for, or ahead of the time it is checked at",
  not_allowed: "the passkey is not one this ceremony allowed",
  user_handle: "the user handle is missing, or is not the passkey's user's",
  client_data: "the client data is not a JSON object with each member of its type",
  type: "the client data is of another ceremony",
  challenge: "the client data's challenge is not the ceremony's",
  origin: "the page or the app is not one of the configured origins",
  cross_origin: "the ceremony ran in a frame of another origin",
  top_origin: "the page the frame ran in is not one of the configured top origins",
  attestation_object: "the attestation object is not a CBOR map of fmt, attStmt and authData alone",
  assertion: "the assertion is not a CBOR map of signature and authenticatorData alone",
  authenticator_data: "the authenticator data is not written as its flags say",
  rp_id_hash: "the authenticator data is for another relying party",
  user_present: "the authenticator did not see the user present",
  user_verified: "the authenticator did not verify the user",
  backup_state: "the passkey says it is backed up and cannot be",
  backup_eligible: "the passkey can be backed up where that is refused, or says otherwise of it than it did",
  id: "the passkey's id is longer than 1023 bytes or not the one the response names",
  algorithm: "the passkey's algorithm is not one the relying party takes",
  public_key: "the passkey's public key cannot be read or is too short to trust",
  unsupported_format: "the attestation's format is not one read here",
  format_not_allowed: "the attestation's format is not one the relying party allows",
  attestation_statement: "the attestation statement is not written as its format writes one",
  certificate: "a certificate of the attestation cannot be read",
  attestation_certificate: "the attestation's certificate is not what its format requires",
  aaguid: "the attestation's certificate names another model than the authenticator data",
  environment: "the app's key is of an App Attest environment not taken",
  attestation_algorithm: "the attestation statement's algorithm is not the passkey's, its key's or its format's",
  pub_area: "the TPM's description of the key cannot be read",
  attested_key: "the key the attestation vouches for is not the passkey's",
  key_id: "the key Apple certified is not the one the app named",
  cert_info: "what the TPM signed is not of this key and this ceremony",
  nonce: "the certificate Apple made for the passkey is of another ceremony",
  key_description: "the Android key's description is unreadable, of another challenge, or of a key not made as it must be",
  software: "the Android key is kept in software",
  security_level: "the Android key is kept below the security level taken",
  root_of_trust: "the Android key's phone is unlocked or did not boot verified",
  android_app: "the Android key was made for no app taken",
  attestation_signature: "the attestation's signature does not hold",
  revoked: "a certificate of the Android key's chain is one Google's status list names",
  chain: "the attestation's certificates are not a chain",
  no_root: "the attestation's chain reaches none of the relying party's roots",
  signature: "the signature does not hold",
  counter: "the signature counter did not go up, or an attested key has signed before",
  unverifiable: "the verifier would not check the signature"
};
var KINDS5 = Object.keys(SAYS11);
function says3(kind) {
  return SAYS11[kind];
}
var UNBUILT = "The relying party was not built, so no ceremony can begin.";
var UNBEGUN = "No ceremony was begun, and nothing was handed to the browser.";
var UNREAD = "Nothing was checked.";
var REFUSED3 = "The passkey was not taken: nothing was registered and nobody signed in. Show the person one refusal whatever the reason, and ask them to try again.";
var PROBED = "Log the reason; tell the person only that it did not work, since a refusal that names its reason answers whoever probes it.";
var EXPLAINED = {
  configuration: [
    "The configuration is not one a relying party is read from.",
    UNBUILT,
    "Write it as a JSON object with id, name and origins, and only the other names a configuration has."
  ],
  rp_id: [
    "The relying party's id is not a domain.",
    UNBUILT,
    "Give the domain the passkeys are for, in lower case, with no scheme, port or path: example.org."
  ],
  app_id: [
    "An App ID is not one App Attest names an app by.",
    UNBUILT,
    "List each App ID once, as the app's Team ID, a dot and its bundle ID: ABCDE12345.com.example.app."
  ],
  android_apps: [
    "An Android app is not one a key attestation names an app by.",
    UNBUILT,
    "List each app once, by its package name and the SHA-256 of each certificate it is signed with, in base64url."
  ],
  origins: [
    "An origin is one no browser writes.",
    UNBUILT,
    "List each origin once, as https://host with a port only where it is not 443, http://localhost while developing, or an Android app's android:apk-key-hash: origin."
  ],
  top_origins: [
    "A top origin is one no browser writes.",
    UNBUILT,
    "List each page a ceremony may be framed in once, as https://host."
  ],
  algorithms: [
    "The algorithms are not ones a passkey signs with here.",
    UNBUILT,
    "List COSE numbers once each, such as -8, -7 and -257; ES512 and Ed448 are not checked here."
  ],
  formats: [
    "The attestation formats are not ones read here.",
    UNBUILT,
    "List each format once, such as none and packed, and compound only beside the formats its statements are in."
  ],
  roots: [
    "The roots are not ones an attestation's chain is checked to.",
    UNBUILT,
    "Give each format's roots once each, as certificates in DER in base64, only for the formats that are allowed and never for none or compound; and give roots for every format that vouches by a chain alone, or allow chains that reach none."
  ],
  status_list: [
    "Google's status list is not one an Android key is checked against.",
    UNBUILT,
    "Hand over the JSON Google serves at https://android.googleapis.com/attestation/status, whole, and only where android-key is allowed."
  ],
  lifetime: [
    "The challenge's lifetime is out of bounds.",
    UNBUILT,
    "Have a challenge stand between 30 seconds and 10 minutes; 5 minutes is usual."
  ],
  user: [
    "The user's handle or a name is out of bounds.",
    UNBEGUN,
    "Give a handle of 1 to 64 random bytes, never a name or an address, and names of at most 1024 bytes."
  ],
  listed: ["Too many passkeys are named.", UNBEGUN, "Name at most 64 of the user's passkeys."],
  random: [
    "No challenge could be drawn.",
    UNBEGUN,
    "Run where the host has a source of random bytes, and try again."
  ],
  record: [
    "A stored passkey's record cannot be read.",
    UNREAD,
    "Keep the record as the relying party wrote it, whole."
  ],
  app_key: [
    "An app's stored key cannot be read.",
    UNREAD,
    "Keep the key as its attestation answered it, written whole, and its counter as the last assertion left it."
  ],
  ceremony: [
    "The pending ceremony cannot be read, or is of the other ceremony.",
    UNREAD,
    "Keep the ceremony as it was begun, sealed where the person could change it, and hand it back with the answer to it."
  ],
  response: [
    "The browser's answer is not a passkey's response.",
    REFUSED3,
    "Send what PublicKeyCredential.toJSON() wrote, whole."
  ],
  expired: ["The challenge is not good at this time.", REFUSED3, "Begin the ceremony again."],
  unverifiable: [
    "The signature could not be checked.",
    REFUSED3,
    "Hand over a verifier that checks every algorithm the relying party takes."
  ]
};
var WebAuthnError = class extends Error {
  name = "WebAuthnError";
  /** What went wrong, the same in every language. */
  kind;
  /** The refusal of the passkey's key, where that is why. */
  key;
  /** The refusal of the verifier, where that is why. */
  crypto;
  /** Why a certificate of the attestation could not be read, where that is why. */
  certificate;
  /**
   * The rule of a chain the attestation's certificates broke, where that is why. A chain that
   * reaches no root is `no_root`, which a relying party may allow.
   */
  chain;
  /** @internal */
  constructor(kind, cause) {
    super(cause === void 0 ? SAYS11[kind] : `${SAYS11[kind]}: ${cause.message}`, { cause });
    this.kind = kind;
    this.key = cause instanceof KeyError ? cause : void 0;
    this.crypto = cause instanceof CryptoError ? cause : void 0;
    this.certificate = cause instanceof x509_exports.X509Error ? cause : void 0;
    this.chain = cause instanceof x509_exports.ChainError ? cause : void 0;
  }
  explain(code) {
    const [what, means, todo] = EXPLAINED[this.kind] ?? [
      "The passkey's answer did not hold.",
      REFUSED3,
      PROBED
    ];
    return new Problem(code, what, means, todo, this.message);
  }
};
function refuse(kind) {
  throw new WebAuthnError(kind);
}
function readOr(kind, read7) {
  try {
    return read7();
  } catch {
    return refuse(kind);
  }
}

// packages/ts/webauthn/src/apple.ts
var NONCE = "1.2.840.113635.100.8.2";
async function checkedApple(verify4, statement2, signed5, trust) {
  const { x5c } = statement2;
  if (x5c === void 0) {
    return refuse("attestation_statement");
  }
  const [own, chain2] = certificates(x5c);
  if (!own.key().equals(signed5.key.key())) {
    return refuse("attested_key");
  }
  const extension2 = own.extension(NONCE);
  const named5 = extension2 === void 0 ? void 0 : nonce(extension2.value());
  if (named5 === void 0 || !same(named5, sha256(message2(signed5)))) {
    return refuse("nonce");
  }
  return rooted(verify4, trust, chain2);
}
function nonce(value) {
  const fields2 = new reading_exports.Reader(reading_exports.whole(value, reading_exports.SEQUENCE));
  const named5 = reading_exports.whole(fields2.element(reading_exports.explicit(1)), reading_exports.OCTET_STRING);
  return fields2.empty() ? named5 : void 0;
}

// packages/ts/webauthn/src/bounds.ts
var CHALLENGE_LENGTH = 32;
var FEWEST_CHALLENGE_BYTES = 16;
var MOST_CHALLENGE_BYTES = 256;
var FEWEST_LIFETIME = 30;
var MOST_LIFETIME2 = 600;
var LIFETIME2 = 300;
var MOST_NAME_BYTES2 = 1024;
var MOST_CONFIGURATION_BYTES = 1024 * 1024;
var ALGORITHMS2 = [-8, -7, -35, -257, -37, -48, -49, -50];
var MOST_APP_ID_BYTES = 255;
var MOST_ID_BYTES = 1023;
var MOST_USER_BYTES = 64;
var MOST_TRANSPORTS = 8;
var MOST_TRANSPORT_CHARS = 32;
var MOST_RECORD_BYTES = 16 * 1024;
var MOST_SKEW = 60;
var MOST_LISTED = 64;
var MOST_CEREMONY_BYTES = 128 * 1024;
var MOST_CLIENT_DATA_BYTES = 4096;
var MOST_EXTENSION_BYTES = 4096;
var MOST_RESPONSE_BYTES = 128 * 1024;
var MOST_STATEMENTS = 4;

// packages/ts/webauthn/src/encoding.ts
function fromUuid(text2) {
  const bytes4 = uuidBytes(text2);
  return bytes4 !== void 0 && uuidText(bytes4) === text2 ? bytes4 : void 0;
}
function decoded3(value) {
  return typeof value === "string" ? fromBase64url(value) : void 0;
}
function bytesOf(value, kind, fewest = 0, most = Number.POSITIVE_INFINITY) {
  const bytes4 = decoded3(value) ?? refuse(kind);
  return bytes4.length < fewest || bytes4.length > most ? refuse(kind) : bytes4;
}
function coseKey(bytes4) {
  try {
    return PublicKey.fromCose(bytes4);
  } catch (error) {
    throw error instanceof KeyError ? new WebAuthnError("public_key", error) : error;
  }
}
var I64 = [LEAST_I64, MOST_I64];
var U64 = [0n, MOST_U64];
function integer2(value, [least2, most]) {
  return typeof value === "bigint" && value >= least2 && value <= most ? value : void 0;
}
function coseAlgorithm(number3) {
  return fromCose(Number(number3));
}

// packages/ts/webauthn/src/packed.ts
var UNIT = "Authenticator Attestation";
var COUNTRY = "2.5.4.6";
var ORGANISATION = "2.5.4.10";
var UNIT_NAME = "2.5.4.11";
var COMMON_NAME2 = "2.5.4.3";
async function checkedPacked(verify4, statement2, signed5, trust) {
  const { alg, sig, x5c } = statement2;
  if (alg === void 0 || sig === void 0) {
    return refuse("attestation_statement");
  }
  const bytes4 = message2(signed5);
  if (x5c === void 0) {
    if (alg !== BigInt(signed5.algorithm)) {
      return refuse("attestation_algorithm");
    }
    return await holds4(verify4, signed5.key.algorithm(), signed5.key.key(), bytes4, sig) ? "self" : refuse("attestation_signature");
  }
  const [own, chain2] = certificates(x5c);
  if (!fits2(own)) {
    return refuse("attestation_certificate");
  }
  sameModel(own, signed5.aaguid);
  const algorithm = signingAlgorithm(alg, own.key());
  await signedBy3(verify4, algorithm, own.key(), bytes4, sig);
  return rooted(verify4, trust, chain2);
}
function fits2(own) {
  const subject = own.subject();
  return subject.text(COUNTRY) !== void 0 && subject.text(ORGANISATION) !== void 0 && subject.text(UNIT_NAME) === UNIT && subject.text(COMMON_NAME2) !== void 0 && own.basicConstraints()?.authority() === false && aaguidNotCritical(own);
}

// packages/ts/webauthn/src/object.ts
var JsonObject = class _JsonObject {
  #members;
  #kind;
  constructor(members, kind) {
    this.#members = members ?? refuse(kind);
    this.#kind = kind;
  }
  /**
   * The object `json` writes in at most `most` bytes, each integer in it read exact, as
   * serde_json reads one, or a refusal of `kind`.
   */
  static read(json, most, kind) {
    return new _JsonObject(json.length > most ? void 0 : jsonObject(json, true), kind);
  }
  /** The members of the object `value` is, or a refusal of `kind`. */
  static of(value, kind) {
    return new _JsonObject(jsonMembers(value), kind);
  }
  /** The names of the members. */
  names() {
    return Object.keys(this.#members);
  }
  /** The member `name` as it is, `null` included, or nothing where it is not written. */
  value(name3) {
    return this.#members[name3];
  }
  /** The member `name` as a text. */
  text(name3) {
    const value = this.#members[name3];
    return typeof value === "string" ? value : this.refuse();
  }
  /** The member `name` as a truth value. */
  flag(name3) {
    const value = this.#members[name3];
    return typeof value === "boolean" ? value : this.refuse();
  }
  /** The member `name` as a list. */
  list(name3) {
    const value = this.#members[name3];
    return Array.isArray(value) ? value : this.refuse();
  }
  /** The member `name` as an object. */
  object(name3) {
    return _JsonObject.of(this.#members[name3], this.#kind);
  }
  /** The member `name` as an integer from `least` to `most`, written as one. */
  integer(name3, range) {
    return integer2(this.#members[name3], range) ?? this.refuse();
  }
  /** The `fewest` to `most` bytes the member `name` writes in base64url. */
  bytes(name3, fewest, most) {
    return bytesOf(this.#members[name3], this.#kind, fewest, most);
  }
  /** Refuses the object, for a check of what was read. */
  refuse() {
    return refuse(this.#kind);
  }
};

// packages/ts/webauthn/src/origin.ts
var ORIGIN = /^(https?):\/\/([^:]*)(?::([^]*))?/u;
var ANDROID = "android:apk-key-hash:";
function isDomain(text2) {
  return !/[A-Z]/u.test(text2) && isHostName(text2);
}
function isOrigin(text2, apps) {
  if (text2.startsWith(ANDROID)) {
    return apps && fromBase64url(text2.slice(ANDROID.length))?.length === 32;
  }
  const found = ORIGIN.exec(text2);
  const host2 = found?.[2];
  if (host2 === void 0) {
    return false;
  }
  const local2 = found?.[1] === "http";
  const port = found?.[3];
  const ported = port === void 0 || port !== (local2 ? "80" : "443") && isPort(port);
  return ported && isDomain(host2) && (!local2 || host2 === "localhost" || host2.endsWith(".localhost"));
}
function isPort(text2) {
  const number3 = Number.parseInt(text2, 10);
  return String(number3) === text2 && number3 > 0 && number3 <= 65535;
}

// packages/ts/webauthn/src/status.ts
var StatusList = class _StatusList {
  #serials;
  constructor(serials) {
    this.#serials = serials;
  }
  /**
   * The list `json` holds, as Google writes it, within `MOST_CONFIGURATION_BYTES`. It throws a
   * `WebAuthnError` of `status_list` where `json` is longer, is not an object whose `entries` is
   * an object of objects, or names an entry by what is no serial number in hexadecimal.
   */
  static read(json) {
    const bytes4 = typeof json === "string" ? utf8(json) : json;
    if (bytes4.length > MOST_CONFIGURATION_BYTES) {
      return refuse("status_list");
    }
    return _StatusList.of(jsonObject(bytes4) ?? refuse("status_list"));
  }
  /** The list `value` is, as {@link StatusList.read} reads it. @internal */
  static of(value) {
    const entries = jsonMembers(jsonMembers(value)?.["entries"]) ?? refuse("status_list");
    const serials = /* @__PURE__ */ new Set();
    for (const [serial, entry] of Object.entries(entries)) {
      if (jsonMembers(entry) === void 0) {
        return refuse("status_list");
      }
      serials.add(written3(serial) ?? refuse("status_list"));
    }
    return new _StatusList(serials);
  }
  /** Whether it names `certificate`, which then vouches for nothing. */
  revokes(certificate2) {
    const sign5 = certificate2.negativeSerial() ? "-" : "";
    const serial = written3(`${sign5}${hex(certificate2.serial())}`);
    return serial !== void 0 && this.#serials.has(serial);
  }
  /**
   * The list as JSON writes it for the Rust crate: `entries` naming each certificate by its serial
   * number, each entry an object with nothing read in it. @internal
   */
  written() {
    return { entries: Object.fromEntries([...this.#serials].map((serial) => [serial, {}])) };
  }
  /** How many certificates it names. */
  get size() {
    return this.#serials.size;
  }
  /** Shows how many certificates it names: thousands of serial numbers say nothing to a log. */
  toString() {
    return `StatusList { serials: ${String(this.#serials.size)} }`;
  }
};
function written3(text2) {
  const sign5 = text2.startsWith("-") ? "-" : "";
  const digits = text2.slice(sign5.length);
  if (!/^[0-9a-fA-F]+$/.test(digits)) {
    return void 0;
  }
  const trimmed3 = digits.replace(/^0+/, "");
  return `${sign5}${trimmed3 === "" ? "0" : lower(trimmed3)}`;
}

// packages/ts/webauthn/src/settings.ts
var LEVELS = ["required", "preferred", "discouraged"];
var FORMATS = [
  "none",
  "packed",
  "tpm",
  "android-key",
  "fido-u2f",
  "apple",
  "compound"
];
function chained(format2) {
  return format2 !== "none" && format2 !== "packed" && format2 !== "compound";
}
function readsChains(format2) {
  return format2 !== "none" && format2 !== "compound";
}
var MEMBERS = [
  "id",
  "name",
  "origins",
  "top_origins",
  "user_verification",
  "discoverable",
  "algorithms",
  "formats",
  "roots",
  "status_list",
  "unrooted",
  "keystore",
  "counter",
  "backup",
  "lifetime"
];
function built(configuration) {
  const settings = Object.freeze({
    id: text(configuration.id),
    name: text(configuration.name),
    origins: frozen(texts(configuration.origins)),
    topOrigins: frozen(texts(configuration.topOrigins ?? [])),
    userVerification: word(configuration.userVerification ?? "required", LEVELS),
    discoverable: word(configuration.discoverable ?? "preferred", LEVELS),
    algorithms: frozen(list(configuration.algorithms ?? ALGORITHMS2).map(number)),
    formats: frozen(texts(configuration.formats ?? DEFAULT_FORMATS).map(format)),
    roots: given(configuration.roots ?? {}),
    statusList: listOf(configuration.statusList),
    unrooted: word(configuration.unrooted ?? "refused", UNROOTED),
    keystore: word(configuration.keystore ?? "hardware", KEYSTORES),
    counter: word(configuration.counter ?? "increasing", COUNTERS),
    backup: word(configuration.backup ?? "allowed", BACKUPS),
    lifetime: lifetimeOf(configuration.lifetime ?? LIFETIME2)
  });
  if (!isDomain(settings.id)) {
    refuse("rp_id");
  }
  if (settings.name.length === 0 || utf8(settings.name).length > MOST_NAME_BYTES2) {
    refuse("user");
  }
  if (settings.origins.length === 0 || !listedOnce(settings.origins, (origin) => isOrigin(origin, true))) {
    refuse("origins");
  }
  if (!listedOnce(settings.topOrigins, (origin) => isOrigin(origin, false))) {
    refuse("top_origins");
  }
  if (settings.algorithms.length === 0 || !listedOnce(settings.algorithms, signsPasskeys)) {
    refuse("algorithms");
  }
  if (settings.formats.every((format2) => format2 === "compound") || !listedOnce(settings.formats, () => true)) {
    refuse("formats");
  }
  const misplaced = FORMATS.some((format2) => {
    const roots2 = rootsOf(settings, format2);
    return roots2.length > 0 && (!readsChains(format2) || !settings.formats.includes(format2) || !rootsOnce(roots2));
  });
  const rootless = settings.formats.some(
    (format2) => chained(format2) && rootsOf(settings, format2).length === 0 && settings.unrooted === "refused"
  );
  if (misplaced || rootless) {
    refuse("roots");
  }
  if (settings.statusList !== void 0 && !settings.formats.includes("android-key")) {
    refuse("status_list");
  }
  if (settings.lifetime < FEWEST_LIFETIME || settings.lifetime > MOST_LIFETIME2) {
    refuse("lifetime");
  }
  return settings;
}
var DEFAULT_FORMATS = ["none", "packed"];
var UNROOTED = ["refused", "allowed"];
var KEYSTORES = ["hardware", "software"];
var COUNTERS = ["increasing", "unchecked"];
var BACKUPS = ["allowed", "refused"];
function frozen(items) {
  return Object.freeze([...items]);
}
function number(value) {
  return typeof value === "number" && Number.isInteger(value) ? value : refuse("configuration");
}
function format(value) {
  return FORMATS.find((one2) => one2 === value) ?? refuse("formats");
}
function lifetimeOf(value) {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : refuse("configuration");
}
function given(value) {
  const members = jsonMembers(value) ?? refuse("configuration");
  if (Object.keys(members).some((name3) => !FORMATS.includes(name3))) {
    return refuse("roots");
  }
  const read7 = {};
  for (const format2 of FORMATS) {
    const listed2 = members[format2];
    if (listed2 !== void 0) {
      read7[format2] = frozen(
        list(listed2).map(
          (root2) => root2 instanceof x509_exports.Certificate ? root2 : refuse("configuration")
        )
      );
    }
  }
  return Object.freeze(read7);
}
function listOf(value) {
  return value === void 0 || value instanceof StatusList ? value : refuse("configuration");
}
function rootsOf(settings, format2) {
  return settings.roots[format2] ?? [];
}
function wantsChains(settings) {
  return settings.formats.some(
    (format2) => chained(format2) || format2 === "packed" && (rootsOf(settings, format2).length > 0 || settings.unrooted === "allowed")
  );
}
function readConfiguration(json) {
  const members = JsonObject.read(
    typeof json === "string" ? utf8(json) : json,
    MOST_CONFIGURATION_BYTES,
    "configuration"
  );
  if (members.names().some((name3) => !inMembers(name3))) {
    return members.refuse();
  }
  const read7 = { id: members.text("id"), name: members.text("name") };
  for (const name3 of MEMBERS) {
    const value = members.value(name3);
    if (value !== void 0) {
      Object.assign(read7, setting(name3, value));
    }
  }
  return built(read7);
}
function writtenConfiguration(settings) {
  const roots2 = {};
  for (const format2 of FORMATS) {
    const listed2 = settings.roots[format2];
    if (listed2 !== void 0) {
      roots2[format2] = listed2.map((certificate2) => base64(certificate2.der()));
    }
  }
  return JSON.stringify({
    id: settings.id,
    name: settings.name,
    origins: settings.origins,
    top_origins: settings.topOrigins,
    user_verification: settings.userVerification,
    discoverable: settings.discoverable,
    algorithms: settings.algorithms,
    formats: settings.formats,
    roots: roots2,
    status_list: settings.statusList?.written(),
    unrooted: settings.unrooted,
    keystore: settings.keystore,
    counter: settings.counter,
    backup: settings.backup,
    lifetime: settings.lifetime
  });
}
function inMembers(name3) {
  return MEMBERS.includes(name3);
}
function setting(name3, value) {
  switch (name3) {
    case "id":
    case "name":
      return {};
    case "origins":
      return { origins: texts(value) };
    case "top_origins":
      return { topOrigins: texts(value) };
    case "user_verification":
      return { userVerification: word(value, LEVELS) };
    case "discoverable":
      return { discoverable: word(value, LEVELS) };
    case "algorithms":
      return { algorithms: list(value).map((number3) => Number(whole4(number3, I64))) };
    case "formats":
      return { formats: texts(value).map(format) };
    case "roots":
      return { roots: roots(value) };
    case "status_list":
      return {
        statusList: StatusList.of(jsonMembers(value) ?? refuse("configuration"))
      };
    case "unrooted":
      return { unrooted: word(value, UNROOTED) };
    case "keystore":
      return { keystore: word(value, KEYSTORES) };
    case "counter":
      return { counter: word(value, COUNTERS) };
    case "backup":
      return { backup: word(value, BACKUPS) };
    default:
      return { lifetime: Number(whole4(value, U64)) };
  }
}
function roots(value) {
  const members = jsonMembers(value) ?? refuse("configuration");
  if (Object.keys(members).some((name3) => !FORMATS.includes(name3))) {
    return refuse("roots");
  }
  const read7 = {};
  for (const format2 of FORMATS) {
    const listed2 = members[format2];
    if (listed2 !== void 0) {
      read7[format2] = texts(listed2).map(root);
    }
  }
  return read7;
}
function root(written6) {
  return readOr("roots", () => x509_exports.Certificate.read(fromBase64(written6) ?? refuse("roots")));
}
function text(value) {
  return typeof value === "string" ? value : refuse("configuration");
}
function list(value) {
  return Array.isArray(value) ? value : refuse("configuration");
}
function certificate(value) {
  return value instanceof x509_exports.Certificate ? value : refuse("configuration");
}
function texts(value) {
  return list(value).map(text);
}
function whole4(value, range) {
  return integer2(value, range) ?? refuse("configuration");
}
function word(value, words2) {
  return words2.find((one2) => one2 === value) ?? refuse("configuration");
}
function listedOnce(items, fit) {
  return items.every((item, at3) => fit(item) && !items.slice(0, at3).includes(item));
}
function rootsOnce(roots2) {
  return roots2.every(
    (root2, at3) => !roots2.slice(0, at3).some((other) => same(other.der(), root2.der()))
  );
}
function signsPasskeys(number3) {
  const algorithm = fromCose(number3);
  return algorithm !== void 0 && keyOf(algorithm) !== "shared" && algorithm !== "RsaPkcs1Sha1";
}
function takes(settings, algorithm) {
  return settings.algorithms.some((number3) => fromCose(number3) === algorithm);
}

// packages/ts/webauthn/src/record.ts
var ATTESTATIONS = ["none", "self", "certified", "uncertified"];
var STRENGTH = ["none", "self", "uncertified", "certified"];
function isTransport(name3) {
  return name3.length <= MOST_TRANSPORT_CHARS && /^[a-z0-9-]+$/u.test(name3);
}
var CredentialRecord = class _CredentialRecord {
  /** The passkey's id. */
  id;
  /** The handle of the user it belongs to, which the relying party gave when it was registered. */
  user;
  /** The passkey's public key, in its COSE form. */
  key;
  /** The COSE number of the algorithm the passkey signs with. */
  algorithm;
  /** The signature counter, as it was last seen. */
  signCount;
  /** Whether the authenticator has ever verified the user with it. */
  uvInitialized;
  /** Whether the passkey can be backed up, as a synced one is. It does not change. */
  backupEligible;
  /** Whether it was backed up when it was last used. */
  backupState;
  /** The transports the browser said it can be reached over. */
  transports;
  /** The AAGUID of the authenticator's model, all zeros where it named none. */
  aaguid;
  /** The format of its attestation. */
  format;
  /** What its attestation vouched for. */
  attestation;
  /** Whether the browser said it can be found with no id named, where it said. */
  discoverable;
  /** @internal */
  constructor(members) {
    this.id = members.id;
    this.user = members.user;
    this.key = members.key;
    this.algorithm = members.algorithm;
    this.signCount = members.signCount;
    this.uvInitialized = members.uvInitialized;
    this.backupEligible = members.backupEligible;
    this.backupState = members.backupState;
    this.transports = members.transports;
    this.aaguid = members.aaguid;
    this.format = members.format;
    this.attestation = members.attestation;
    this.discoverable = members.discoverable;
  }
  /** The same record, its counter, its backup state and its verifying brought up to date. @internal */
  updated(signCount, backupState, uvInitialized) {
    return new _CredentialRecord({ ...this.#members(), signCount, backupState, uvInitialized });
  }
  /** Its members. */
  #members() {
    return {
      id: this.id,
      user: this.user,
      key: this.key,
      algorithm: this.algorithm,
      signCount: this.signCount,
      uvInitialized: this.uvInitialized,
      backupEligible: this.backupEligible,
      backupState: this.backupState,
      transports: this.transports,
      aaguid: this.aaguid,
      format: this.format,
      attestation: this.attestation,
      discoverable: this.discoverable
    };
  }
  /**
   * The passkey's public key, read. It throws a `WebAuthnError` of `public_key` where it cannot
   * be read, which a record read whole never has.
   */
  publicKey() {
    return coseKey(this.key);
  }
  /** The record as JSON: an object of its members by name, in the order of their names. */
  toJson() {
    return JSON.stringify({
      aaguid: uuidText(this.aaguid),
      algorithm: this.algorithm,
      attestation: this.attestation,
      backup_eligible: this.backupEligible,
      backup_state: this.backupState,
      discoverable: this.discoverable ?? null,
      format: this.format,
      id: base64url(this.id),
      key: base64url(this.key),
      sign_count: this.signCount,
      transports: this.transports,
      user: base64url(this.user),
      uv_initialized: this.uvInitialized
    });
  }
  /**
   * The record {@link CredentialRecord.toJson} wrote. A member it does not write is passed over.
   * It throws a `WebAuthnError` of `record` where the JSON is longer than
   * {@link MOST_RECORD_BYTES}, lacks a member or holds one that is not of its type, or its key is
   * not a COSE key of its algorithm.
   */
  static fromJson(json) {
    const members = JsonObject.read(
      typeof json === "string" ? utf8(json) : json,
      MOST_RECORD_BYTES,
      "record"
    );
    const discoverable = (members.value("discoverable") ?? null) === null ? void 0 : members.flag("discoverable");
    const record = new _CredentialRecord({
      id: members.bytes("id", 1, MOST_ID_BYTES),
      user: members.bytes("user", 1, MOST_USER_BYTES),
      key: members.bytes("key"),
      // An algorithm past what a number holds exactly is no algorithm there is, and refused
      // below as one, as the crate refuses it.
      algorithm: Number(members.integer("algorithm", I64)),
      signCount: Number(members.integer("sign_count", U32)),
      uvInitialized: members.flag("uv_initialized"),
      backupEligible: members.flag("backup_eligible"),
      backupState: members.flag("backup_state"),
      transports: kept2(members.list("transports")) ?? members.refuse(),
      aaguid: fromUuid(members.text("aaguid")) ?? members.refuse(),
      format: FORMATS.find((name3) => name3 === members.text("format")) ?? members.refuse(),
      attestation: ATTESTATIONS.find((name3) => name3 === members.text("attestation")) ?? members.refuse(),
      discoverable
    });
    const key = readOr("record", () => record.publicKey());
    if (key.length() !== record.key.length || fromCose(record.algorithm) !== key.algorithm()) {
      members.refuse();
    }
    return record;
  }
};
var U32 = [0n, 0xffffffffn];
function kept2(names2) {
  return names2.length <= MOST_TRANSPORTS && names2.every(
    (name3, at3) => typeof name3 === "string" && isTransport(name3) && names2.indexOf(name3) === at3
  ) ? names2 : void 0;
}

// packages/ts/webauthn/src/tpm.ts
var SPECIFICATION = "2.0";
var GENERATED = 4283712327;
var CERTIFY = 32791;
var RSA = 1;
var NULL2 = 16;
var RSASSA = 20;
var RSAPSS = 22;
var ECDSA = 24;
var ECC = 35;
var CURVES = { 3: "P-256", 4: "P-384" };
var COORDINATE = { "P-256": 32, "P-384": 48 };
var DEFAULT_EXPONENT = Uint8Array.of(1, 0, 1);
var CLOCK_BYTES = 17;
var FIRMWARE_BYTES = 8;
var AIK = "2.23.133.8.3";
var SUBJECT_ALTERNATIVE_NAME = "2.5.29.17";
var TPM_ATTRIBUTES = [1, 2, 3].map(
  (last) => Uint8Array.of(103, 129, 5, 2, last)
);
var NUMBERED = {
  4: "SHA-1",
  11: "SHA-256",
  12: "SHA-384",
  13: "SHA-512"
};
var SIGNED_OVER = {
  RsaPkcs1Sha1: "SHA-1",
  RsaPkcs1Sha256: "SHA-256",
  RsaPssSha256: "SHA-256",
  EcdsaP256Sha256: "SHA-256",
  RsaPkcs1Sha384: "SHA-384",
  RsaPssSha384: "SHA-384",
  EcdsaP384Sha384: "SHA-384",
  RsaPkcs1Sha512: "SHA-512",
  RsaPssSha512: "SHA-512"
};
function numbered2(number3) {
  return NUMBERED[number3];
}
function signedOver(algorithm) {
  return SIGNED_OVER[algorithm];
}
async function checkedTpm(verify4, statement2, signed5, trust) {
  const { ver, alg, x5c, sig, certInfo, pubArea } = statement2;
  if (ver !== SPECIFICATION || alg === void 0 || x5c === void 0 || sig === void 0 || certInfo === void 0 || pubArea === void 0) {
    return refuse("attestation_statement");
  }
  const [own, chain2] = certificates(x5c);
  if (!fits3(own)) {
    return refuse("attestation_certificate");
  }
  sameModel(own, signed5.aaguid);
  const algorithm = signingAlgorithm(alg, own.key(), true);
  const hash = signedOver(algorithm) ?? refuse("attestation_algorithm");
  const area = readPublic(pubArea);
  if (!area.key.equals(signed5.key.key())) {
    return refuse("attested_key");
  }
  const attested = readAttest(certInfo);
  const name3 = joined([
    Uint8Array.of(area.nameAlg >> 8, area.nameAlg & 255),
    await digestBy(area.name, pubArea)
  ]);
  if (!same(attested.extraData, await digestBy(hash, message2(signed5))) || !same(attested.name, name3)) {
    return refuse("cert_info");
  }
  await signedBy3(verify4, algorithm, own.key(), certInfo, sig);
  return rooted(verify4, trust, chain2);
}
function fits3(own) {
  const names2 = own.extension(SUBJECT_ALTERNATIVE_NAME);
  return own.subject().isEmpty() && names2 !== void 0 && namesTheTpm(names2.value()) && own.purposes()?.includes(AIK) === true && own.basicConstraints()?.authority() === false && aaguidNotCritical(own);
}
function namesTheTpm(value) {
  const names2 = new reading_exports.Reader(reading_exports.whole(value, reading_exports.SEQUENCE));
  const found = [];
  for (let name3 = names2.any(); name3 !== void 0; name3 = names2.any()) {
    if (name3.tag === reading_exports.explicit(4)) {
      const oids = attributes(name3.content);
      if (oids === void 0) {
        return false;
      }
      found.push(...oids);
    }
  }
  return names2.empty() && TPM_ATTRIBUTES.every((wanted) => found.some((oid2) => same(oid2, wanted)));
}
function attributes(bytes4) {
  const content2 = reading_exports.whole(bytes4, reading_exports.SEQUENCE);
  if (content2 === void 0) {
    return void 0;
  }
  const sets = new reading_exports.Reader(content2);
  const oids = [];
  while (!sets.empty()) {
    const set = sets.element(reading_exports.SET);
    if (set === void 0) {
      return void 0;
    }
    const pairs = new reading_exports.Reader(set);
    while (!pairs.empty()) {
      const pair = new reading_exports.Reader(pairs.element(reading_exports.SEQUENCE));
      const oid2 = pair.element(reading_exports.OID);
      if (oid2 === void 0 || pair.any() === void 0 || !pair.empty()) {
        return void 0;
      }
      oids.push(oid2);
    }
  }
  return oids;
}
function scheme(reader, signing2) {
  const named5 = reader.u16();
  if (named5 === NULL2) {
    return;
  }
  if (named5 !== signing2 && !(signing2 === RSASSA && named5 === RSAPSS)) {
    reader.refuse();
  }
  if (numbered2(reader.u16()) === void 0) {
    reader.refuse();
  }
}
function readPublic(area) {
  const reader = new ByteReader(area, () => refuse("pub_area"));
  const kind = reader.u16();
  const nameAlg = reader.u16();
  const name3 = numbered2(nameAlg) ?? reader.refuse();
  reader.u32();
  reader.countedU16();
  if (reader.u16() !== NULL2) {
    reader.refuse();
  }
  let key;
  if (kind === RSA) {
    key = rsa3(reader);
  } else if (kind === ECC) {
    key = ecc(reader);
  } else {
    return reader.refuse();
  }
  reader.end();
  return { key, nameAlg, name: name3 };
}
function rsa3(reader) {
  scheme(reader, RSASSA);
  const bits2 = reader.u16();
  const exponent = reader.take(4);
  const modulus = reader.countedU16();
  if (modulus.length * 8 !== bits2) {
    reader.refuse();
  }
  const exponentOf = exponent.every((byte) => byte === 0) ? DEFAULT_EXPONENT : exponent;
  return readOr("pub_area", () => PublicKey.rsa(modulus, exponentOf));
}
function ecc(reader) {
  scheme(reader, ECDSA);
  const curve = CURVES[reader.u16()] ?? reader.refuse();
  if (reader.u16() !== NULL2) {
    reader.refuse();
  }
  const x = coordinate(reader.countedU16(), curve) ?? reader.refuse();
  const y = coordinate(reader.countedU16(), curve) ?? reader.refuse();
  return readOr("pub_area", () => PublicKey.ec(curve, joined([Uint8Array.of(4), x, y])));
}
function coordinate(written6, curve) {
  const length = COORDINATE[curve];
  if (written6.length > length) {
    return void 0;
  }
  const padded = new Uint8Array(length);
  padded.set(written6, length - written6.length);
  return padded;
}
function readAttest(info) {
  const reader = new ByteReader(info, () => refuse("cert_info"));
  if (reader.u32() !== GENERATED || reader.u16() !== CERTIFY) {
    reader.refuse();
  }
  reader.countedU16();
  const extraData = reader.countedU16();
  reader.take(CLOCK_BYTES);
  reader.take(FIRMWARE_BYTES);
  const name3 = reader.countedU16();
  reader.countedU16();
  reader.end();
  return { extraData, name: name3 };
}

// packages/ts/webauthn/src/u2f.ts
var RESERVED = 0;
async function checkedU2f(verify4, statement2, signed5, trust) {
  const { x5c, sig } = statement2;
  if (x5c === void 0 || sig === void 0 || x5c.above.length > 0) {
    return refuse("attestation_statement");
  }
  const [own, chain2] = certificates(x5c);
  if (own.key().kind() !== "ec_p256") {
    return refuse("attestation_certificate");
  }
  const material = signed5.key.key().material();
  if (material.kind !== "ec" || signed5.key.algorithm() !== "EcdsaP256Sha256") {
    return refuse("attestation_algorithm");
  }
  const bytes4 = joined([
    Uint8Array.of(RESERVED),
    signed5.rpIdHash,
    signed5.clientHash,
    signed5.id,
    material.point
  ]);
  await signedBy3(verify4, "EcdsaP256Sha256", own.key(), bytes4, sig);
  return rooted(verify4, trust, chain2);
}

// packages/ts/webauthn/src/attestation.ts
var AAGUID = "1.3.6.1.4.1.45724.1.1.4";
function readAttestationObject(bytes4) {
  const root2 = readOr("attestation_object", () => Document.read(bytes4).root());
  const entries = root2.map() ?? refuse("attestation_object");
  let format2;
  let statement2;
  let authData;
  for (const [name3, value] of entries.pairs()) {
    const named5 = name3.text();
    if (named5 === "fmt") {
      format2 = value.text();
    } else if (named5 === "attStmt") {
      statement2 = value;
    } else if (named5 === "authData") {
      authData = value.bytes();
    } else {
      return refuse("attestation_object");
    }
  }
  const shaped = format2 === "compound" ? statement2?.array() : statement2?.map();
  if (format2 === void 0 || statement2 === void 0 || shaped === void 0 || authData === void 0) {
    return refuse("attestation_object");
  }
  return { format: format2, statement: statement2.raw(), authData };
}
function message2(signed5) {
  return joined([signed5.authData, signed5.clientHash]);
}
function readStatement(item, names2) {
  const members = item.map() ?? refuse("attestation_statement");
  const statement2 = {};
  for (const [name3, value] of members.pairs()) {
    const named5 = name3.text();
    if (named5 === void 0 || !names2.includes(named5)) {
      return refuse("attestation_statement");
    }
    switch (named5) {
      case "alg":
        statement2.alg = value.integer()?.toBigInt() ?? refuse("attestation_statement");
        break;
      case "sig":
        statement2.sig = value.bytes() ?? refuse("attestation_statement");
        break;
      case "x5c":
        statement2.x5c = chain(value) ?? refuse("attestation_statement");
        break;
      case "ver":
        statement2.ver = value.text() ?? refuse("attestation_statement");
        break;
      case "certInfo":
        statement2.certInfo = value.bytes() ?? refuse("attestation_statement");
        break;
      default:
        statement2.pubArea = value.bytes() ?? refuse("attestation_statement");
    }
  }
  return statement2;
}
function chain(item) {
  const items = item.array();
  if (items === void 0 || items.length > x509_exports.MOST_CHAIN) {
    return void 0;
  }
  const written6 = items.map((certificate2) => certificate2.bytes());
  const [own, ...above] = written6;
  if (own === void 0 || above.includes(void 0)) {
    return void 0;
  }
  return { own, above };
}
function trustOf(settings, format2, now) {
  return {
    roots: rootsOf(settings, format2),
    unrooted: settings.unrooted,
    keystore: settings.keystore,
    statusList: settings.statusList,
    now
  };
}
async function checked2(verify4, format2, statement2, signed5, settings, now) {
  const root2 = readOr("attestation_statement", () => Document.read(statement2).root());
  if (format2 !== "compound") {
    return single(verify4, format2, root2, signed5, trustOf(settings, format2, now));
  }
  const attested = [];
  for (const [named5, item] of compound(root2, settings)) {
    attested.push(await single(verify4, named5, item, signed5, trustOf(settings, named5, now)));
  }
  return STRENGTH.reduce((strongest, one2) => attested.includes(one2) ? one2 : strongest);
}
function compound(root2, settings) {
  const items = root2.array() ?? refuse("attestation_statement");
  if (items.length < 2 || items.length > MOST_STATEMENTS) {
    return refuse("attestation_statement");
  }
  return items.map((item) => {
    const members = item.map() ?? refuse("attestation_statement");
    let name3;
    let statement2;
    for (const [member2, value] of members.pairs()) {
      switch (member2.text()) {
        case "fmt":
          name3 = value.text();
          break;
        case "attStmt":
          statement2 = value.map() === void 0 ? void 0 : value;
          break;
        default:
          return refuse("attestation_statement");
      }
    }
    if (name3 === void 0 || statement2 === void 0) {
      return refuse("attestation_statement");
    }
    const format2 = FORMATS.find((known) => known === name3) ?? refuse("unsupported_format");
    if (format2 === "compound") {
      return refuse("attestation_statement");
    }
    if (!settings.formats.includes(format2)) {
      return refuse("format_not_allowed");
    }
    return [format2, statement2];
  });
}
async function single(verify4, format2, root2, signed5, trust) {
  switch (format2) {
    // `compound` never comes here, as `checked` takes it apart into statements of other
    // formats, and would hold none of its own.
    case "none":
    case "compound":
      if (root2.map()?.pairs().length !== 0) {
        refuse("attestation_statement");
      }
      return "none";
    case "packed":
      return checkedPacked(verify4, readStatement(root2, ["alg", "sig", "x5c"]), signed5, trust);
    case "tpm":
      return checkedTpm(
        verify4,
        readStatement(root2, ["ver", "alg", "x5c", "sig", "certInfo", "pubArea"]),
        signed5,
        trust
      );
    case "android-key":
      return checkedAndroid(
        verify4,
        readStatement(root2, ["alg", "sig", "x5c"]),
        signed5,
        trust
      );
    case "fido-u2f":
      return checkedU2f(verify4, readStatement(root2, ["sig", "x5c"]), signed5, trust);
    default:
      return checkedApple(verify4, readStatement(root2, ["x5c"]), signed5, trust);
  }
}
function certificates(x5c) {
  const read7 = (bytes4) => {
    try {
      return x509_exports.Certificate.read(bytes4);
    } catch (error) {
      throw new WebAuthnError("certificate", error);
    }
  };
  const own = read7(x5c.own);
  return [own, [own, ...x5c.above.map(read7)]];
}
function sameModel(own, aaguid) {
  const extension2 = own.extension(AAGUID);
  if (extension2 === void 0) {
    return;
  }
  const named5 = reading_exports.whole(extension2.value(), reading_exports.OCTET_STRING);
  if (named5 === void 0 || !same(named5, aaguid)) {
    refuse("aaguid");
  }
}
function aaguidNotCritical(own) {
  return own.extension(AAGUID)?.critical() !== true;
}
function signingAlgorithm(alg, key, sha1 = false) {
  const algorithm = coseAlgorithm(alg);
  if (algorithm === void 0 || !fits(algorithm, key.kind()) || !sha1 && algorithm === "RsaPkcs1Sha1") {
    return refuse("attestation_algorithm");
  }
  return algorithm;
}
async function signedBy3(verify4, algorithm, key, bytes4, signature) {
  if (!await holds4(verify4, algorithm, key, bytes4, signature)) {
    refuse("attestation_signature");
  }
}
async function rooted(verify4, trust, certificates2, dated = true) {
  const check2 = new x509_exports.Check(trust.roots, trust.now);
  try {
    await (dated ? check2 : check2.ignoringTheKeysDates()).verify(verify4, certificates2);
    return "certified";
  } catch (error) {
    const broken = error;
    if (broken.kind !== "no_root") {
      throw new WebAuthnError("chain", broken);
    }
    return trust.unrooted === "allowed" ? "uncertified" : refuse("no_root");
  }
}
async function holds4(verify4, algorithm, key, bytes4, signature) {
  const curve = curveOf(key.kind());
  const fixed = curve === void 0 ? signature : signatureFromDer(curve, signature);
  if (fixed === void 0) {
    return false;
  }
  try {
    return await verify4(algorithm, key, bytes4, fixed);
  } catch (error) {
    if (error instanceof CryptoError) {
      throw new WebAuthnError("unverifiable", error);
    }
    throw error;
  }
}

// packages/ts/webauthn/src/android.ts
var KEY_DESCRIPTION = "1.3.6.1.4.1.11129.2.1.17";
var PURPOSE = 1;
var ALL_APPLICATIONS = 600;
var ORIGIN2 = 702;
var ROOT_OF_TRUST = 704;
var APPLICATION = 709;
var ONCE = [PURPOSE, ALL_APPLICATIONS, ORIGIN2, ROOT_OF_TRUST];
var SOFTWARE = 0;
var VERIFIED = 0;
async function checkedAndroid(verify4, statement2, signed5, trust) {
  const { alg, sig, x5c } = statement2;
  if (alg === void 0 || sig === void 0 || x5c === void 0) {
    return refuse("attestation_statement");
  }
  const [own, chain2] = certificates(x5c);
  const algorithm = signingAlgorithm(alg, own.key());
  if (!own.key().equals(signed5.key.key())) {
    return refuse("attested_key");
  }
  const extension2 = own.extension(KEY_DESCRIPTION);
  const description = extension2 === void 0 ? void 0 : readDescription(extension2.value());
  if (description === void 0 || !same(description.challenge, signed5.clientHash) || description.software.allApplications || description.hardware.allApplications || !madeToSign(description)) {
    return refuse("key_description");
  }
  if (trust.keystore === "hardware" && !inHardware(description)) {
    return refuse("software");
  }
  await signedBy3(verify4, algorithm, own.key(), message2(signed5), sig);
  const list2 = trust.statusList;
  if (list2 !== void 0 && chain2.some((certificate2) => list2.revokes(certificate2))) {
    return refuse("revoked");
  }
  return rooted(verify4, trust, chain2, false);
}
function readDescription(value) {
  const fields2 = new reading_exports.Reader(reading_exports.whole(value, reading_exports.SEQUENCE));
  if (fields2.element(reading_exports.INTEGER) === void 0) {
    return void 0;
  }
  const attested = level(fields2.element(reading_exports.ENUMERATED));
  if (fields2.element(reading_exports.INTEGER) === void 0) {
    return void 0;
  }
  const kept5 = level(fields2.element(reading_exports.ENUMERATED));
  const challenge = fields2.element(reading_exports.OCTET_STRING);
  const unique2 = fields2.element(reading_exports.OCTET_STRING);
  const software = readAuthorizations(fields2.element(reading_exports.SEQUENCE));
  const hardware = readAuthorizations(fields2.element(reading_exports.SEQUENCE));
  if (attested === void 0 || kept5 === void 0 || challenge === void 0 || unique2 === void 0 || software === void 0 || hardware === void 0) {
    return void 0;
  }
  return { attested, kept: kept5, challenge, software, hardware };
}
function madeToSign(description) {
  const lists = [description.software, description.hardware];
  const purposes = lists.flatMap((list2) => list2.purpose === void 0 ? [] : [list2.purpose]);
  return madeByKeystore(description) && purposes.length > 0 && purposes.every(signs2);
}
function madeByKeystore(description) {
  const lists = [description.software, description.hardware];
  const origins = lists.flatMap((list2) => list2.origin === void 0 ? [] : [list2.origin]);
  return origins.length > 0 && origins.every(generated);
}
function generatedInHardware(description) {
  const { origin } = description.hardware;
  return origin !== void 0 && generated(origin);
}
function bootedVerified(description) {
  const root2 = description.hardware.rootOfTrust;
  return root2 !== void 0 && root2.locked && root2.state === VERIFIED;
}
function applications(description) {
  return [...description.software.applications, ...description.hardware.applications];
}
function inHardware(description) {
  const { purpose } = description.hardware;
  return description.attested !== SOFTWARE && description.kept !== SOFTWARE && generatedInHardware(description) && purpose !== void 0 && signs2(purpose);
}
function generated(origin) {
  return origin.length === 1 && origin[0] === 0;
}
function signs2(purposes) {
  const [only] = purposes;
  return purposes.length === 1 && only?.length === 1 && only[0] === 2;
}
function level(content2) {
  const [only] = content2 ?? [];
  return content2?.length === 1 && only !== void 0 && only <= 2 ? only : void 0;
}
function readAuthorizations(content2) {
  const read7 = content2 === void 0 ? void 0 : fieldsOf(content2);
  if (read7 === void 0) {
    return void 0;
  }
  const [fields2, applications2] = read7;
  const [purposed, all2, originated, rooted2] = ONCE.map((number3) => fields2.get(number3));
  const purpose = purposed === void 0 ? void 0 : integers(purposed);
  const origin = reading_exports.whole(originated, reading_exports.INTEGER);
  const rootOfTrust = rooted2 === void 0 ? void 0 : readRootOfTrust(rooted2);
  if (purposed !== void 0 && purpose === void 0 || originated !== void 0 && origin === void 0 || rooted2 !== void 0 && rootOfTrust === void 0 || all2 !== void 0 && reading_exports.whole(all2, reading_exports.NULL) === void 0) {
    return void 0;
  }
  return { purpose, origin, allApplications: all2 !== void 0, rootOfTrust, applications: applications2 };
}
function readRootOfTrust(content2) {
  const fields2 = new reading_exports.Reader(reading_exports.whole(content2, reading_exports.SEQUENCE));
  const key = fields2.element(reading_exports.OCTET_STRING);
  const flag = sole(fields2.element(reading_exports.BOOLEAN));
  const state = sole(fields2.element(reading_exports.ENUMERATED));
  if (key === void 0 || flag === void 0 || state === void 0) {
    return void 0;
  }
  return { locked: flag !== 0, state };
}
function sole(content2) {
  return content2?.length === 1 ? content2[0] : void 0;
}
function fieldsOf(content2) {
  const list2 = new reading_exports.Reader(content2);
  const read7 = /* @__PURE__ */ new Map();
  const applications2 = [];
  while (!list2.empty()) {
    const field2 = list2.any();
    if (field2 === void 0 || reading_exports.tagClass(field2.tag) !== "context" || !reading_exports.tagConstructed(field2.tag)) {
      return void 0;
    }
    const number3 = reading_exports.tagNumber(field2.tag);
    if (ONCE.includes(number3)) {
      if (read7.has(number3)) {
        return void 0;
      }
      read7.set(number3, field2.content);
    }
    if (number3 === APPLICATION) {
      applications2.push(field2.content);
    }
  }
  return [read7, applications2];
}
function integers(bytes4) {
  const set = reading_exports.whole(bytes4, reading_exports.SET);
  if (set === void 0) {
    return void 0;
  }
  const reader = new reading_exports.Reader(set);
  const read7 = [];
  while (!reader.empty()) {
    const integer3 = reader.element(reading_exports.INTEGER);
    if (integer3 === void 0) {
      return void 0;
    }
    read7.push(integer3);
  }
  return read7;
}

// packages/ts/webauthn/src/androidAttest.ts
var ANDROID_ATTESTATION_ROOTS = [
  "MIIFHDCCAwSgAwIBAgIJAPHBcqaZ6vUdMA0GCSqGSIb3DQEBCwUAMBsxGTAXBgNVBAUTEGY5MjAwOWU4NTNiNmIwNDUwHhcNMjIwMzIwMTgwNzQ4WhcNNDIwMzE1MTgwNzQ4WjAbMRkwFwYDVQQFExBmOTIwMDllODUzYjZiMDQ1MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAr7bHgiuxpwHsK7Qui8xUFmOr75gvMsd/dTEDDJdSSxtf6An7xyqpRR90PL2abxM1dEqlXnf2tqw1Ne4Xwl5jlRfdnJLmN0pTy/4lj4/7tv0Sk3iiKkypnEUtR6WfMgH0QZfKHM1+di+y9TFRtv6y//0rb+T+W8a9nsNL/ggjnar86461qO0rOs2cXjp3kOG1FEJ5MVmFmBGtnrKpa73XpXyTqRxB/M0n1n/W9nGqC4FSYa04T6N5RIZGBN2z2MT5IKGbFlbC8UrW0DxW7AYImQQcHtGl/m00QLVWutHQoVJYnFPlXTcHYvASLu+RhhsbDmxMgJJ0mcDpvsC4PjvB+TxywElgS70vE0XmLD+OJtvsBslHZvPBKCOdT0MS+tgSOIfga+z1Z1g7+DVagf7quvmag8jfPioyKvxnK/EgsTUVi2ghzq8wm27ud/mIM7AY2qEORR8Go3TVB4HzWQgpZrt3i5MIlCaY504LzSRiigHCzAPlHws+W0rB5N+er5/2pJKnfBSDiCiFAVtCLOZ7gLiMm0jhO2B6tUXHI/+MRPjy02i59lINMRRev56GKtcd9qO/0kUJWdZTdA2XoS82ixPvZtXQpUpuL12ab+9EaDK8Z4RHJYYfCT3Q5vNAXaiWQ+8PTWm2QgBR/bkwSWc+NpUFgNPN9PvQi8WEg5UmAGMCAwEAAaNjMGEwHQYDVR0OBBYEFDZh4QB8iAUJUYtEbEf/GkzJ6k8SMB8GA1UdIwQYMBaAFDZh4QB8iAUJUYtEbEf/GkzJ6k8SMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQDAgIEMA0GCSqGSIb3DQEBCwUAA4ICAQB8cMqTllHc8U+qCrOlg3H7174lmaCsbo/bJ0C17JEgMLb4kvrqsXZs01U3mB/qABg/1t5Pd5AORHARs1hhqGICW/nKMav574f9rZN4PC2ZlufGXb7sIdJpGiO9ctRhiLuYuly10JccUZGEHpHSYM2GtkgYbZba6lsCPYAAP83cyDV+1aOkTf1RCp/lM0PKvmxYN10RYsK631jrleGdcdkxoSK//mSQbgcWnmAEZrzHoF1/0gso1HZgIn0YLzVhLSA/iXCX4QT2h3J5z3znluKG1nv8NQdxei2DIIhASWfu804CA96cQKTTlaae2fweqXjdN1/v2nqOhngNyz1361mFmr4XmaKH/ItTwOe72NI9ZcwS1lVaCvsIkTDCEXdm9rCNPAY10iTunIHFXRh+7KPzlHGewCq/8TOohBRn0/NNfh7uRslOSZ/xKbN9tMBtw37Z8d2vvnXq/YWdsm1+JLVwn6yYD/yacNJBlwpddla8eaVMjsF6nBnIgQOf9zKSe06nSTqvgwUHosgOECZJZ1EuzbH4yswbt02tKtKEFhx+v+OTge/06V+jGsqTWLsfrOCNLuA8H++z+pUENmpqnnHovaI47gC+TNpkgYGkkBT6B/m/U01BuOBBTzhIlMEZq9qkDWuM2cA5kW5V3FJUcfHnw1IdYIg2Wxg7yHcQZemFQg==",
  "MIICIjCCAaigAwIBAgIRAISp0Cl7DrWK5/8OgN52BgUwCgYIKoZIzj0EAwMwUjEcMBoGA1UEAwwTS2V5IEF0dGVzdGF0aW9uIENBMTEQMA4GA1UECwwHQW5kcm9pZDETMBEGA1UECgwKR29vZ2xlIExMQzELMAkGA1UEBhMCVVMwHhcNMjUwNzE3MjIzMjE4WhcNMzUwNzE1MjIzMjE4WjBSMRwwGgYDVQQDDBNLZXkgQXR0ZXN0YXRpb24gQ0ExMRAwDgYDVQQLDAdBbmRyb2lkMRMwEQYDVQQKDApHb29nbGUgTExDMQswCQYDVQQGEwJVUzB2MBAGByqGSM49AgEGBSuBBAAiA2IABCPaI3FO3z5bBQo8cuiEas4HjqCtG/mLFfRT0MsIssPBEEU5Cfbt6sH5yOAxqEi5QagpU1yX4HwnGb7OtBYpDTB57uH5Eczm34A5FNijV3s0/f0UPl7zbJcTx6xwqMIRq6NCMEAwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAQYwHQYDVR0OBBYEFFIyuyz7RkOb3NaBqQ5lZuA0QepAMAoGCCqGSM49BAMDA2gAMGUCMETfjPO/HwqReR2CS7p0ZWoD/LHs6hDi422opifHEUaYLxwGlT9SLdjkVpz0UUOR5wIxAIoGyxGKRHVTpqpGRFiJtQEOOTp/+s1GcxeYuR2zh/80lQyu9vAFCj6E4AXc+osmRg=="
];
var SECURITY_LEVELS = [
  "software",
  "trusted_environment",
  "strong_box"
];
var MEMBERS2 = /* @__PURE__ */ new Set([
  "apps",
  "security_level",
  "trust_unlocked_or_unverified_devices",
  "roots",
  "status_list"
]);
var TRUSTING = "trust_unlocked_or_unverified_devices";
var APP_MEMBERS = /* @__PURE__ */ new Set(["package", "signatures"]);
var AndroidAttest = class _AndroidAttest {
  #apps;
  #securityLevel;
  #trusting;
  #roots;
  #statusList;
  constructor(apps, securityLevel, trusting, roots2, statusList) {
    this.#apps = apps;
    this.#securityLevel = securityLevel;
    this.#trusting = trusting;
    this.#roots = roots2;
    this.#statusList = statusList;
  }
  /**
   * The check `configuration` describes, with the trusted environment or above, a phone locked and
   * booted verified alone, Google's roots and no status list where it names none. Each value is read as what it is, since a caller in
   * JavaScript may hand over any: one not of its type, or a security level not one there is, is
   * refused as `configuration`. It then throws a `WebAuthnError` of the first that does not hold:
   * `android_apps`, no app, or one whose package name is not one, with no signature, a signature
   * not of 32 bytes or one twice, or two of one package; and `roots`, roots given and none, or one
   * given twice. Every list is copied and frozen.
   */
  static of(configuration) {
    const apps = Object.freeze(list(configuration.apps).map(app));
    const securityLevel = securityLevelOf(configuration.securityLevel ?? "trusted_environment");
    const trusting = configuration.trustUnlockedOrUnverifiedDevices ?? false;
    if (typeof trusting !== "boolean") {
      return refuse("configuration");
    }
    const roots2 = Object.freeze(
      configuration.roots === void 0 ? ANDROID_ATTESTATION_ROOTS.map(root) : list(configuration.roots).map(certificate)
    );
    const statusList = configuration.statusList;
    if (statusList !== void 0 && !(statusList instanceof StatusList)) {
      return refuse("configuration");
    }
    const packages = apps.map((one2) => one2.package);
    if (apps.length === 0 || !apps.every(holds5) || !listedOnce(packages, () => true)) {
      refuse("android_apps");
    }
    if (roots2.length === 0 || !rootsOnce(roots2)) {
      refuse("roots");
    }
    return new _AndroidAttest(apps, securityLevel, trusting, roots2, statusList);
  }
  /**
   * The check a configuration's JSON describes, as the Rust crate reads it: an object with `apps`,
   * a list of objects of a `package` and its `signatures`, each the SHA-256 of a certificate in
   * base64url, and, each where the default is not wanted, `security_level`, its name,
   * `trust_unlocked_or_unverified_devices`, `true` or `false`, `roots`, a list of certificates in
   * DER, each in base64 with its padding, and `status_list`, Google's status list as it serves it. It throws a `WebAuthnError` of `configuration` where the JSON is
   * longer than {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its
   * type or the security level is not one there is; of `android_apps` where a signature is not 32
   * bytes in base64url; of `roots` where a root is not a certificate in base64; of `status_list`
   * where the status list is not one; and as {@link AndroidAttest.of} refuses.
   */
  static fromJson(json) {
    const members = JsonObject.read(
      typeof json === "string" ? utf8(json) : json,
      MOST_CONFIGURATION_BYTES,
      "configuration"
    );
    if (members.names().some((name3) => !MEMBERS2.has(name3))) {
      return members.refuse();
    }
    const apps = members.list("apps").map((value) => appOf(JsonObject.of(value, "configuration")));
    const level2 = members.value("security_level");
    const trusting = members.value(TRUSTING) === void 0 ? void 0 : members.flag(TRUSTING);
    const written6 = members.value("roots");
    const listed2 = members.value("status_list");
    return _AndroidAttest.of({
      apps,
      ...level2 === void 0 ? {} : { securityLevel: securityLevelOf(level2) },
      ...trusting === void 0 ? {} : { trustUnlockedOrUnverifiedDevices: trusting },
      ...written6 === void 0 ? {} : { roots: texts(written6).map(root) },
      ...listed2 === void 0 ? {} : { statusList: StatusList.of(listed2) }
    });
  }
  /** The apps it takes. */
  apps() {
    return this.#apps;
  }
  /** The least security level it takes. */
  securityLevel() {
    return this.#securityLevel;
  }
  /** Whether it trusts a phone whose bootloader is unlocked or that did not boot verified. */
  trustsUnlockedOrUnverifiedDevices() {
    return this.#trusting;
  }
  /** The roots a chain is checked to. */
  roots() {
    return this.#roots;
  }
  /** Google's status list, where it was given one. */
  statusList() {
    return this.#statusList;
  }
  /**
   * Checks `chain`, the certificates' DER the keystore answered for a key made with `challenge`,
   * the key's own first, at `now`, and answers the key and what was said of it. It is refused by
   * the first check it fails, in this order: the chain holds 1 to `MOST_CHAIN` certificates
   * (`chain`), each read (`certificate`); the first carries a description, which names the app
   * once at the most, names `challenge`, lets no other app use the key and says the keystore made
   * it (`key_description`); the key is kept at the security level taken or above
   * (`security_level`); above software, unless the check trusts an unlocked or unverified phone,
   * the secure hardware says the phone's bootloader is locked and it booted verified
   * (`root_of_trust`); the app is one taken (`android_app`); no certificate is on the status list
   * (`revoked`); and the chain reaches a root (`chain`, `no_root`). It rejects with a
   * `WebAuthnError` of that check.
   */
  async attest(chain2, challenge, now, verify4 = verify) {
    const [first2, ...rest] = chain2;
    if (first2 === void 0) {
      throw new WebAuthnError("chain", new x509_exports.ChainError("empty"));
    }
    if (chain2.length > x509_exports.MOST_CHAIN) {
      throw new WebAuthnError("chain", new x509_exports.ChainError("too_long"));
    }
    const x5c = {
      own: Uint8Array.from(first2),
      above: rest.map((certificate2) => Uint8Array.from(certificate2))
    };
    const [own, certified] = certificates(x5c);
    const extension2 = own.extension(KEY_DESCRIPTION);
    const description = (extension2 === void 0 ? void 0 : readDescription(extension2.value())) ?? refuse("key_description");
    const named5 = applications(description);
    if (named5.length > 1) {
      return refuse("key_description");
    }
    const [field2] = named5;
    const application = field2 === void 0 ? void 0 : readApplication(field2) ?? refuse("key_description");
    if (!same(description.challenge, challenge) || description.software.allApplications || description.hardware.allApplications || !madeByKeystore(description)) {
      return refuse("key_description");
    }
    const level2 = numbered3(Math.min(description.attested, description.kept));
    const guarded = this.#securityLevel === "software" || generatedInHardware(description);
    if (rank(level2) < rank(this.#securityLevel) || !guarded) {
      return refuse("security_level");
    }
    const vouched = this.#securityLevel === "software" || this.#trusting || bootedVerified(description);
    if (!vouched) {
      return refuse("root_of_trust");
    }
    const [taken5] = application === void 0 ? [] : this.#apps.flatMap((app3) => {
      const version2 = versionOf(application, app3);
      return version2 === void 0 ? [] : [[app3, version2]];
    });
    if (taken5 === void 0) {
      return refuse("android_app");
    }
    const [app2, version] = taken5;
    const listed2 = this.#statusList;
    if (listed2 !== void 0 && certified.some((certificate2) => listed2.revokes(certificate2))) {
      return refuse("revoked");
    }
    const trust = {
      roots: this.#roots,
      unrooted: "refused",
      keystore: "hardware",
      statusList: void 0,
      now
    };
    await rooted(verify4, trust, certified, false);
    return {
      key: own.key(),
      package: app2.package,
      version,
      securityLevel: level2
    };
  }
};
function numbered3(level2) {
  if (level2 === 0) {
    return "software";
  }
  return level2 === 1 ? "trusted_environment" : "strong_box";
}
function rank(level2) {
  return SECURITY_LEVELS.indexOf(level2);
}
function securityLevelOf(value) {
  return SECURITY_LEVELS.find((one2) => one2 === value) ?? refuse("configuration");
}
function app(value) {
  const { package: named5, signatures } = value ?? {};
  if (typeof named5 !== "string") {
    return refuse("configuration");
  }
  const copied2 = list(signatures).map(
    (signature) => signature instanceof Uint8Array ? Uint8Array.from(signature) : refuse("configuration")
  );
  return Object.freeze({ package: named5, signatures: Object.freeze(copied2) });
}
function appOf(members) {
  if (members.names().some((name3) => !APP_MEMBERS.has(name3))) {
    return members.refuse();
  }
  const named5 = members.text("package");
  const signatures = texts(members.list("signatures")).map(
    (signature) => fromBase64url(signature) ?? refuse("android_apps")
  );
  if (signatures.some((signature) => signature.length !== 32)) {
    return refuse("android_apps");
  }
  return { package: named5, signatures };
}
function holds5(app2) {
  const { signatures } = app2;
  const parts2 = app2.package.split(".");
  return parts2.length >= 2 && parts2.every((part) => /^[A-Za-z]\w*$/u.test(part)) && signatures.length > 0 && signatures.every((signature) => signature.length === 32) && signatures.every(
    (signature, at3) => !signatures.slice(0, at3).some((other) => same(other, signature))
  );
}
function readApplication(field2) {
  const fields2 = new reading_exports.Reader(reading_exports.whole(reading_exports.whole(field2, reading_exports.OCTET_STRING), reading_exports.SEQUENCE));
  const infos = fields2.element(reading_exports.SET);
  const signed5 = fields2.element(reading_exports.SET);
  if (signed5 === void 0 || !fields2.empty()) {
    return void 0;
  }
  const packages = [];
  const reader = new reading_exports.Reader(infos);
  while (!reader.empty()) {
    const info = new reading_exports.Reader(reader.element(reading_exports.SEQUENCE));
    const name3 = info.element(reading_exports.OCTET_STRING);
    const version = versionCode(info.element(reading_exports.INTEGER));
    if (name3 === void 0 || version === void 0 || !info.empty()) {
      return void 0;
    }
    packages.push([name3, version]);
  }
  const digests = [];
  const set = new reading_exports.Reader(signed5);
  while (!set.empty()) {
    const digest = set.element(reading_exports.OCTET_STRING);
    if (digest === void 0) {
      return void 0;
    }
    digests.push(digest);
  }
  return { packages, digests };
}
function versionOf(application, app2) {
  const name3 = utf8(app2.package);
  const found = application.packages.find(([named5]) => same(named5, name3));
  const signed5 = application.digests.length > 0 && application.digests.every(
    (digest) => app2.signatures.some((signature) => same(signature, digest))
  );
  return found !== void 0 && signed5 ? found[1] : void 0;
}
function versionCode(content2) {
  const [first2] = content2 ?? [];
  if (content2 === void 0 || first2 === void 0 || content2.length > 8) {
    return void 0;
  }
  const value = content2.reduce((sum, byte) => sum << 8n | BigInt(byte), 0n);
  return (first2 & 128) === 0 ? value : value - (1n << BigInt(content2.length * 8));
}

// packages/ts/webauthn/src/appKey.ts
var ENVIRONMENTS = ["production", "development"];
var U322 = [0n, 0xffffffffn];
function isAppId(appId) {
  return utf8(appId).length <= MOST_APP_ID_BYTES && /^[A-Z0-9]{10}\.[A-Za-z0-9-](?:[A-Za-z0-9.-]*[A-Za-z0-9-])?$/u.test(appId) && !appId.includes("..");
}
var AppKey = class _AppKey {
  /** The key's id, which the app names it by: the SHA-256 of its point. */
  keyId;
  /** The key, a P-256 point uncompressed. */
  point;
  /** The key, which checks its assertions. */
  publicKey;
  /** The App ID of the app it was attested for. */
  appId;
  /** The environment it was attested in. */
  environment;
  /** The counter, as its last assertion left it, or 0 before any. */
  counter;
  /** @internal */
  constructor(point, publicKey, appId, environment2, counter) {
    this.keyId = sha256(point);
    this.point = point;
    this.publicKey = publicKey;
    this.appId = appId;
    this.environment = environment2;
    this.counter = counter;
  }
  /** The same key, its counter at `counter`. @internal */
  counted(counter) {
    return new _AppKey(this.point, this.publicKey, this.appId, this.environment, counter);
  }
  /** The key as JSON: an object of its members by name, in the order of their names. */
  toJson() {
    return JSON.stringify({
      app_id: this.appId,
      counter: this.counter,
      environment: this.environment,
      key: base64url(this.point),
      key_id: base64url(this.keyId)
    });
  }
  /**
   * The key {@link AppKey.toJson} wrote. A member it does not write is passed over. It throws a
   * `WebAuthnError` of `app_key` where the JSON is longer than {@link MOST_RECORD_BYTES}, lacks a
   * member or holds one that is not of its type, its App ID is not one, its environment is not one
   * there is, its key is not a P-256 point written uncompressed, or its id is not the SHA-256 of
   * that point.
   */
  static fromJson(json) {
    const members = JsonObject.read(
      typeof json === "string" ? utf8(json) : json,
      MOST_RECORD_BYTES,
      "app_key"
    );
    const appId = members.text("app_id");
    const counter = Number(members.integer("counter", U322));
    const environment2 = ENVIRONMENTS.find((name3) => name3 === members.text("environment")) ?? members.refuse();
    const point = members.bytes("key");
    const publicKey = readOr("app_key", () => PublicKey.ec("P-256", point));
    const keyId2 = members.bytes("key_id");
    if (!isAppId(appId) || !same(keyId2, sha256(point))) {
      members.refuse();
    }
    return new _AppKey(point, publicKey, appId, environment2, counter);
  }
};

// packages/ts/webauthn/src/authData.ts
var UP = 1;
var UV = 4;
var BE = 8;
var BS = 16;
var AT = 64;
var ED = 128;
var EXTENSION_LIMITS = new Limits3(MOST_EXTENSION_BYTES, 3, 64);
var AuthenticatorData = class _AuthenticatorData {
  /** The SHA-256 of the relying party's id it was made for. */
  rpIdHash;
  /** Whether the authenticator saw the user present. */
  userPresent;
  /** Whether the authenticator verified the user. */
  userVerified;
  /** Whether the passkey can be backed up. */
  backupEligible;
  /** Whether the passkey is backed up. */
  backupState;
  /** The signature counter, 0 where the authenticator counts nothing. */
  signCount;
  /** The passkey the authenticator made, where the data attests one. */
  attested;
  /** The extensions, a CBOR map, where the authenticator answered any. */
  extensions;
  /** Each extension as its name and its value, read once with the data. */
  #named;
  constructor(rpIdHash, flags, signCount, attested, extensions) {
    this.rpIdHash = rpIdHash;
    this.userPresent = (flags & UP) !== 0;
    this.userVerified = (flags & UV) !== 0;
    this.backupEligible = (flags & BE) !== 0;
    this.backupState = (flags & BS) !== 0;
    this.signCount = signCount;
    this.attested = attested;
    this.extensions = extensions?.bytes;
    this.#named = extensions?.pairs ?? [];
  }
  /** Each extension as its name, a text, and its value, none where there are none. @internal */
  named() {
    return this.#named;
  }
  /**
   * The authenticator data `bytes` hold. It throws a `WebAuthnError` of `authenticator_data`
   * where they are shorter than their fixed part, the attested data or the extensions are not
   * written as their flags say, or something follows them.
   */
  static read(given2) {
    return _AuthenticatorData.#reading(given2, false);
  }
  /**
   * The authenticator data App Attest writes in `given`, read as {@link AuthenticatorData.read}
   * reads one, but for its extensions: App Attest writes them after the attested data without
   * the flag that says they follow, so whatever follows is read as them. @internal
   */
  static readUnflagged(given2) {
    return _AuthenticatorData.#reading(given2, true);
  }
  /** The data `given` holds, its extensions read wherever bytes follow where `unflagged` says so. */
  static #reading(given2, unflagged) {
    const reader = new ByteReader(Uint8Array.from(given2), () => refuse("authenticator_data"));
    const rpIdHash = reader.take(32);
    const flags = reader.byte();
    const signCount = reader.u32();
    const attested = (flags & AT) === 0 ? void 0 : readAttested(reader);
    const follow = (flags & ED) !== 0 || unflagged && reader.left().length > 0;
    const extensions = follow ? readExtensions(reader) : void 0;
    reader.end();
    return new _AuthenticatorData(rpIdHash, flags, signCount, attested, extensions);
  }
};
function readAttested(reader) {
  const aaguid = reader.take(16);
  const id = reader.countedU16();
  const length = readOr(
    "authenticator_data",
    () => Document.readPrefix(reader.left(), COSE_KEY_LIMITS).length()
  );
  return { aaguid, id, key: reader.take(length) };
}
function readExtensions(reader) {
  const bytes4 = reader.take(reader.left().length);
  const root2 = readOr("authenticator_data", () => Document.read(bytes4, EXTENSION_LIMITS).root());
  const pairs = root2.map()?.pairs();
  return pairs?.every(([name3]) => name3.text() !== void 0) === true ? { bytes: bytes4, pairs } : reader.refuse();
}

// packages/ts/webauthn/src/appAttest.ts
var APP_ATTESTATION_ROOT = "MIICITCCAaegAwIBAgIQC/O+DvHN0uD7jG5yH2IXmDAKBggqhkjOPQQDAzBSMSYwJAYDVQQDDB1BcHBsZSBBcHAgQXR0ZXN0YXRpb24gUm9vdCBDQTETMBEGA1UECgwKQXBwbGUgSW5jLjETMBEGA1UECAwKQ2FsaWZvcm5pYTAeFw0yMDAzMTgxODMyNTNaFw00NTAzMTUwMDAwMDBaMFIxJjAkBgNVBAMMHUFwcGxlIEFwcCBBdHRlc3RhdGlvbiBSb290IENBMRMwEQYDVQQKDApBcHBsZSBJbmMuMRMwEQYDVQQIDApDYWxpZm9ybmlhMHYwEAYHKoZIzj0CAQYFK4EEACIDYgAERTHhmLW07ATaFQIEVwTtT4dyctdhNbJhFs/Ii2FdCgAHGbpphY3+d8qjuDngIN3WVhQUBHAoMeQ/cLiP1sOUtgjqK9auYen1mMEvRq9Sk3Jm5X8U62H+xTD3FE9TgS41o0IwQDAPBgNVHRMBAf8EBTADAQH/MB0GA1UdDgQWBBSskRBTM72+aEH/pwyp5frq5eWKoTAOBgNVHQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwMDaAAwZQIwQgFGnByvsiVbpTKwSga0kP0e8EeDS4+sQmTvb7vn53O5+FRXgeLhpJ06ysC5PrOyAjEAp5U4xDgEgllF7En3VcE3iexZZtKeYnpqtijVoyFraWVIyd/dganmrduC1bmTBGwD";
var FORMAT = "apple-appattest";
var CATEGORY = "apple_validation_category_01";
var APP_VERSION = "apple_bundle_version_01";
var MEMBERS3 = /* @__PURE__ */ new Set(["app_ids", "environments", "roots"]);
var AAGUIDS = {
  production: utf8("appattest\0\0\0\0\0\0\0"),
  development: utf8("appattestdevelop")
};
var AppAttest = class _AppAttest {
  #appIds;
  #environments;
  #roots;
  constructor(appIds, environments, roots2) {
    this.#appIds = appIds;
    this.#environments = environments;
    this.#roots = roots2;
  }
  /**
   * The check `configuration` describes, with production alone and Apple's root where it names
   * none. Each value is read as what it is, since a caller in JavaScript may hand over any: one
   * not of its type, or an environment not one there is, is refused as `configuration`. It then
   * throws a `WebAuthnError` of the first that does not hold: `app_id`, no App ID, or one not a
   * Team ID, a dot and a bundle ID or given twice; `configuration`, no environment, or one given
   * twice; and `roots`, roots given and none, or one given twice. Every list is copied and frozen.
   */
  static of(configuration) {
    const appIds = Object.freeze(texts(configuration.appIds));
    const environments = Object.freeze(
      list(configuration.environments ?? ["production"]).map(environment)
    );
    const roots2 = Object.freeze(
      configuration.roots === void 0 ? [root(APP_ATTESTATION_ROOT)] : list(configuration.roots).map(certificate)
    );
    if (appIds.length === 0 || !listedOnce(appIds, isAppId)) {
      refuse("app_id");
    }
    if (environments.length === 0 || !listedOnce(environments, () => true)) {
      refuse("configuration");
    }
    if (roots2.length === 0 || !rootsOnce(roots2)) {
      refuse("roots");
    }
    return new _AppAttest(appIds, environments, roots2);
  }
  /**
   * The check a configuration's JSON describes, as the Rust crate reads it: an object with
   * `app_ids`, a list of App IDs, and, each where the default is not wanted, `environments`, a
   * list of their names, and `roots`, a list of certificates in DER, each in base64 with its
   * padding. It throws a `WebAuthnError` of `configuration` where the JSON is longer than
   * {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its type or an
   * environment is not one there is; of `roots` where a root is not a certificate in base64; and
   * as {@link AppAttest.of} refuses.
   */
  static fromJson(json) {
    const members = JsonObject.read(
      typeof json === "string" ? utf8(json) : json,
      MOST_CONFIGURATION_BYTES,
      "configuration"
    );
    if (members.names().some((name3) => !MEMBERS3.has(name3))) {
      return members.refuse();
    }
    const appIds = texts(members.list("app_ids"));
    const named5 = members.value("environments");
    const environments = named5 === void 0 ? void 0 : texts(named5).map(environment);
    const written6 = members.value("roots");
    const roots2 = written6 === void 0 ? void 0 : texts(written6).map(root);
    return _AppAttest.of({
      appIds,
      ...environments === void 0 ? {} : { environments },
      ...roots2 === void 0 ? {} : { roots: roots2 }
    });
  }
  /** The App IDs of the apps it takes. */
  appIds() {
    return this.#appIds;
  }
  /** The environments it takes. */
  environments() {
    return this.#environments;
  }
  /** The roots a chain is checked to. */
  roots() {
    return this.#roots;
  }
  /**
   * Checks `attestation`, the attestation object an app's `attestKey(_:clientDataHash:)` made of
   * the key whose id is `keyId` over `clientDataHash`, at `now`, and answers the key. It is read
   * before it is checked: the attestation object (`attestation_object`) of the format
   * `apple-appattest` (`unsupported_format`), its statement of `x5c` and `receipt` alone
   * (`attestation_statement`), and its authenticator data, which attests a key
   * (`authenticator_data`). It is then checked in Apple's order: the certificates are read
   * (`certificate`) and are a chain to the roots (`chain`, `no_root`); the certificate names the
   * nonce (`nonce`); its key is the key id's (`key_id`); the data is of an App ID taken
   * (`rp_id_hash`); its counter is 0 (`counter`); its environment is taken (`environment`); and
   * its credential id is the key id (`key_id`). It rejects with a `WebAuthnError` of the first
   * check that fails; a verifier that would not check a certificate's signature leaves the chain
   * unchecked, so it is refused as `chain`.
   */
  async attest(keyId2, attestation, clientDataHash, now, verify4 = verify) {
    const object2 = readAttestationObject(Uint8Array.from(attestation));
    if (object2.format !== FORMAT) {
      return refuse("unsupported_format");
    }
    const [x5c, receipt] = statement(object2.statement);
    const data = AuthenticatorData.readUnflagged(object2.authData);
    const attested = data.attested ?? refuse("authenticator_data");
    const launched = launchedBy(data.named());
    const [credential, chained2] = certificates(x5c);
    const trust = {
      roots: this.#roots,
      unrooted: "refused",
      keystore: "hardware",
      statusList: void 0,
      now
    };
    await rooted(verify4, trust, chained2);
    const expected = sha256(joined([object2.authData, Uint8Array.from(clientDataHash)]));
    const extension2 = credential.extension(NONCE);
    const named5 = extension2 === void 0 ? void 0 : nonce(extension2.value());
    if (named5 === void 0 || !same(named5, expected)) {
      return refuse("nonce");
    }
    const material = credential.key().material();
    if (material.kind !== "ec" || material.curve !== "P-256") {
      return refuse("key_id");
    }
    if (!same(sha256(material.point), keyId2)) {
      return refuse("key_id");
    }
    const appId = this.#appIds.find((one2) => same(data.rpIdHash, sha256(utf8(one2)))) ?? refuse("rp_id_hash");
    if (data.signCount !== 0) {
      return refuse("counter");
    }
    const environment2 = this.#environments.find((one2) => same(AAGUIDS[one2], attested.aaguid)) ?? refuse("environment");
    if (!same(attested.id, keyId2)) {
      return refuse("key_id");
    }
    return {
      key: new AppKey(material.point, credential.key(), appId, environment2, 0),
      receipt,
      ...launched
    };
  }
  /**
   * Checks `assertion`, what an app's `generateAssertion(_:clientDataHash:)` made with `key` over
   * `clientDataHash`, and answers the key with its counter brought up to date. It is refused by
   * the first check it fails, in this order: the assertion is a CBOR map of `signature` and
   * `authenticatorData`, each bytes, and nothing else (`assertion`); the authenticator data
   * attests no key (`authenticator_data`); the signature holds (`signature`); the data is of the
   * key's App ID, which this check takes (`rp_id_hash`); the key's environment is taken
   * (`environment`); and the counter went up (`counter`). It rejects with a `WebAuthnError` of
   * that check, and of `unverifiable` where the verifier would not check the signature.
   */
  async assert(key, assertion, clientDataHash, verify4 = verify) {
    const [signature, authData] = readAssertion(Uint8Array.from(assertion));
    const data = AuthenticatorData.readUnflagged(authData);
    if (data.attested !== void 0) {
      return refuse("authenticator_data");
    }
    const launched = launchedBy(data.named());
    const signed5 = sha256(joined([authData, Uint8Array.from(clientDataHash)]));
    if (!await holds4(verify4, "EcdsaP256Sha256", key.publicKey, signed5, signature)) {
      return refuse("signature");
    }
    if (!this.#appIds.includes(key.appId) || !same(data.rpIdHash, sha256(utf8(key.appId)))) {
      return refuse("rp_id_hash");
    }
    if (!this.#environments.includes(key.environment)) {
      return refuse("environment");
    }
    if (data.signCount <= key.counter) {
      return refuse("counter");
    }
    return { key: key.counted(data.signCount), ...launched };
  }
};
function launchedBy(extensions) {
  let validationCategory;
  let bundleVersion;
  for (const [name3, value] of extensions) {
    const named5 = name3.text();
    if (named5 === CATEGORY) {
      const bytes4 = value.bytes();
      if (bytes4?.length !== 4) {
        return refuse("authenticator_data");
      }
      validationCategory = new DataView(bytes4.buffer, bytes4.byteOffset).getUint32(0, true);
    } else if (named5 === APP_VERSION) {
      bundleVersion = value.text() ?? refuse("authenticator_data");
    }
  }
  return { validationCategory, bundleVersion };
}
function statement(written6) {
  const item = readOr("attestation_statement", () => Document.read(written6).root());
  const members = item.map() ?? refuse("attestation_statement");
  let x5c;
  let receipt;
  for (const [name3, value] of members.pairs()) {
    const named5 = name3.text();
    if (named5 === "x5c") {
      x5c = chain(value) ?? refuse("attestation_statement");
    } else if (named5 === "receipt") {
      receipt = value.bytes() ?? refuse("attestation_statement");
    } else {
      return refuse("attestation_statement");
    }
  }
  return x5c === void 0 || receipt === void 0 ? refuse("attestation_statement") : [x5c, receipt];
}
function readAssertion(assertion) {
  const item = readOr("assertion", () => Document.read(assertion).root());
  const members = item.map() ?? refuse("assertion");
  let signature;
  let authData;
  for (const [name3, value] of members.pairs()) {
    const named5 = name3.text();
    if (named5 === "signature") {
      signature = value.bytes();
    } else if (named5 === "authenticatorData") {
      authData = value.bytes();
    } else {
      return refuse("assertion");
    }
  }
  return signature === void 0 || authData === void 0 ? refuse("assertion") : [signature, authData];
}
function environment(value) {
  return ENVIRONMENTS.find((one2) => one2 === value) ?? refuse("configuration");
}

// packages/ts/webauthn/src/ceremony.ts
var Ceremony = class {
  #challenge;
  #issued;
  #stage;
  /** @internal */
  constructor(challenge, issued, stage) {
    this.#challenge = challenge;
    this.#issued = issued;
    this.#stage = stage;
  }
  /** Whether it registers a passkey, and not asks for one. */
  isRegistration() {
    return "user" in this.#stage;
  }
  /** When its challenge was issued, in seconds since 1970. */
  issued() {
    return this.#issued;
  }
  /** Its challenge. @internal */
  challenge() {
    return this.#challenge;
  }
  /** The handle of the user it registers a passkey for, where it does. @internal */
  user() {
    return "user" in this.#stage ? this.#stage.user : void 0;
  }
  /** The passkeys it allows, where it asks for one; none where any is taken. @internal */
  allowed() {
    return "allowed" in this.#stage ? this.#stage.allowed : void 0;
  }
  /**
   * Throws `expired` where its challenge does not stand at `now`: up to `lifetime` seconds after
   * it was issued, the last of them included, and from {@link MOST_SKEW} seconds before. @internal
   */
  stands(lifetime, now) {
    const second2 = seconds(now);
    if (this.#issued > second2 + MOST_SKEW || second2 > this.#issued + lifetime) {
      refuse("expired");
    }
  }
  /** The ceremony as JSON: an object of its members by name, in the order of their names. */
  toJson() {
    const challenge = base64url(this.#challenge);
    const stage = this.#stage;
    return "user" in stage ? JSON.stringify({
      challenge,
      issued: this.#issued,
      type: "registration",
      user: base64url(stage.user)
    }) : JSON.stringify({
      allowed: stage.allowed.map((id) => base64url(id)),
      challenge,
      issued: this.#issued,
      type: "authentication"
    });
  }
  /**
   * The ceremony {@link Ceremony.toJson} wrote. A member it does not write is passed over. It
   * throws a `WebAuthnError` of `ceremony` where the JSON is longer than
   * {@link MOST_CEREMONY_BYTES}, lacks a member or holds one that is not of its type: `issued` is
   * an integer, written with no fraction and no exponent, of a second a timestamp holds.
   */
  static fromJson(json) {
    return read4(typeof json === "string" ? utf8(json) : json);
  }
  /** It is shown by when it was issued and which ceremony it is, not by its challenge. */
  toString() {
    return `Ceremony { registration: ${String(this.isRegistration())}, issued: ${String(this.#issued)}, .. }`;
  }
};
var TIMESTAMPS = [
  BigInt(EARLIEST_TIMESTAMP),
  BigInt(LATEST_TIMESTAMP)
];
function seconds(now) {
  const second2 = secondsOf(now);
  if (second2 === void 0) {
    throw new RangeError(`${String(now)} is no moment a timestamp holds`);
  }
  return second2;
}
function read4(json) {
  const members = JsonObject.read(json, MOST_CEREMONY_BYTES, "ceremony");
  const challenge = members.bytes("challenge", FEWEST_CHALLENGE_BYTES, MOST_CHALLENGE_BYTES);
  const issued = Number(members.integer("issued", TIMESTAMPS));
  switch (members.text("type")) {
    case "registration":
      return new Ceremony(challenge, issued, {
        user: members.bytes("user", 1, MOST_USER_BYTES)
      });
    case "authentication": {
      const listed2 = members.list("allowed");
      if (listed2.length > MOST_LISTED) {
        members.refuse();
      }
      return new Ceremony(challenge, issued, {
        allowed: listed2.map((id) => bytesOf(id, "ceremony", 1, MOST_ID_BYTES))
      });
    }
    default:
      return members.refuse();
  }
}
var Begun = class {
  #options;
  #ceremony;
  /** @internal */
  constructor(options, ceremony) {
    this.#options = options;
    this.#ceremony = ceremony;
  }
  /** The options as JSON, as `parseCreationOptionsFromJSON()` or `parseRequestOptionsFromJSON()` reads them. */
  options() {
    return this.#options;
  }
  /** The ceremony to keep. */
  ceremony() {
    return this.#ceremony;
  }
  /** It is shown by its ceremony alone. */
  toString() {
    return `Begun { ceremony: ${this.#ceremony.toString()}, .. }`;
  }
};
function beginRegistration(settings, now, user, excluded, random = HOST_RANDOM) {
  const issued = seconds(now);
  if (user.id.length === 0 || user.id.length > MOST_USER_BYTES || user.name.length === 0 || utf8(user.name).length > MOST_NAME_BYTES2 || utf8(user.displayName).length > MOST_NAME_BYTES2) {
    refuse("user");
  }
  const challenge = drawn4(random, excluded.length);
  const options = {
    // Unless an attestation's chain is checked, the browser is asked to hand none over, which
    // spares the person the question whether to tell the relying party what their
    // authenticator is.
    attestation: wantsChains(settings) ? "direct" : "none",
    authenticatorSelection: {
      requireResidentKey: settings.discoverable === "required",
      residentKey: settings.discoverable,
      userVerification: settings.userVerification
    },
    challenge: base64url(challenge),
    excludeCredentials: excluded.map(descriptor),
    extensions: { credProps: true },
    pubKeyCredParams: settings.algorithms.map((alg) => ({ alg, type: "public-key" })),
    rp: { id: settings.id, name: settings.name },
    timeout: settings.lifetime * 1e3,
    user: { displayName: user.displayName, id: base64url(user.id), name: user.name }
  };
  return new Begun(
    JSON.stringify(options),
    new Ceremony(challenge, issued, { user: Uint8Array.from(user.id) })
  );
}
function beginAuthentication(settings, now, allowed, random = HOST_RANDOM) {
  const issued = seconds(now);
  const challenge = drawn4(random, allowed.length);
  const options = {
    allowCredentials: allowed.map(descriptor),
    challenge: base64url(challenge),
    rpId: settings.id,
    timeout: settings.lifetime * 1e3,
    userVerification: settings.userVerification
  };
  return new Begun(
    JSON.stringify(options),
    new Ceremony(challenge, issued, {
      allowed: allowed.map((record) => record.id)
    })
  );
}
function drawn4(random, listed2) {
  if (listed2 > MOST_LISTED) {
    refuse("listed");
  }
  const challenge = new Uint8Array(CHALLENGE_LENGTH);
  try {
    random(challenge);
  } catch {
    refuse("random");
  }
  return challenge;
}
function descriptor(record) {
  return record.transports.length === 0 ? { id: base64url(record.id), type: "public-key" } : { id: base64url(record.id), transports: record.transports, type: "public-key" };
}

// packages/ts/webauthn/src/clientData.ts
var CREATE = "webauthn.create";
var GET = "webauthn.get";
function checkClientData(settings, bytes4, type, challenge) {
  const members = JsonObject.read(bytes4, MOST_CLIENT_DATA_BYTES, "client_data");
  const written6 = members.text("type");
  const said = members.text("challenge");
  const origin = members.text("origin");
  const crossOrigin = members.value("crossOrigin") !== void 0 && members.flag("crossOrigin");
  const topOrigin = members.value("topOrigin") === void 0 ? void 0 : members.text("topOrigin");
  if (written6 !== type) {
    refuse("type");
  }
  if (said !== base64url(challenge)) {
    refuse("challenge");
  }
  if (!settings.origins.includes(origin)) {
    refuse("origin");
  }
  if (crossOrigin && settings.topOrigins.length === 0) {
    refuse("cross_origin");
  }
  if (topOrigin !== void 0 && !settings.topOrigins.includes(topOrigin)) {
    refuse("top_origin");
  }
}

// packages/ts/webauthn/src/check.ts
async function register(settings, verify4, ceremony, response, now) {
  const user = ceremony.user() ?? refuse("ceremony");
  ceremony.stands(settings.lifetime, now);
  checkClientData(settings, response.clientData, CREATE, ceremony.challenge());
  const object2 = readAttestationObject(response.attestationObject);
  const data = AuthenticatorData.read(object2.authData);
  const attested = data.attested ?? refuse("authenticator_data");
  checkFlags(settings, data, void 0);
  if (attested.id.length > MOST_ID_BYTES || !same(attested.id, response.id)) {
    refuse("id");
  }
  const algorithm = namedAlgorithm(attested.key);
  if (algorithm !== void 0) {
    const named5 = coseAlgorithm(algorithm);
    if (named5 === void 0 || !takes(settings, named5)) {
      refuse("algorithm");
    }
  }
  const key = coseKey(attested.key);
  if (!key.key().takes()) {
    refuse("public_key");
  }
  const format2 = FORMATS.find((name3) => name3 === object2.format) ?? refuse("unsupported_format");
  if (!settings.formats.includes(format2)) {
    refuse("format_not_allowed");
  }
  const signed5 = {
    authData: object2.authData,
    clientHash: sha256(response.clientData),
    rpIdHash: data.rpIdHash,
    id: attested.id,
    aaguid: attested.aaguid,
    key,
    // A key read names its algorithm, one there is.
    algorithm: Number(algorithm)
  };
  const attestation = await checked2(verify4, format2, object2.statement, signed5, settings, now);
  return {
    record: new CredentialRecord({
      id: attested.id,
      user,
      key: attested.key,
      algorithm: signed5.algorithm,
      signCount: data.signCount,
      uvInitialized: data.userVerified,
      backupEligible: data.backupEligible,
      backupState: data.backupState,
      transports: response.transports(),
      aaguid: attested.aaguid,
      format: format2,
      attestation,
      discoverable: response.discoverable()
    }),
    userVerified: data.userVerified,
    extensions: data.extensions
  };
}
async function authenticate(settings, verify4, ceremony, response, record, now) {
  const allowed = ceremony.allowed() ?? refuse("ceremony");
  ceremony.stands(settings.lifetime, now);
  if (!same(response.id, record.id) || !(allowed.length === 0 || allowed.some((id) => same(id, response.id)))) {
    refuse("not_allowed");
  }
  const handle = response.userHandle;
  if (handle === void 0 ? allowed.length === 0 : !same(handle, record.user)) {
    refuse("user_handle");
  }
  checkClientData(settings, response.clientData, GET, ceremony.challenge());
  const data = AuthenticatorData.read(response.authenticatorData);
  if (data.attested !== void 0) {
    refuse("authenticator_data");
  }
  checkFlags(settings, data, record);
  const key = record.publicKey();
  const message3 = signedOver2(response.authenticatorData, response.clientData);
  if (!await holds4(verify4, key.algorithm(), key.key(), message3, response.signature)) {
    refuse("signature");
  }
  const regressed = record.signCount !== 0 && data.signCount <= record.signCount;
  if (regressed && settings.counter === "increasing") {
    refuse("counter");
  }
  return {
    record: record.updated(
      Math.max(data.signCount, record.signCount),
      data.backupState,
      record.uvInitialized || data.userVerified
    ),
    userVerified: data.userVerified,
    counterRegressed: regressed,
    extensions: data.extensions
  };
}
function checkFlags(settings, data, record) {
  if (!same(data.rpIdHash, sha256(utf8(settings.id)))) {
    refuse("rp_id_hash");
  }
  if (!data.userPresent) {
    refuse("user_present");
  }
  if (settings.userVerification === "required" && !data.userVerified) {
    refuse("user_verified");
  }
  if (data.backupState && !data.backupEligible) {
    refuse("backup_state");
  }
  const eligible = record === void 0 ? !data.backupEligible || settings.backup === "allowed" : data.backupEligible === record.backupEligible;
  if (!eligible) {
    refuse("backup_eligible");
  }
}
function namedAlgorithm(key) {
  const named5 = Document.read(key, COSE_KEY_LIMITS).root().map()?.integer(3)?.integer();
  return integer2(named5?.toBigInt(), I64);
}
function signedOver2(authData, clientData) {
  return joined([authData, sha256(clientData)]);
}

// packages/ts/webauthn/src/wasm.ts
var VERSION3 = "0.0.0";
var taken3 = handoff("webauthn", VERSION3, [
  "webauthnBeginRegistration",
  "webauthnBeginAuthentication",
  "webauthnFinishRegistration",
  "webauthnFinishAuthentication"
]);
async function useWasm3(given2, options) {
  if (options?.required === true) {
    await taken3.require(given2);
    return true;
  }
  return taken3.use(given2);
}
async function requireWasm3(given2) {
  await taken3.require(given2);
}
function whyNot3() {
  return taken3.whyNot();
}
function handed3(verify4, ours) {
  const asked3 = taken3.module();
  if (verify4 === ours) {
    return asked3;
  }
  if (taken3.required()) {
    throw new TypeError(
      "a module that is required checks every signature with its own verifier"
    );
  }
  return void 0;
}
function begunRegistration(asked3, configuration, now, user, excluded, random = HOST_RANDOM) {
  const request = {
    configuration,
    now: millis2(now),
    user: { id: [...user.id], name: user.name, display_name: user.displayName },
    excluded: excluded.map((record) => record.toJson())
  };
  return begun(
    through(
      () => asked3.webauthnBeginRegistration(JSON.stringify(request), drawn5(random)),
      refusal3
    )
  );
}
function begunAuthentication(asked3, configuration, now, allowed, random = HOST_RANDOM) {
  const request = {
    configuration,
    now: millis2(now),
    allowed: allowed.map((record) => record.toJson())
  };
  return begun(
    through(
      () => asked3.webauthnBeginAuthentication(JSON.stringify(request), drawn5(random)),
      refusal3
    )
  );
}
async function registered(asked3, configuration, ceremony, response, now) {
  const discoverable = response.discoverable();
  const request = {
    configuration,
    ceremony: ceremony.toJson(),
    response: answered(
      response.id,
      {
        clientDataJSON: base64url(response.clientData),
        attestationObject: base64url(response.attestationObject),
        transports: response.transports()
      },
      // What the browser said of the passkey beside the response, which its JSON alone says.
      discoverable === void 0 ? {} : { credProps: { rk: discoverable } }
    ),
    now: millis2(now)
  };
  const answer = await finished(
    () => asked3.webauthnFinishRegistration(JSON.stringify(request))
  );
  return {
    record: CredentialRecord.fromJson(answer.record),
    userVerified: answer.user_verified,
    extensions: bytesOr(answer.extensions)
  };
}
async function authenticated(asked3, configuration, ceremony, response, record, now) {
  const request = {
    configuration,
    ceremony: ceremony.toJson(),
    response: answered(response.id, {
      clientDataJSON: base64url(response.clientData),
      authenticatorData: base64url(response.authenticatorData),
      signature: base64url(response.signature),
      userHandle: response.userHandle === void 0 ? null : base64url(response.userHandle)
    }),
    record: record.toJson(),
    now: millis2(now)
  };
  const answer = await finished(
    () => asked3.webauthnFinishAuthentication(JSON.stringify(request))
  );
  return {
    record: CredentialRecord.fromJson(answer.record),
    userVerified: answer.user_verified,
    counterRegressed: answer.counter_regressed,
    extensions: bytesOr(answer.extensions)
  };
}
async function finished(call) {
  let answer;
  try {
    answer = await call();
  } catch (error) {
    throw translated(error, refusal3);
  }
  return JSON.parse(answer);
}
function millis2(now) {
  if (secondsOf(now) === void 0) {
    throw new RangeError(`${String(now)} is no moment a timestamp holds`);
  }
  return now.getTime();
}
function drawn5(random) {
  const challenge = new Uint8Array(CHALLENGE_LENGTH);
  try {
    random(challenge);
  } catch {
    return new Uint8Array();
  }
  return challenge;
}
function begun(answer) {
  const { options, ceremony } = JSON.parse(answer);
  return new Begun(options, Ceremony.fromJson(ceremony));
}
function answered(id, response, extensions = {}) {
  const written6 = base64url(id);
  return JSON.stringify({
    id: written6,
    rawId: written6,
    type: "public-key",
    response,
    clientExtensionResults: extensions
  });
}
function bytesOr(listed2) {
  return listed2 === null ? void 0 : Uint8Array.from(listed2);
}
function refusal3(kind) {
  return KINDS5.includes(kind) ? new WebAuthnError(kind) : void 0;
}

// packages/ts/webauthn/src/party.ts
var RelyingParty = class _RelyingParty {
  #settings;
  /** The configuration's JSON, as the module reads it, written when the module first asks. */
  #configuration;
  constructor(settings, configuration) {
    this.#settings = settings;
    this.#configuration = configuration;
  }
  /**
   * The relying party `configuration` describes, with the defaults for each setting it leaves
   * out: the user verified, a passkey kept where it can be found, the `ALGORITHMS`, `none` and
   * `packed` self-attestation, no frame of another origin, a counter that must go up where one
   * counts, synced passkeys taken, and a challenge that stands for `LIFETIME` seconds. It throws
   * a `WebAuthnError` of the first setting that could not hold, or that is not of its type, and
   * keeps a frozen copy of each list it is given.
   */
  static of(configuration) {
    return new _RelyingParty(built(configuration));
  }
  /** The relying party a configuration's JSON describes, as the Rust crate reads it. */
  static fromJson(json) {
    const settings = readConfiguration(json);
    return new _RelyingParty(settings, typeof json === "string" ? json : textOf(json));
  }
  /** The configuration's JSON, as the module reads it. */
  #written() {
    this.#configuration ??= writtenConfiguration(this.#settings);
    return this.#configuration;
  }
  /** Its id, the domain its passkeys are for. */
  id() {
    return this.#settings.id;
  }
  /** The origins of the pages and apps its ceremonies run on. */
  origins() {
    return this.#settings.origins;
  }
  /** The COSE numbers of the algorithms it takes, preferred first. */
  algorithms() {
    return this.#settings.algorithms;
  }
  /**
   * Begins registering a passkey for `user` at `now`: a challenge drawn from `random`, the host's
   * own by default, and the options that ask the browser for a passkey, one none of `excluded` is
   * on the same authenticator as. It throws a `WebAuthnError` of `user`, `listed` or `random`,
   * and a `RangeError` where `now` is no moment a timestamp holds, such as an Invalid Date.
   */
  beginRegistration(now, user, excluded = [], random) {
    const asked3 = handed3();
    return asked3 === void 0 ? beginRegistration(this.#settings, now, user, excluded, random) : begunRegistration(asked3, this.#written(), now, user, excluded, random);
  }
  /**
   * Begins asking for a passkey at `now`: a challenge drawn from `random`, and the options that
   * ask the browser for one of `allowed`, or, where none is named, for any passkey of this
   * relying party the person chooses, which names its user. It throws a `WebAuthnError` of
   * `listed` or `random`, and a `RangeError` where `now` is no moment a timestamp holds.
   */
  beginAuthentication(now, allowed = [], random) {
    const asked3 = handed3();
    return asked3 === void 0 ? beginAuthentication(this.#settings, now, allowed, random) : begunAuthentication(asked3, this.#written(), now, allowed, random);
  }
  /**
   * Checks a browser's answer to the registration `ceremony` began, at `now`, and answers the
   * passkey's record. It rejects with a `WebAuthnError` of the first check that fails, in the
   * order the Rust crate's `RelyingParty::register` gives, and with a `RangeError` where `now`
   * is no moment a timestamp holds.
   */
  async register(ceremony, response, now, verify4 = verify) {
    const asked3 = handed3(verify4, verify);
    return asked3 === void 0 ? register(this.#settings, verify4, ceremony, response, now) : registered(asked3, this.#written(), ceremony, response, now);
  }
  /**
   * Checks a browser's answer to the authentication `ceremony` began, at `now`, with the passkey
   * of `record`, and answers the record brought up to date, for the caller to keep in its place.
   * It rejects with a `WebAuthnError` of the first check that fails, in the order the Rust
   * crate's `RelyingParty::authenticate` gives, and with a `RangeError` where `now` is no moment
   * a timestamp holds.
   */
  async authenticate(ceremony, response, record, now, verify4 = verify) {
    const asked3 = handed3(verify4, verify);
    return asked3 === void 0 ? authenticate(this.#settings, verify4, ceremony, response, record, now) : authenticated(asked3, this.#written(), ceremony, response, record, now);
  }
};

// packages/ts/webauthn/src/response.ts
function shared(json) {
  const members = JsonObject.read(
    typeof json === "string" ? utf8(json) : json,
    MOST_RESPONSE_BYTES,
    "response"
  );
  const id = members.text("id");
  if (members.text("type") !== "public-key" || members.text("rawId") !== id) {
    members.refuse();
  }
  return {
    id: bytesOf(id, "response", 1),
    response: members.object("response"),
    extensions: members.value("clientExtensionResults") === void 0 ? void 0 : members.object("clientExtensionResults")
  };
}
var RegistrationResponse = class _RegistrationResponse {
  /** The passkey's id. */
  id;
  /** @internal */
  clientData;
  /** @internal */
  attestationObject;
  #transports = [];
  #discoverable;
  /**
   * The response of a passkey whose id is `id`, with this client data and attestation object, and
   * nothing said beside them.
   */
  constructor(id, clientData, attestationObject) {
    this.id = Uint8Array.from(id);
    this.clientData = Uint8Array.from(clientData);
    this.attestationObject = Uint8Array.from(attestationObject);
  }
  /** The transports the browser said the passkey can be reached over, each read as one. @internal */
  transports() {
    return this.#transports;
  }
  /** Whether the browser said the passkey can be found with no id named, where it said. @internal */
  discoverable() {
    return this.#discoverable;
  }
  /**
   * The response a browser's `PublicKeyCredential.toJSON()` writes for a registration. Of what it
   * says beside the passkey, the transports written as a transport's name is are kept, none twice
   * and at most {@link MOST_TRANSPORTS}, and whether the passkey can be found with no id named,
   * from the `credProps` extension; every other member is passed over. It throws a
   * `WebAuthnError` of `response` where the JSON is longer than {@link MOST_RESPONSE_BYTES} or is
   * not such a response.
   */
  static fromJson(json) {
    const { id, response, extensions } = shared(json);
    const transports = response.value("transports") === void 0 ? [] : kept3(response.list("transports"));
    const properties = extensions?.value("credProps") === void 0 ? void 0 : extensions.object("credProps");
    const discoverable = properties?.value("rk") === void 0 ? void 0 : properties.flag("rk");
    const registration = new _RegistrationResponse(
      id,
      response.bytes("clientDataJSON"),
      response.bytes("attestationObject")
    );
    registration.#transports = Object.freeze(transports);
    registration.#discoverable = discoverable;
    return registration;
  }
};
function kept3(listed2) {
  const kept5 = [];
  for (const name3 of listed2) {
    if (typeof name3 !== "string") {
      return refuse("response");
    }
    if (isTransport(name3) && kept5.length < MOST_TRANSPORTS && !kept5.includes(name3)) {
      kept5.push(name3);
    }
  }
  return kept5;
}
var AuthenticationResponse = class _AuthenticationResponse {
  /** The passkey's id, which its record is looked up by. */
  id;
  /** @internal */
  clientData;
  /** @internal */
  authenticatorData;
  /** @internal */
  signature;
  /**
   * The handle of the user the passkey says it belongs to, where it says, which a sign-in that
   * named no passkey looks the user up by. An empty one is none.
   */
  userHandle;
  /** The response of a passkey whose id is `id`, with these parts, and a user handle where one was given. */
  constructor(id, clientData, authenticatorData, signature, userHandle) {
    this.id = Uint8Array.from(id);
    this.clientData = Uint8Array.from(clientData);
    this.authenticatorData = Uint8Array.from(authenticatorData);
    this.signature = Uint8Array.from(signature);
    this.userHandle = userHandle === void 0 || userHandle.length === 0 ? void 0 : Uint8Array.from(userHandle);
  }
  /**
   * The response a browser's `PublicKeyCredential.toJSON()` writes for an authentication. A user
   * handle that is `null` or empty is none. It throws a `WebAuthnError` of `response` as
   * {@link RegistrationResponse.fromJson} does.
   */
  static fromJson(json) {
    const { id, response } = shared(json);
    return new _AuthenticationResponse(
      id,
      response.bytes("clientDataJSON"),
      response.bytes("authenticatorData"),
      response.bytes("signature"),
      (response.value("userHandle") ?? null) === null ? void 0 : response.bytes("userHandle")
    );
  }
};

// packages/ts/webhook/src/index.ts
var src_exports7 = {};
__export(src_exports7, {
  BOT_FRAMEWORK_CLOUDS: () => BOT_FRAMEWORK_CLOUDS,
  BOT_FRAMEWORK_LEEWAY: () => BOT_FRAMEWORK_LEEWAY,
  BotFrameworkEndorsement: () => BotFrameworkEndorsement,
  IdToken: () => IdToken,
  MOST_SIGNATURES: () => MOST_SIGNATURES,
  MOST_TOLERANCE: () => MOST_TOLERANCE,
  ModuleRequired: () => ModuleRequired,
  PrivateKey: () => PrivateKey3,
  Refused: () => Refused2,
  SERVICE_URL: () => SERVICE_URL,
  TOKEN_ALGORITHMS: () => TOKEN_ALGORITHMS,
  Unsigned: () => Unsigned,
  botFrameworkEndorsement: () => botFrameworkEndorsement,
  checkIdToken: () => checkIdToken2,
  once: () => once2,
  release: () => release2,
  requireWasm: () => requireWasm4,
  screenIdToken: () => screenIdToken2,
  sign: () => sign4,
  useWasm: () => useWasm4,
  vendors: () => vendors,
  verify: () => verify3,
  verifyBotFramework: () => verifyBotFramework,
  verifyToken: () => verifyToken2,
  whyNot: () => whyNot4,
  whyNotCheckingIdTokens: () => whyNotCheckingIdTokens,
  whyNotSigning: () => whyNotSigning
});

// packages/ts/webhook/src/clock.ts
function instant2(now) {
  const at3 = now.getTime();
  return at3 <= LATEST_TIMESTAMP_MILLIS ? Math.max(at3, EARLIEST_TIMESTAMP_MILLIS) : EARLIEST_TIMESTAMP_MILLIS;
}
function secondAt(now) {
  return secondInDate(new Date(instant2(now)));
}
function nearest2(at3) {
  return Math.min(Math.max(at3, EARLIEST_TIMESTAMP_MILLIS), LATEST_TIMESTAMP_MILLIS);
}

// packages/ts/webhook/src/refused.ts
var MESSAGES2 = {
  missing: "the delivery carries no {what}",
  repeated: "the delivery carries {what} more than once",
  malformed: "the delivery's {what} is not in its form",
  wrong_signature: "no key verifies the delivery",
  outside_tolerance: "the delivery's time is not accepted: it {timing}",
  replayed: "the delivery was accepted before",
  unidentified: "nothing signed in the delivery says which delivery it is",
  unkept: "whether the delivery was accepted before could not be kept: {what}",
  no_key: "there is no key to verify the delivery with",
  unusable_key: "a key is not written the way this vendor writes its keys",
  unknown_key: "the delivery names a key that is not known here",
  unaddressed: "the vendor signs the address it sends to, which was not given",
  algorithm: "the token is signed with an algorithm that is not accepted",
  critical: "the token marks a member of its header as critical, an extension that is not understood",
  unfit_key: "the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take",
  wrong_issuer: "the token was issued by someone else",
  wrong_audience: "the token was issued for someone else",
  wrong_account: "the token was issued to another account",
  wrong_nonce: "the token was issued for another sign-in",
  stale_sign_in: "the token says the user signed in longer ago than is accepted",
  wrong_claim: "the token carries no accepted value of the claim {what}"
};
var TIMINGS = {
  expired: "was signed too long ago, or has expired",
  not_yet: "is not valid yet",
  issued_ahead: "was signed or issued ahead of this clock",
  backward: "expires before it was issued",
  too_long: "is valid for longer than is accepted",
  no_expiry: "says no time it expires",
  no_issue: "says no time it was issued",
  not_whole: "says a time that is not a whole number of seconds from 1970"
};
var KINDS6 = Object.keys(MESSAGES2);
var TIMING_NAMES = Object.keys(TIMINGS);
var Refused2 = class extends Error {
  name = "Refused";
  kind;
  /** Where the delivery's time is not accepted, which of its times. */
  timing;
  // Only the refusal of a time says `{timing}`, and one that does not say which has expired.
  constructor(kind, what = "", timing = "expired") {
    super(
      MESSAGES2[kind].replace("{what}", () => what).replace("{timing}", () => TIMINGS[timing])
    );
    this.kind = kind;
    this.timing = kind === "outside_tolerance" ? timing : void 0;
  }
};
function outside(timing) {
  return new Refused2("outside_tolerance", void 0, timing);
}

// packages/ts/json/src/error.ts
var SAYS12 = {
  end: () => "the text ends before the value does",
  unexpected: () => "a character stands where JSON allows none",
  number: () => "a number is not written as JSON writes one",
  escape: () => "a string holds a backslash that starts no escape",
  surrogate: () => "an escape names half of a character",
  control: () => "a string holds a control character unescaped",
  trailing: () => "something follows the value",
  too_large: (limit) => `the text is longer than ${numbered(limit, "byte", "bytes")}`,
  too_deep: (limit) => `the text nests deeper than ${limit}`,
  repeated: () => "an object has a key more than once",
  overflow: () => "a number is past the largest double",
  inexact: () => "an integer reads as a double written otherwise",
  not_an_object: () => "the value is no object",
  no_path: () => "the path names no value",
  mismatch: () => "the path steps into a value of another kind",
  key_exists: () => "the object has that key already",
  duplicate_key: () => "the object has that key more than once",
  spelling: () => "the new value is not spelled as JSON spells one",
  range: () => "a replacement does not fit the text"
};
var JsonError = class extends RefusedOnLine {
  name = "JsonError";
  /**
   * @internal at the byte `at` of `text`, or on the line `text` where that is known.
   */
  constructor(kind, text2, at3, limit = 0) {
    super(kind, SAYS12[kind](limit), text2, at3, "all");
  }
};

// packages/ts/json/src/write.ts
function quoted(text2) {
  return JSON.stringify(text2);
}
function number2(value) {
  return Number.isFinite(value) ? String(value) : void 0;
}

// packages/ts/json/src/canonical.ts
function canonical(source, root2, integers2) {
  let out = "";
  const pending = [root2];
  for (let next = pending.pop(); next !== void 0; next = pending.pop()) {
    if (typeof next === "string") {
      out += next;
      continue;
    }
    for (const part of written4(source, next, integers2).reverse()) {
      pending.push(part);
    }
  }
  return out;
}
function written4(source, node, integers2) {
  switch (node.kind) {
    case "array":
      return ["[", ...between(node.children.map((item) => [item])), "]"];
    case "object":
      return [
        "{",
        ...between(
          sorted(source, node).map((member2) => [`${quoted(member2.name())}:`, member2])
        ),
        "}"
      ];
    case "number":
      return [numberOf(source, node, integers2)];
    default:
      return [JSON.stringify(node.said ?? null)];
  }
}
function between(groups) {
  return groups.flatMap((group, at3) => at3 === 0 ? group : [",", ...group]);
}
function sorted(source, node) {
  const groups = new Map(
    node.children.map((member2) => member2.name()).toSorted(byUnits).map((name3) => [name3, []])
  );
  for (const member2 of node.children) {
    groups.get(member2.name())?.push(member2);
  }
  const members = [...groups.values()].flat();
  const later = members.find((member2, at3) => members[at3 - 1]?.name() === member2.name());
  if (later !== void 0) {
    throw new JsonError("repeated", source.bytes, later.start());
  }
  return members;
}
function numberOf(source, node, integers2) {
  const raw = String(node.said);
  const value = Number(raw);
  const text2 = number2(value);
  if (text2 === void 0) {
    throw new JsonError("overflow", source.bytes, node.span[0]);
  }
  if (integers2 === "exact" && !/[.eE]/.test(raw) && !names(value, raw)) {
    throw new JsonError("inexact", source.bytes, node.span[0]);
  }
  return text2;
}
function names(value, raw) {
  const exponential = Math.abs(value).toExponential();
  const at3 = exponential.indexOf("e");
  const digits = exponential.slice(0, at3).replace(".", "");
  const whole7 = digits + "0".repeat(Number(exponential.slice(at3 + 1)) + 1 - digits.length);
  return raw === whole7 || raw === `-${whole7}`;
}

// packages/ts/json/src/edits.ts
var Replacement = class {
  range;
  text;
  /** @internal */
  constructor(range, text2) {
    this.range = range;
    this.text = text2;
  }
  /** Its range, and how many bytes replace it. */
  toJSON() {
    return { range: this.range, bytes: utf8(this.text).length };
  }
};
inspectedAs(Replacement, "Replacement", (one2) => one2.toJSON());
var Edits = class {
  #replacements = [];
  /**
   * Replaces the bytes from `start` up to `end` with `text`. Two replacements of the same range,
   * or two insertions at one byte, are made in the order they are given.
   */
  replace(start, end2, text2) {
    const before = this.#replacements.findLastIndex(
      ({ range }) => range[0] < start || range[0] === start && range[1] <= end2
    );
    this.#replacements.splice(before + 1, 0, new Replacement([start, end2], text2));
  }
  /** Adds every replacement of `other`, each where its range belongs. */
  extend(other) {
    for (const { range, text: text2 } of other.#replacements) {
      this.replace(range[0], range[1], text2);
    }
  }
  /** Each replacement, in the order of the bytes it replaces. */
  replacements() {
    return [...this.#replacements];
  }
  /** Whether there is no change. */
  isEmpty() {
    return this.#replacements.length === 0;
  }
  /** How many bytes a text of `length` is once the replacements are made. */
  lengthAfter(length) {
    return this.#replacements.reduce(
      (sum, { range, text: text2 }) => sum + utf8(text2).length - (range[1] - range[0]),
      length
    );
  }
  /**
   * `text` with every replacement made.
   *
   * @throws {JsonError} `range` where a replacement is not within the text, does not start and
   * end where a character does, or overlaps the one before it
   */
  apply(text2) {
    return lossy(this.applied(utf8(text2)));
  }
  /**
   * The bytes `bytes` with every replacement made, as {@link apply} makes them.
   *
   * @internal
   */
  applied(bytes4) {
    const parts2 = [];
    let from = 0;
    for (const { range, text: text2 } of this.#replacements) {
      const [start, end2] = range;
      const fits4 = from <= start && start <= end2 && boundary(bytes4, start) && boundary(bytes4, end2);
      if (!fits4) {
        throw new JsonError("range", bytes4, start);
      }
      parts2.push(bytes4.subarray(from, start), utf8(text2));
      from = end2;
    }
    parts2.push(bytes4.subarray(from));
    return joined(parts2);
  }
  /** How many replacements there are, and not what they put in. */
  toJSON() {
    return { replacements: this.#replacements };
  }
};
inspectedAs(Edits, "Edits", (edits) => edits.toJSON());
function boundary(bytes4, at3) {
  if (!Number.isInteger(at3) || at3 > bytes4.length) {
    return false;
  }
  return bytes4.subarray(at3, at3 + 1).every((byte) => (byte & 192) !== 128);
}

// packages/ts/json/src/extent.ts
function after(one2, next) {
  if (one2.bytes === 0) {
    return next;
  }
  if (next.bytes === 0) {
    return one2;
  }
  const split4 = one2.returns && next.starts;
  return {
    bytes: one2.bytes + next.bytes,
    // The two halves of a `\r\n` are counted as a line's end each.
    lines: one2.lines + next.lines - Number(split4),
    newline: one2.newline || next.newline,
    crlf: one2.crlf || next.crlf || split4,
    starts: one2.starts,
    returns: next.returns
  };
}
var Span = class {
  source;
  start;
  end;
  lines;
  newline;
  crlf;
  /** What it says, once it is asked for: space may be long, and many an edit may ask. */
  #text;
  constructor(source, start = 0, end2 = source.length) {
    let [lines2, newline, crlf] = [0, false, false];
    let returned = false;
    for (let at3 = start; at3 < end2; at3 += 1) {
      const byte = source[at3];
      if (byte === 10) {
        newline = true;
        crlf ||= returned;
        lines2 += Number(!returned);
      }
      returned = byte === 13;
      lines2 += Number(returned);
    }
    this.source = source;
    this.start = start;
    this.end = end2;
    this.lines = lines2;
    this.newline = newline;
    this.crlf = crlf;
  }
  get bytes() {
    return this.end - this.start;
  }
  get starts() {
    return this.source[this.start] === 10;
  }
  get returns() {
    return this.source[this.end - 1] === 13;
  }
  /** Its bytes, which are not copied. */
  slice() {
    return this.source.subarray(this.start, this.end);
  }
  text() {
    this.#text ??= lossy(this.slice());
    return this.#text;
  }
};
var NONE = new Span(new Uint8Array());
var Three = class {
  parts;
  bytes;
  lines;
  newline;
  crlf;
  starts;
  returns;
  constructor(...parts2) {
    const all2 = parts2.reduce(after, NONE);
    this.parts = parts2;
    this.bytes = all2.bytes;
    this.lines = all2.lines;
    this.newline = all2.newline;
    this.crlf = all2.crlf;
    this.starts = all2.starts;
    this.returns = all2.returns;
  }
};
function requoted(text2, inside) {
  if (text2 instanceof Three) {
    const [open, , close] = text2.parts;
    return new Three(open, inside, close);
  }
  const { source, start, end: end2 } = text2;
  return new Three(new Span(source, start, start + 1), inside, new Span(source, end2 - 1, end2));
}

// packages/ts/json/src/marks.ts
function punctuation(byte) {
  const punctuated = byte >= 33 && byte <= 47 || byte >= 58 && byte <= 64 || byte >= 91 && byte <= 96 || byte >= 123 && byte <= 126;
  return punctuated && byte !== 34 && byte !== 92 ? byte : void 0;
}
var WIDE = 128;
var ESCAPED2 = WIDE + 1;
var SHORT_SLASH = 2 * ESCAPED2;
var LETTER = SHORT_SLASH + 1;
var LOWER = LETTER + 1;
var Marks = class {
  /** How often each thing is seen, at its place. */
  #counts = new Uint32Array(LOWER + 1);
  /** A byte of a string written as it is: one past ASCII's last, `0x7f`, is of a wide character. */
  raw(byte) {
    this.#add(Math.min(byte, WIDE), 1);
  }
  /** A character of a string, by its code, written as an escape: `\/` when `short`. */
  escaped(code, short) {
    this.#add(ESCAPED2 + Math.min(code, WIDE), 1);
    this.#add(SHORT_SLASH, Number(short));
  }
  /**
   * A hexadecimal digit of a `\u` escape, as its byte: `0` to `9`, `A` to `F` or `a` to `f`, so
   * one from `A` on is a letter, and one from `a` on a letter in lower case.
   */
  hex(digit2) {
    this.#add(LETTER, Number(digit2 >= 65));
    this.#add(LOWER, Number(digit2 >= 97));
  }
  /** What `other` shows, as many `times` as is said: once where it is put in, and `-1` where it is taken out. */
  count(other, times2) {
    other.#counts.forEach((seen, at3) => {
      this.#add(at3, times2 * seen);
    });
  }
  /** Whether a character beyond ASCII is written as an escape, and none as it is. */
  wide() {
    return this.#only(WIDE);
  }
  /** The ASCII punctuation that is written as an escape and never as it is. */
  escapedOnly() {
    const ascii = Array.from({ length: WIDE }, (_, byte) => byte);
    return new Set(ascii.filter((byte) => punctuation(byte) !== void 0 && this.#only(byte)));
  }
  /** Whether `/` is written `\/` anywhere. */
  shortSlash() {
    return this.#seen(SHORT_SLASH);
  }
  /** Whether the digits of `\u` escapes have letters, all in upper case. */
  upper() {
    return this.#seen(LETTER) && !this.#seen(LOWER);
  }
  #only(character) {
    return this.#seen(ESCAPED2 + character) && !this.#seen(character);
  }
  #seen(at3) {
    return this.#counts[at3] !== 0;
  }
  #add(at3, times2) {
    this.#counts[at3] = Number(this.#counts[at3]) + times2;
  }
};

// packages/ts/json/src/parse.ts
var BYTES2 = 1024 * 1024;
var DEPTH = 128;
var Limits6 = class extends Limits {
  /**
   * At most `bytes` bytes of UTF-8, at most `depth` arrays and objects open at once.
   *
   * @throws {RangeError} where either is not a whole number, or is negative
   */
  constructor(bytes4 = BYTES2, depth = DEPTH) {
    super(bytes4, depth);
  }
};
var ESCAPES = {
  34: '"',
  92: "\\",
  47: "/",
  98: "\b",
  102: "\f",
  110: "\n",
  114: "\r",
  116: "	"
};
var WORDS3 = [
  [116, "true", "bool", true],
  [102, "false", "bool", false],
  [110, "null", "null", void 0]
];
function parse(text2, limits = new Limits6(), layout = {}) {
  const most = limits.mostBytes();
  if (longerThan(text2, most)) {
    throw new JsonError("too_large", utf8(first(text2, most + 1)), most, most);
  }
  return new Reader3(utf8(text2), limits, layout).document();
}
function parseUnique(text2, limits = new Limits6(), layout = {}) {
  return unique(parse(text2, limits, layout));
}
var Reader3 = class {
  #at = 0;
  #bytes;
  #limits;
  #layout;
  #depth;
  #count = 0;
  #repeats = [];
  /** What the strings show of how the document writes them. */
  #marks = new Marks();
  constructor(bytes4, limits, layout) {
    this.#bytes = bytes4;
    this.#limits = limits;
    this.#layout = layout;
    this.#depth = limits.mostDepth();
  }
  document() {
    if (this.#bytes[0] === 239 && this.#bytes[1] === 187 && this.#bytes[2] === 191) {
      this.#at = 3;
    }
    const root2 = this.#tree();
    this.#space();
    if (this.#at < this.#bytes.length) {
      throw this.#wrong("trailing", this.#at);
    }
    for (const [earlier] of this.#repeats) {
      earlier.shadowed = true;
    }
    const values = [];
    const frozen2 = freeze(root2, values);
    return new Document2(
      {
        bytes: this.#bytes,
        root: frozen2,
        values,
        limits: this.#limits,
        layout: this.#layout,
        marks: this.#marks
      },
      this.#repeats.map(([, , earlier, later]) => [earlier, later])
    );
  }
  #wrong(reason, at3, limit = 0) {
    return new JsonError(reason, this.#bytes, at3, limit);
  }
  #byte(at3 = this.#at) {
    return this.#bytes[at3];
  }
  #space() {
    for (let byte = this.#byte(); byte === 32 || byte === 9 || byte === 10 || byte === 13; ) {
      this.#at++;
      byte = this.#byte();
    }
  }
  /** What is wrong with the byte here, which is not the one JSON wants. */
  #unexpected() {
    return this.#wrong(this.#at < this.#bytes.length ? "unexpected" : "end", this.#at);
  }
  /**
   * The value here and every value within it. The arrays and objects open are kept in a list, the
   * innermost last, rather than as a call for each level: a caller's limits may let a text be
   * deeper than the stack is.
   */
  #tree() {
    const open = [];
    const root2 = this.#begin({ step: void 0, key: void 0, gap: this.#at }, open);
    for (let inner = open.at(-1); inner !== void 0; inner = open.at(-1)) {
      const { slot, seen } = inner;
      const { children: children2 } = slot;
      const gap = this.#more(seen === void 0 ? 93 : 125, children2.length === 0);
      if (gap === void 0) {
        slot.span[1] = this.#at;
        open.pop();
      } else if (seen === void 0) {
        children2.push(this.#begin({ step: children2.length, key: void 0, gap }, open));
      } else {
        const key = this.#key();
        const child2 = this.#begin({ step: key.name, key, gap }, open);
        children2.push(child2);
        const earlier = seen.get(key.name);
        if (earlier !== void 0) {
          this.#repeats.push([earlier[0], child2, earlier[1], key.span]);
        }
        seen.set(key.name, [child2, key.span]);
      }
    }
    return root2;
  }
  /**
   * The value here, standing at `place`, inside the arrays and objects of `open`. A scalar is
   * read whole; an array or an object is read to just past its bracket, and put on `open` for
   * its values to be read.
   */
  #begin(place2, open) {
    this.#space();
    const start = this.#at;
    const byte = this.#byte();
    if (byte === 123 || byte === 91) {
      if (open.length >= this.#depth) {
        throw this.#wrong("too_deep", start, this.#depth);
      }
      const object2 = byte === 123;
      const slot2 = this.#slot(object2 ? "object" : "array", start, place2, void 0);
      const seen = object2 ? /* @__PURE__ */ new Map() : void 0;
      this.#at++;
      open.push({ slot: slot2, seen });
      return slot2;
    }
    let kind;
    let said;
    if (byte === 34) {
      [kind, said] = ["string", this.#string()];
    } else if (byte === 45 || isDigit(byte)) {
      [kind, said] = ["number", this.#number()];
    } else {
      [kind, said] = this.#word(byte);
    }
    const slot = this.#slot(kind, start, place2, said);
    slot.span[1] = this.#at;
    return slot;
  }
  /** A slot of `kind` saying `said`, from `start`, standing at `place`. */
  #slot(kind, start, { step: step2, key, gap }, said) {
    return {
      kind,
      span: [start, start],
      step: step2,
      key,
      said,
      index: this.#count++,
      children: [],
      shadowed: false,
      gap
    };
  }
  /** The key of the member here, and the colon after it, passed. */
  #key() {
    this.#space();
    if (this.#byte() !== 34) {
      throw this.#unexpected();
    }
    const start = this.#at;
    const name3 = this.#string();
    const key = new ReadKey(name3, [start, this.#at]);
    this.#space();
    if (this.#byte() !== 58) {
      throw this.#unexpected();
    }
    this.#at++;
    return key;
  }
  /**
   * Where the space before the next member or item begins, after the comma it passes; or
   * nothing, after the bracket `close` it passes. Before the first, no comma is wanted, and its
   * space begins just after the bracket that opened.
   */
  #more(close, first2) {
    const opened = this.#at;
    this.#space();
    const byte = this.#byte();
    if (byte === close) {
      this.#at++;
      return void 0;
    }
    if (first2) {
      return opened;
    }
    if (byte !== 44) {
      throw this.#unexpected();
    }
    this.#at++;
    return this.#at;
  }
  /** `true`, `false` or `null`, which the byte `byte` here starts. */
  #word(byte) {
    const word2 = WORDS3.find(([first2]) => first2 === byte);
    if (word2 === void 0) {
      throw this.#unexpected();
    }
    const [, written6, kind, meant2] = word2;
    for (let offset = 0; offset < written6.length; offset++) {
      if (this.#byte(this.#at + offset) !== written6.codePointAt(offset)) {
        throw this.#wrong("unexpected", this.#at);
      }
    }
    this.#at += written6.length;
    return [kind, meant2];
  }
  /** The number here, as it is written: each part with a digit at least, and no digit after it. */
  #number() {
    const start = this.#at;
    let at3 = start + (this.#byte(start) === 45 ? 1 : 0);
    const digits = this.#digits(at3);
    at3 += this.#byte(at3) === 48 ? 1 : digits;
    let wrong = digits === 0;
    if (this.#byte(at3) === 46) {
      const fraction = this.#digits(at3 + 1);
      wrong ||= fraction === 0;
      at3 += 1 + fraction;
    }
    if (this.#byte(at3) === 101 || this.#byte(at3) === 69) {
      at3 += this.#byte(at3 + 1) === 43 || this.#byte(at3 + 1) === 45 ? 2 : 1;
      const exponent = this.#digits(at3);
      wrong ||= exponent === 0;
      at3 += exponent;
    }
    if (wrong || isDigit(this.#byte(at3))) {
      throw this.#wrong("number", start);
    }
    this.#at = at3;
    return lossy(this.#bytes.subarray(start, at3));
  }
  #digits(from) {
    let at3 = from;
    while (isDigit(this.#byte(at3))) {
      at3++;
    }
    return at3 - from;
  }
  /** What the string whose quote is here says. */
  #string() {
    this.#at++;
    let said = "";
    let run = this.#at;
    for (; ; ) {
      const byte = this.#byte();
      if (byte === void 0) {
        throw this.#wrong("end", this.#bytes.length);
      }
      if (byte === 34 || byte === 92) {
        said += lossy(this.#bytes.subarray(run, this.#at));
        if (byte === 34) {
          this.#at++;
          return said;
        }
        said += this.#escape();
        run = this.#at;
      } else if (byte < 32) {
        throw this.#wrong("control", this.#at);
      } else {
        this.#marks.raw(byte);
        this.#at++;
      }
    }
  }
  /** The character the escape here stands for. */
  #escape() {
    const start = this.#at;
    const kind = this.#byte(start + 1);
    if (kind === void 0) {
      throw this.#wrong("end", this.#bytes.length);
    }
    if (kind !== 117) {
      const plain = ESCAPES[kind];
      if (plain === void 0) {
        throw this.#wrong("escape", start);
      }
      if (kind === 47) {
        this.#marks.escaped(kind, true);
      }
      this.#at += 2;
      return plain;
    }
    const high2 = this.#hex(start);
    if (high2 < 55296 || high2 >= 57344) {
      this.#at = start + 6;
      this.#marks.escaped(high2, false);
      return String.fromCodePoint(high2);
    }
    if (high2 >= 56320) {
      throw this.#wrong("surrogate", start);
    }
    if (this.#byte(start + 6) !== 92 || this.#byte(start + 7) !== 117) {
      throw this.#wrong("surrogate", start);
    }
    const low2 = this.#hex(start + 6);
    if (low2 < 56320 || low2 >= 57344) {
      throw this.#wrong("surrogate", start);
    }
    this.#at = start + 12;
    this.#marks.escaped(high2, false);
    return String.fromCodePoint(high2, low2);
  }
  /** The four hexadecimal digits of the `\u` escape at `at`. */
  #hex(at3) {
    let code = 0;
    for (let offset = 2; offset < 6; offset++) {
      const byte = this.#byte(at3 + offset);
      if (byte === void 0) {
        throw this.#wrong("end", this.#bytes.length);
      }
      const digit2 = Number.parseInt(String.fromCodePoint(byte), 16);
      if (Number.isNaN(digit2)) {
        throw this.#wrong("escape", at3);
      }
      this.#marks.hex(byte);
      code = code * 16 + digit2;
    }
    return code;
  }
};
function freeze(slot, values) {
  const made = (one2, parent) => {
    const children3 = [];
    const node = new ReadNode({
      kind: one2.kind,
      span: one2.span,
      key: one2.key,
      said: one2.said,
      shadowed: one2.shadowed,
      gap: one2.gap,
      step: one2.step,
      children: children3,
      parent
    });
    values[one2.index] = node;
    return [node, children3];
  };
  const [root2, children2] = made(slot, void 0);
  const left = [[slot, root2, children2]];
  for (let next = left.pop(); next !== void 0; next = left.pop()) {
    const [one2, node, into] = next;
    for (const child2 of one2.children) {
      const [frozen2, within2] = made(child2, node);
      into.push(frozen2);
      left.push([child2, frozen2, within2]);
    }
  }
  return root2;
}

// packages/ts/json/src/new.ts
var NewValue = class _NewValue {
  #held;
  constructor(held3) {
    this.#held = held3;
  }
  /**
   * What `value` holds, for an edit that writes it in a document's own style.
   *
   * @internal
   */
  static held(value) {
    return value.#held;
  }
  /** `null`. */
  static null() {
    return new _NewValue({ kind: "null" });
  }
  /** `true` or `false`. */
  static bool(value) {
    return new _NewValue({ kind: "bool", value });
  }
  /** A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`. */
  static number(written6) {
    return new _NewValue({ kind: "number", text: written6 });
  }
  /** A string, as it reads. */
  static string(text2) {
    return new _NewValue({ kind: "string", text: text2 });
  }
  /** An array of these. */
  static array(items) {
    return new _NewValue({ kind: "array", items: [...items] });
  }
  /** An array of the strings `texts`, in their order, as the Rust crate's `New::strings` is. */
  static strings(texts2) {
    return _NewValue.array(texts2.map((text2) => _NewValue.string(text2)));
  }
  /** An object of these, its members in this order; a key given twice is written twice. */
  static object(members) {
    return new _NewValue({ kind: "object", members: [...members] });
  }
  /** A value written as JSON already, put in as it is. */
  static raw(text2) {
    return new _NewValue({ kind: "raw", text: text2 });
  }
  /**
   * The value written as compact JSON, as `JSON.stringify` writes it: on one line with no space,
   * an object's members in the order given, and strings as `quoted` writes them. A number
   * and a raw value are written as they are given, unread.
   *
   * The values are walked with a list of their own, and not by a call for each, so that an array
   * nested as deep as memory holds is written, as the crate writes it, and no depth reaches the
   * stack.
   */
  compact() {
    return Style.compact().spell(this);
  }
  /**
   * The value laid out over lines, as the Rust crate's `New::indented` writes it, as most tools
   * write a JSON file and `JSON.stringify(value, null, 2)` writes it: each member and element on
   * a line of its own, ended by `lineEnd` and indented by `indent` for each level, `": "` after
   * each key, `[]` and `{}` for an array and an object with nothing in them, and strings as
   * `quoted` writes them. No line end follows the value, and a number and a raw value are
   * written as they are given, unread.
   *
   * The values are walked with a list of their own, as {@link compact} walks them, so no depth
   * reaches the stack.
   */
  indented(indent = 2, lineEnd = "lf") {
    return Style.indented(indent, lineEnd).spell(this);
  }
  /** Its kind alone. */
  toJSON() {
    return { kind: this.#held.kind };
  }
};
inspectedAs(NewValue, "NewValue", (one2) => one2.toJSON());

// packages/ts/json/src/style.ts
function line(space) {
  const at3 = space.lastIndexOf("\n");
  if (at3 === -1) {
    return space;
  }
  return space.slice(space[at3 - 1] === "\r" ? at3 - 1 : at3);
}
var Style = class _Style {
  /**
   * What is before the members of the document's own value: a line's end where they are on lines
   * of their own, and nothing where the document is one line.
   */
  lead;
  /** What one object within another adds to that. */
  indent;
  /** What is between a key and its value, the colon included. */
  colon;
  /**
   * What follows the first comma between members or elements on one line, for an object or
   * array on one line that has no comma of its own to follow.
   */
  comma;
  /** Whether a character beyond ASCII is escaped as `\u`, as some encoders do by default. */
  #wide;
  /** The ASCII punctuation that is escaped, such as `/`, or `<` and `>` in a file meant for HTML. */
  #escape;
  /** Whether `/` is escaped, and as `\/` rather than as its `\u` escape. */
  #shortSlash;
  /** Whether the digits of a `\u` escape are in upper case. */
  #upper;
  /**
   * Whether half of a pair of surrogates is written as U+FFFD, as the text's UTF-8 holds it,
   * rather than as its `\u` escape, which JSON allows and the reader refuses.
   */
  #whole;
  constructor(parts2) {
    this.lead = parts2.lead;
    this.indent = parts2.indent;
    this.colon = parts2.colon;
    this.comma = parts2.comma;
    this.#wide = parts2.wide ?? false;
    this.#escape = parts2.escape ?? /* @__PURE__ */ new Set();
    this.#shortSlash = parts2.shortSlash ?? false;
    this.#upper = parts2.upper ?? false;
    this.#whole = parts2.whole ?? false;
  }
  /**
   * The style of a text that shows `shown`, and `marks` of how it writes its strings, where
   * `layout` says what it does not show. A character is escaped where the text escapes it and
   * never writes it as it is.
   */
  static of(shown, marks, layout) {
    const crlf = shown.crlf || !shown.newline && layout.lineEnd === "crlf";
    let lead2 = crlf ? "\r\n" : "\n";
    let indent = step(layout.indent ?? 2);
    if (shown.space !== void 0) {
      const space = line(shown.space);
      const at3 = space.lastIndexOf("\n") + 1;
      lead2 = space.slice(0, at3);
      indent = space.slice(at3);
    }
    const escape2 = marks.escapedOnly();
    return new _Style({
      lead: lead2,
      indent,
      colon: shown.colon ?? ": ",
      ...shown.comma === void 0 ? {} : { comma: shown.comma },
      wide: marks.wide(),
      escape: escape2,
      shortSlash: marks.shortSlash() && escape2.has(47),
      upper: marks.upper(),
      whole: true
    });
  }
  /** Compact JSON, as `JSON.stringify` writes it: on one line, with no space. */
  static compact() {
    return new _Style({ lead: "", indent: "", colon: ":" });
  }
  /** JSON over lines, each ended by `lineEnd` and indented by `indent` for each level. */
  static indented(indent, lineEnd) {
    return new _Style({
      lead: lineEnd === "crlf" ? "\r\n" : "\n",
      indent: step(indent),
      colon: ": "
    });
  }
  /** What is before the members of an object or array added where `lead` is before its own. */
  inside(lead2) {
    return lead2.includes("\n") ? lead2 + this.indent : this.indent;
  }
  /** What is before the `}` or `]` of such an object or array. */
  end(lead2) {
    return lead2.includes("\n") ? lead2 : this.indent;
  }
  /** `text` as this document writes a string, with the quotes. */
  quote(text2) {
    return `"${this.escape(text2)}"`;
  }
  /**
   * `text` as this document writes the inside of a string. Half of a pair of surrogates, which
   * Rust's text cannot hold, is written in a document as U+FFFD, as its UTF-8 holds it, so that
   * every edit gives a text that reads again; written on its own, compact or over lines, it is
   * its `\u` escape, as `JSON.stringify` writes it.
   */
  escape(text2) {
    let out = "";
    for (const written6 of text2) {
      const half = written6.length === 1 && written6 >= "\uD800" && written6 < "\uE000";
      const character = half && this.#whole ? "\uFFFD" : written6;
      const code = Number(character.codePointAt(0));
      const short = SHORT[character];
      if (short !== void 0) {
        out += short;
      } else if (code === 47 && this.#shortSlash) {
        out += String.raw`\/`;
      } else if (code < 32 || this.#escapes(code)) {
        out += this.#unicode(character);
      } else {
        out += character;
      }
    }
    return out;
  }
  /** Whether `code`, which JSON lets a string hold as it is, is escaped in this document. */
  #escapes(code) {
    if (code < 128) {
      return this.#escape.has(code);
    }
    return this.#wide || code >= 55296 && code < 57344;
  }
  /** `character` as `\u` escapes, two for one beyond the first plane. */
  #unicode(character) {
    let out = "";
    for (let at3 = 0; at3 < character.length; at3 += 1) {
      const hex3 = character.charCodeAt(at3).toString(16).padStart(4, "0");
      out += String.raw`\u${this.#upper ? upper(hex3) : hex3}`;
    }
    return out;
  }
  /**
   * `value` as this document writes it, where `lead` is before it: by default its own, which is
   * before the members of a value written on its own.
   *
   * The value is the caller's and may nest as deep as it likes, so it is written with a list of
   * what is open rather than a call for each level.
   */
  spell(value, lead2 = this.lead) {
    const open = [];
    let out = this.#start(value, lead2, open);
    for (let frame = open.at(-1); frame !== void 0; frame = open.at(-1)) {
      const next = frame.rest.next();
      if (next.done === true) {
        out += this.end(frame.lead) + frame.close;
        open.pop();
        continue;
      }
      const [key, item] = next.value;
      out += (frame.first ? "" : ",") + frame.inside;
      frame.first = false;
      if (key !== void 0) {
        out += this.quote(key) + this.colon;
      }
      out += this.#start(item, frame.inside, open);
    }
    return out;
  }
  /** A scalar written whole, or the bracket that opens an array or object, which it opens. */
  #start(value, lead2, open) {
    const held3 = NewValue.held(value);
    switch (held3.kind) {
      case "null":
        return "null";
      case "bool":
        return String(held3.value);
      case "number":
      case "raw":
        return held3.text;
      case "string":
        return this.quote(held3.text);
      case "array":
        return this.#open(
          held3.items.map((item) => [void 0, item]),
          ["[", "]"],
          [lead2, open]
        );
      case "object":
        return this.#open(held3.members, ["{", "}"], [lead2, open]);
    }
  }
  /** `[]` or `{}` where there is nothing in it, or else its opening bracket, with it opened. */
  #open(rest, [opening, close], [lead2, open]) {
    if (rest.length === 0) {
      return opening + close;
    }
    open.push({ rest: rest.values(), lead: lead2, inside: this.inside(lead2), first: true, close });
    return opening;
  }
  /** `value` within an object for each of `keys`, one within the other, where `lead` is before the outermost. */
  chain(keys, value, lead2) {
    const leads = [];
    let out = "";
    let current = lead2;
    for (const key of keys) {
      const inside = this.inside(current);
      out += `{${inside}${this.quote(key)}${this.colon}`;
      leads.push(current);
      current = inside;
    }
    out += this.spell(value, current);
    for (const outer of leads.reverse()) {
      out += `${this.end(outer)}}`;
    }
    return out;
  }
};
function step(indent) {
  return indent === "tab" ? "	" : " ".repeat(indent);
}
var SHORT = {
  '"': String.raw`\"`,
  "\\": String.raw`\\`,
  "\n": String.raw`\n`,
  "\r": String.raw`\r`,
  "	": String.raw`\t`,
  "\b": String.raw`\b`,
  "\f": String.raw`\f`
};

// packages/ts/json/src/live.ts
var Value = class {
  /** The space after the value before it, and the comma after that: the first has neither. */
  trail = NONE;
  comma = NONE;
  /** The space before it, or before its key, after the bracket or comma before it. */
  gap = NONE;
  /** What its key says. An element has none. */
  name = "";
  key = NONE;
  /** What is between its key and it, the colon included. */
  colon = NONE;
  inner;
  /** The array or object it is in, where it is the topmost there. */
  holder;
  /** The one above it among those next to it, and the topmost of those below it on each side. */
  up;
  earlier;
  later;
  // What it and those below it come to, which {@link refresh} counts before any is read.
  /** How many it and those below it are. */
  count = 1;
  /** What they come to, with everything in them. */
  total = NONE;
  constructor(inner) {
    this.inner = inner;
  }
};
var GAP = 2;
var KEY = 3;
var INNER = 5;
var ROOM = 7;
var END = 9;
function pieces(value) {
  const { trail, comma, gap, key, colon, inner } = value;
  const { text: text2, top, room, close } = inner;
  return [trail, comma, gap, key, colon, text2, top ?? NONE, room, close];
}
function extent(parts2) {
  return parts2.reduce(
    (all2, part) => after(all2, part instanceof Value ? part.total : part),
    NONE
  );
}
function spans(parts2) {
  const found = [];
  const left = [...parts2].reverse();
  for (let next = left.pop(); next !== void 0; next = left.pop()) {
    if (next instanceof Span) {
      if (next.bytes > 0) {
        found.push(next);
      }
    } else if (next instanceof Three) {
      left.push(...[...next.parts].reverse());
    } else {
      left.push(next.later ?? NONE, ...pieces(next).reverse(), next.earlier ?? NONE);
    }
  }
  return found;
}
function bytesOf2(parts2) {
  return joined(spans(parts2).map((span) => span.slice()));
}
function count(top) {
  return top?.count ?? 0;
}
function refresh(value) {
  const { earlier, later, name: name3, inner } = value;
  const itself = pieces(value);
  value.count = count(earlier) + 1 + count(later);
  value.total = extent([earlier ?? NONE, ...itself, later ?? NONE]);
  value.first = earlier?.first ?? name3;
  value.last = later?.last ?? name3;
  value.keyed = isKeyed(value);
  value.inline = isInline(value);
  value.sorted = byBytes(earlier?.last ?? name3, name3) <= 0 && byBytes(name3, later?.first ?? name3) <= 0;
  for (const below of [earlier, later]) {
    if (below !== void 0) {
      below.up = value;
      value.sorted &&= below.sorted;
    }
  }
  for (const part of [earlier, later, inner.top]) {
    value.keyed ||= part?.keyed === true;
    value.inline ||= part?.inline === true;
  }
}
function isKeyed(value) {
  return value.key.bytes > 0;
}
function isInline(value) {
  return value.comma.bytes > 0 && !value.gap.newline;
}
function changed(value) {
  for (let at3 = value; at3 !== void 0; at3 = at3.up ?? at3.holder) {
    refresh(at3);
  }
}
function hold(holder, top) {
  holder.inner.top = top;
  if (top !== void 0) {
    top.holder = holder;
    top.up = void 0;
  }
}
function split2(top, index) {
  if (top === void 0) {
    return [void 0, void 0];
  }
  const ahead = count(top.earlier);
  if (index <= ahead) {
    const [one3, other2] = split2(top.earlier, index);
    top.earlier = other2;
    refresh(top);
    return [one3, top];
  }
  const [one2, other] = split2(top.later, index - ahead - 1);
  top.later = one2;
  refresh(top);
  return [top, other];
}
function place(value) {
  let ahead = count(value.earlier);
  for (let at3 = value; at3.up !== void 0; at3 = at3.up) {
    if (at3.up.later === at3) {
      ahead += at3.up.count - at3.count;
    }
  }
  return ahead;
}
function named3(names2, value) {
  const all2 = [...names2.get(value.name) ?? [], value];
  names2.set(
    value.name,
    all2.toSorted((one2, other) => place(one2) - place(other))
  );
}
function listed(names2, name3, value) {
  const twins = names2.get(name3);
  if (twins === void 0) {
    names2.set(name3, [value]);
  } else {
    twins.push(value);
  }
}
var Live = class {
  /** The text's own value. */
  root;
  /** What follows it. */
  #rest;
  #source;
  /** What chance is drawn from. Any start but 0 will do, and the same one answers alike. */
  #seed = 1;
  constructor(source) {
    const { bytes: bytes4, root: root2 } = source;
    this.#source = source;
    this.root = this.#built(source);
    this.root.gap = new Span(bytes4, 0, root2.span[0]);
    this.#rest = new Span(bytes4, root2.span[1]);
    refresh(this.root);
  }
  /** The limits it is read and edited within. */
  get limits() {
    return this.#source.limits;
  }
  /** How many bytes it is. */
  get size() {
    return this.#whole().bytes;
  }
  /** Each part of it, in order. */
  spans() {
    return spans([this.root, this.#rest]);
  }
  /** How it writes what is between its values, and its strings. */
  style() {
    const { newline, crlf } = this.#whole();
    return Style.of(
      {
        newline,
        crlf,
        space: this.nth(this.root, 0)?.gap.text(),
        colon: this.#find("keyed", isKeyed)?.colon.text(),
        comma: this.#find("inline", isInline)?.gap.text()
      },
      this.#source.marks,
      this.#source.layout
    );
  }
  /** The text before `value`, and its first `parts` {@link pieces}. */
  before(value, parts2) {
    let ahead = extent([value.earlier ?? NONE, ...pieces(value).slice(0, parts2)]);
    let at3 = value;
    for (; ; ) {
      const { up, holder } = at3;
      if (up?.later === at3) {
        ahead = after(extent([up.earlier ?? NONE, ...pieces(up)]), ahead);
      } else if (up === void 0 && holder !== void 0) {
        const opening = pieces(holder).slice(0, INNER + 1);
        ahead = after(extent([holder.earlier ?? NONE, ...opening]), ahead);
      }
      const next = up ?? holder;
      if (next === void 0) {
        return ahead;
      }
      at3 = next;
    }
  }
  /** How many bytes `value` is. */
  width(value) {
    return extent(pieces(value).slice(INNER)).bytes;
  }
  /** How many values `holder` has. */
  count(holder) {
    return count(holder.inner.top);
  }
  /** The value at `index` of `holder`. */
  nth(holder, index) {
    let at3 = holder.inner.top;
    let left = index;
    while (at3 !== void 0) {
      const ahead = count(at3.earlier);
      if (left < ahead) {
        at3 = at3.earlier;
      } else if (left > ahead) {
        left -= ahead + 1;
        at3 = at3.later;
      } else {
        return at3;
      }
    }
    return void 0;
  }
  /**
   * Where a member of `key` goes among those of `object`, which has none of it: where it belongs
   * when there are more than one and their keys are in order, and otherwise after the last. Keys
   * are in order as their UTF-8 is, as the Rust crate orders them.
   */
  ordered(object2, key) {
    const { top } = object2.inner;
    if (count(top) < 2 || top?.sorted === false) {
      return count(top);
    }
    const written6 = lossy(utf8(key));
    let ahead = 0;
    for (let at3 = top; at3 !== void 0; ) {
      if (byBytes(at3.name, written6) < 0) {
        ahead += count(at3.earlier) + 1;
        at3 = at3.later;
      } else {
        at3 = at3.earlier;
      }
    }
    return ahead;
  }
  /** What is wrong with an edit, `kind`, `skip` bytes after the text `ahead`. */
  refused(kind, ahead, limit = 0, skip2 = 0) {
    return new JsonError(kind, ahead.lines + 1, ahead.bytes + skip2, limit);
  }
  /** Writes `text` in place of `value`. */
  write(value, text2) {
    this.#forget(pieces(value).slice(INNER));
    value.inner = this.#read(text2).inner;
    hold(value, value.inner.top);
    changed(value);
  }
  /** Writes `text` between the quotes of the string `value`. */
  fill(value, text2) {
    const quotes = value.inner.text;
    this.write(value, `"${text2}"`);
    value.inner.text = requoted(quotes, new Span(utf8(text2)));
  }
  /** Writes `text` between the quotes of the key of `value`, a member of `object`. */
  rename(object2, value, text2) {
    this.#forget([value.key]);
    object2.inner.names.delete(value.name);
    value.name = String(this.#read(`"${text2}"`).inner.said);
    value.key = requoted(value.key, new Span(utf8(text2)));
    named3(object2.inner.names, value);
    changed(value);
  }
  /** Adds a member to `object` before the one at `index`, or after the last. */
  insert(object2, index, { member: member2, space, trail }) {
    const made = this.#read(member2.value);
    made.name = String(this.#read(member2.key).inner.said);
    made.key = new Span(utf8(member2.key));
    made.colon = new Span(utf8(member2.colon));
    made.gap = new Span(utf8(space));
    const next = this.nth(object2, index);
    const [before, comma] = [new Span(utf8(trail)), new Span(utf8(","))];
    if (this.count(object2) === 0) {
      object2.inner.room = before;
    } else if (next === void 0) {
      [made.trail, made.comma] = [before, comma];
    } else {
      [made.trail, made.comma] = [next.trail, next.comma];
      [next.trail, next.comma] = [before, comma];
      if (index === 0) {
        [made.gap, next.gap] = [next.gap, made.gap];
      }
    }
    refresh(made);
    const [one2, other] = split2(object2.inner.top, index);
    hold(object2, this.#merged(this.#merged(one2, made), other));
    named3(object2.inner.names, made);
    changed(next ?? made);
  }
  /** Takes `value` out of `holder`, with one comma and the space between it and its neighbour. */
  remove(holder, value) {
    const index = place(value);
    const next = this.nth(holder, index + 1);
    if (isKeyed(value)) {
      this.#forget([value.key]);
      holder.inner.names.delete(value.name);
    }
    this.#forget(pieces(value).slice(INNER));
    const [one2, rest] = split2(holder.inner.top, index);
    hold(holder, this.#merged(one2, split2(rest, 1)[1]));
    if (next === void 0) {
      holder.inner.room = new Three(NONE, value.trail, holder.inner.room);
    } else {
      next.trail = value.trail;
      if (index === 0) {
        [next.gap, next.comma] = [value.gap, NONE];
      }
    }
    changed(next ?? holder);
  }
  /** What all of it comes to. */
  #whole() {
    return extent([this.root, this.#rest]);
  }
  /**
   * The first value, at any depth and in the order they are written, that by itself `has` what
   * `flag` says some of those below a value have.
   */
  #find(flag, has) {
    let at3 = this.root.inner.top;
    while (at3 !== void 0) {
      if (at3.earlier?.[flag] === true) {
        at3 = at3.earlier;
      } else if (has(at3)) {
        return at3;
      } else {
        at3 = at3.inner.top?.[flag] === true ? at3.inner.top : at3.later;
      }
    }
    return void 0;
  }
  /** `text`, one value as an edit writes it, with what its strings show counted. */
  #read(text2) {
    const source = unbounded(text2);
    this.#source.marks.count(source.marks, 1);
    return this.#built(source);
  }
  /** Takes away what the strings of `parts`, a value or a key, show. */
  #forget(parts2) {
    this.#source.marks.count(unbounded(lossy(bytesOf2(parts2))).marks, -1);
  }
  /** The value `source` is, and everything in it. */
  #built({ bytes: bytes4, root: root2 }) {
    const whole7 = new Value(innerOf(bytes4, root2));
    const made = [[whole7, root2, []]];
    for (const [value, node, children2] of made) {
      let end2 = node.span[0] + 1;
      for (const child2 of node.children) {
        const one2 = childOf(bytes4, child2, children2.length > 0 ? end2 : void 0);
        if (child2.key !== void 0) {
          listed(value.inner.names, child2.key.name, one2);
        }
        end2 = child2.span[1];
        children2.push(one2);
        made.push([one2, child2, []]);
      }
      if (node.kind === "array" || node.kind === "object") {
        value.inner.room = new Span(bytes4, end2, node.span[1] - 1);
      }
    }
    for (const [value, , children2] of made.reverse()) {
      hold(value, grown(children2));
    }
    return whole7;
  }
  /** The values under `one` and then those under `other`, in one tree. */
  #merged(one2, other) {
    if (one2 === void 0 || other === void 0) {
      return one2 ?? other;
    }
    if (this.#chance(one2.count + other.count) < one2.count) {
      one2.later = this.#merged(one2.later, other);
      refresh(one2);
      return one2;
    }
    other.earlier = this.#merged(one2, other.earlier);
    refresh(other);
    return other;
  }
  /** A whole number below `most`, by Marsaglia's xorshift. */
  #chance(most) {
    this.#seed ^= this.#seed << 13;
    this.#seed ^= this.#seed >>> 17;
    this.#seed ^= this.#seed << 5;
    return (this.#seed >>> 0) % most;
  }
};
function written5({ key, colon, value }) {
  return key + colon + value;
}
function unbounded(text2) {
  return parse(text2, new Limits6(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER)).source;
}
function childOf(bytes4, child2, end2) {
  const { gap, key, span } = child2;
  const one2 = new Value(innerOf(bytes4, child2));
  if (end2 !== void 0) {
    one2.trail = new Span(bytes4, end2, gap - 1);
    one2.comma = new Span(bytes4, gap - 1, gap);
  }
  one2.gap = new Span(bytes4, gap, child2.start());
  if (key !== void 0) {
    one2.name = key.name;
    one2.key = new Span(bytes4, ...key.span);
    one2.colon = new Span(bytes4, key.span[1], span[0]);
  }
  return one2;
}
function innerOf(bytes4, { kind, said, span: [start, end2] }) {
  const holds7 = kind === "array" || kind === "object";
  return {
    kind,
    said,
    text: new Span(bytes4, start, holds7 ? start + 1 : end2),
    top: void 0,
    names: /* @__PURE__ */ new Map(),
    room: NONE,
    close: holds7 ? new Span(bytes4, end2 - 1, end2) : NONE
  };
}
function grown(values) {
  const middle = Math.floor(values.length / 2);
  const top = values[middle];
  if (top !== void 0) {
    top.earlier = grown(values.slice(0, middle));
    top.later = grown(values.slice(middle + 1));
    refresh(top);
  }
  return top;
}

// packages/ts/json/src/edit.ts
var NUMBER2 = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$/;
var Planner = class {
  #live;
  constructor(live) {
    this.#live = live;
  }
  /** As `Document.set`. */
  set(path2, value) {
    const live = this.#live;
    const at3 = this.#resolve(path2);
    this.#check(value, path2.length, at3);
    if (same3(at3, value)) {
      return nothing();
    }
    const held3 = NewValue.held(value);
    const style = live.style();
    const ahead = live.before(at3, INNER);
    const width = live.width(at3);
    if (at3.inner.kind === "string" && held3.kind === "string") {
      const text3 = style.escape(held3.text);
      return this.#planned({ ahead, skip: 1, width: width - 2, text: text3 }, () => {
        live.fill(at3, text3);
      });
    }
    const text2 = style.spell(value, lead(style, path2, at3));
    return this.#planned({ ahead, skip: 0, width, text: text2 }, () => {
      live.write(at3, text2);
    });
  }
  /** As `Document.put`. */
  put(path2, value) {
    let at3 = this.#live.root;
    for (const [taken5, step2] of path2.entries()) {
      const [next, wrong] = this.#stepInto(at3, step2);
      if (next !== void 0) {
        at3 = next;
        continue;
      }
      const rest = path2.slice(taken5 + 1);
      const keys = rest.filter((key) => typeof key === "string");
      if (wrong !== "no_path" || typeof step2 !== "string" || keys.length < rest.length) {
        throw this.#refused(wrong, at3);
      }
      this.#check(value, taken5 + 1 + keys.length, at3);
      const index = this.#live.ordered(at3, step2);
      return this.#add(
        { path: path2.slice(0, taken5), object: at3, index },
        step2,
        (style, before) => style.chain(keys, value, before)
      );
    }
    return this.set(path2, value);
  }
  /** As `Document.insert`. */
  insert(path2, key, value) {
    const object2 = this.#object(path2, key);
    return this.#insertInto(
      { path: path2, object: object2, index: this.#live.ordered(object2, key) },
      key,
      value
    );
  }
  /** As `Document.insertAt`. */
  insertAt(path2, index, key, value) {
    if (!Number.isInteger(index) || index < 0) {
      throw new RangeError(`${index} is no place among the members of an object`);
    }
    const object2 = this.#object(path2, key);
    if (index > this.#live.count(object2)) {
      throw this.#refused("no_path", object2);
    }
    return this.#insertInto({ path: path2, object: object2, index }, key, value);
  }
  /** As `Document.remove`. */
  remove(path2) {
    const live = this.#live;
    const at3 = this.#resolve(path2);
    const step2 = path2.at(-1);
    if (step2 === void 0) {
      throw this.#refused("no_path", at3);
    }
    const holder = this.#resolve(path2.slice(0, -1));
    const gone = [...holder.inner.names.get(at3.name) ?? [at3]];
    return {
      edits: this.#taken(holder, gone),
      make: () => {
        for (const value of gone) {
          live.remove(holder, value);
        }
      }
    };
  }
  /** As `Document.rename`. */
  rename(path2, key) {
    const live = this.#live;
    const at3 = this.#resolve(path2);
    const old = path2.at(-1);
    if (typeof old !== "string") {
      throw this.#refused(old === void 0 ? "no_path" : "mismatch", at3);
    }
    if (old === key) {
      return nothing();
    }
    const object2 = this.#resolve(path2.slice(0, -1));
    const { names: names2 } = object2.inner;
    const [wrong] = [old, key].flatMap((name3) => names2.get(name3) ?? []).filter((other) => other !== at3).sort((one2, other) => place(one2) - place(other));
    if (wrong !== void 0) {
      const kind = wrong.name === old ? "duplicate_key" : "key_exists";
      throw live.refused(kind, live.before(wrong, KEY));
    }
    const text2 = live.style().escape(key);
    const ahead = live.before(at3, KEY);
    return this.#planned({ ahead, skip: 1, width: at3.key.bytes - 2, text: text2 }, () => {
      live.rename(object2, at3, text2);
    });
  }
  /** The value one `step` into `at`, or what is wrong with the step. */
  #stepInto(at3, step2) {
    const { kind, names: names2 } = at3.inner;
    if (kind !== (typeof step2 === "string" ? "object" : "array")) {
      return [void 0, "mismatch"];
    }
    const found = typeof step2 === "string" ? names2.get(step2)?.at(-1) : this.#live.nth(at3, step2);
    return found === void 0 ? [void 0, "no_path"] : [found, void 0];
  }
  /** The value `path` names. */
  #resolve(path2) {
    let at3 = this.#live.root;
    for (const step2 of path2) {
      const [next, wrong] = this.#stepInto(at3, step2);
      if (next === void 0) {
        throw this.#refused(wrong, at3);
      }
      at3 = next;
    }
    return at3;
  }
  /** The object `path` names, which has no member of `key`. */
  #object(path2, key) {
    const at3 = this.#resolve(path2);
    if (at3.inner.kind !== "object") {
      throw this.#refused("mismatch", at3);
    }
    const [member2] = this.#stepInto(at3, key);
    if (member2 !== void 0) {
      throw this.#live.refused("key_exists", this.#live.before(member2, KEY));
    }
    return at3;
  }
  /** The bytes taken out with `gone`, values of `holder` in the order they are written. */
  #taken(holder, gone) {
    const live = this.#live;
    const all2 = gone.length === live.count(holder);
    const ranges = [];
    for (const [before, value] of gone.entries()) {
      const [start, end2] = this.#range(holder, value, place(value) === before, all2);
      const last = ranges.at(-1);
      if (last?.[1] === start) {
        last[1] = end2;
      } else {
        ranges.push([start, end2]);
      }
    }
    const edits = new Edits();
    for (const [start, end2] of ranges) {
      edits.replace(start, end2, "");
    }
    return edits;
  }
  /**
   * The bytes `value` of `holder` takes with it when it goes, where it is `first` of those that
   * go to have none before it that stays, and `all` its values go.
   */
  #range(holder, value, first2, all2) {
    const live = this.#live;
    const index = place(value);
    const [parts2, comma] = first2 ? [KEY, 0] : [GAP, 1];
    const next = live.nth(holder, index + 1);
    const start = live.before(value, all2 && index === 0 ? GAP : parts2).bytes - comma;
    if (next === void 0) {
      return [start, live.before(value, END).bytes];
    }
    return [start, live.before(next, parts2).bytes - comma];
  }
  /** Adds a member of `key` and `value` at `at`. */
  #insertInto(at3, key, value) {
    this.#check(value, at3.path.length + 1, at3.object);
    return this.#add(at3, key, (style, before) => style.spell(value, before));
  }
  /**
   * Adds a member of `key` at `at`, whose value `write` writes where the space before the member
   * is the text it is given.
   */
  #add({ path: path2, object: object2, index }, key, write2) {
    const live = this.#live;
    const style = live.style();
    const member2 = (before) => ({
      key: style.quote(key),
      colon: style.colon,
      value: write2(style, before)
    });
    const first2 = live.nth(object2, 0);
    if (first2 === void 0) {
      const outer = lead(style, path2, object2);
      const space2 = style.inside(outer);
      const added2 = { member: member2(space2), space: space2, trail: style.end(outer) };
      const text3 = space2 + written5(added2.member) + added2.trail;
      const width = live.width(object2) - 2;
      const ahead2 = live.before(object2, INNER);
      return this.#planned({ ahead: ahead2, skip: 1, width, text: text3 }, () => {
        live.insert(object2, index, added2);
      });
    }
    const [trail, space] = this.#separator(style, object2, first2, index);
    const next = live.nth(object2, index);
    const added = {
      member: member2(index === 0 ? line(first2.gap.text()) : space),
      space,
      trail
    };
    const it = written5(added.member);
    const [ahead, text2] = spot(live, object2, next, index, [trail, it, space]);
    return this.#planned({ ahead, skip: 0, width: 0, text: text2 }, () => {
      live.insert(object2, index, added);
    });
  }
  /**
   * The space after and before the comma nearest `index` in `object`, each from its last line on.
   * Where there is no comma, there is none after, and the space before is that after the opening
   * bracket, or, where that is on one line, what follows the text's first comma on one line.
   */
  #separator(style, object2, first2, index) {
    const live = this.#live;
    const next = live.nth(object2, Math.min(Math.max(index, 1), live.count(object2) - 1));
    if (next !== void 0 && next !== first2) {
      return [line(next.trail.text()), line(next.gap.text())];
    }
    const space = line(first2.gap.text());
    return ["", first2.gap.newline ? space : style.comma ?? space];
  }
  /**
   * Refuses `value` where it is no JSON, or would nest deeper than the limits allow with
   * `around` arrays and objects around it.
   *
   * A raw value is read as a document of its own, with the room in depth its place leaves, and
   * must be one value with nothing around it, not even space: what is added is laid out by this
   * document, and a raw value's inside is the only layout it keeps.
   */
  #check(value, around2, at3) {
    const { depth, spelled, raw } = measure(value);
    if (!spelled) {
      throw this.#refused("spelling", at3);
    }
    const { limits } = this.#live;
    const limit = limits.mostDepth();
    if (around2 + depth > limit) {
      throw this.#refused("too_deep", at3, limit);
    }
    for (const [text2, inner] of raw) {
      const room = new Limits6(limits.mostBytes(), limit - (around2 + inner));
      try {
        if (parse(text2, room).root().span.join() === `0,${utf8(text2).length}`) {
          continue;
        }
      } catch (error_) {
        if (error_ instanceof JsonError && error_.kind === "too_deep") {
          throw this.#refused("too_deep", at3, limit);
        }
        if (error_ instanceof JsonError && error_.kind === "too_large") {
          throw this.#refused("too_large", at3, limits.mostBytes());
        }
      }
      throw this.#refused("spelling", at3);
    }
  }
  /** The edit that makes `written`, unless it makes the text longer than the limits allow. */
  #planned({ ahead, skip: skip2, width, text: text2 }, make) {
    const limit = this.#live.limits.mostBytes();
    const start = ahead.bytes + skip2;
    const edits = new Edits();
    edits.replace(start, start + width, text2);
    if (edits.lengthAfter(this.#live.size) > limit) {
      throw this.#live.refused("too_large", ahead, limit, skip2);
    }
    return { edits, make };
  }
  #refused(kind, at3, limit = 0) {
    return this.#live.refused(kind, this.#live.before(at3, INNER), limit);
  }
};
function spot(live, object2, next, index, [trail, it, space]) {
  if (next === void 0) {
    return [live.before(object2, ROOM), `${trail},${space}${it}`];
  }
  if (index === 0) {
    return [live.before(next, KEY), `${it}${trail},${space}`];
  }
  return [live.before(next, GAP), `${space}${it}${trail},`];
}
function nothing() {
  return { edits: new Edits(), make: () => void 0 };
}
function lead(style, path2, at3) {
  return path2.length === 0 ? style.lead : line(at3.gap.text());
}
function same3({ inner }, value) {
  const held3 = NewValue.held(value);
  switch (held3.kind) {
    case "null":
      return inner.kind === "null";
    case "bool":
      return inner.said === held3.value;
    case "number":
    case "string":
      return inner.kind === held3.kind && inner.said === held3.text;
    default:
      return false;
  }
}
function measure(value) {
  const measured = { depth: 0, spelled: true, raw: [] };
  const pending = [[value, 0]];
  for (let next = pending.pop(); next !== void 0; next = pending.pop()) {
    const [one2, depth] = next;
    const held3 = NewValue.held(one2);
    if (held3.kind === "number") {
      measured.spelled &&= NUMBER2.test(held3.text);
    } else if (held3.kind === "raw") {
      measured.raw.push([held3.text, depth]);
    } else if (held3.kind === "array" || held3.kind === "object") {
      measured.depth = Math.max(measured.depth, depth + 1);
      const inner = held3.kind === "array" ? held3.items : held3.members.map(([, item]) => item);
      pending.push(...inner.map((item) => [item, depth + 1]));
    }
  }
  return measured;
}

// packages/ts/json/src/document.ts
var JsonNumber = class {
  written;
  constructor(written6) {
    this.written = written6;
  }
  /** Nothing: what it is is its class, and what it says is not shown. */
  toJSON() {
    return {};
  }
};
inspectedAs(JsonNumber, "JsonNumber", (one2) => one2.toJSON());
var JsonObject2 = class {
  #members;
  constructor(members) {
    this.#members = members;
  }
  /**
   * The value of the member `name`, where it has one that is not `null`: a writer that writes
   * `null` means it has no value to give.
   */
  member(name3) {
    return this.#members.get(name3) ?? void 0;
  }
  /** Whether it has the member `name`, `null` or not. */
  has(name3) {
    return this.#members.has(name3);
  }
  /** Each member, its key and its value, in the order they are written. */
  members() {
    return [...this.#members];
  }
  /** How many members it has, and not what they say. */
  toJSON() {
    return { members: this.#members.size };
  }
};
inspectedAs(JsonObject2, "JsonObject", (one2) => one2.toJSON());
var ReadKey = class {
  name;
  span;
  /** @internal */
  constructor(name3, span) {
    this.name = name3;
    this.span = span;
  }
  /** Where it is written: an object may be keyed by a token. */
  toJSON() {
    return { span: this.span };
  }
};
inspectedAs(ReadKey, "Key", (one2) => one2.toJSON());
var ReadNode = class {
  kind;
  span;
  key;
  said;
  children;
  shadowed;
  /**
   * Where the space before it, or before its key, begins: just after the `[`, `{` or `,` before
   * it, and for the document's own value after a byte order mark.
   *
   * @internal
   */
  gap;
  /**
   * The array or object it is in, and nothing for the document's own value.
   *
   * @internal
   */
  parent;
  /**
   * Its key's name, or its index among its array's items, and nothing for the document's own
   * value.
   *
   * @internal
   */
  step;
  /** @internal */
  constructor(node) {
    this.kind = node.kind;
    this.span = node.span;
    this.key = node.key;
    this.said = node.said;
    this.children = node.children;
    this.shadowed = node.shadowed;
    this.gap = node.gap;
    this.parent = node.parent;
    this.step = node.step;
  }
  get path() {
    return pathOf(this);
  }
  /**
   * Where its member or element starts: at its key, where it has one.
   *
   * @internal
   */
  start() {
    return this.key?.span[0] ?? this.span[0];
  }
  name() {
    return this.key?.name ?? "";
  }
  nanoseconds(unit) {
    return this.kind === "number" && typeof this.said === "string" ? readDecimalDuration(this.said, unit) : void 0;
  }
  /** Its kind and its span. */
  toJSON() {
    return { kind: this.kind, span: this.span };
  }
};
inspectedAs(ReadNode, "Node", (one2) => one2.toJSON());
function pathOf(node) {
  const steps = [];
  for (let at3 = node; at3 !== void 0; at3 = at3.parent) {
    if (at3.step !== void 0) {
      steps.push(at3.step);
    }
  }
  return steps.reverse();
}
var Document2 = class {
  /** Every value, in the order it starts in the text, the root first. */
  values;
  /** Each key an earlier member of its object has, as the spans of the earlier key and its own. */
  duplicates;
  /** @internal */
  source;
  #planner;
  /** @internal */
  constructor(source, duplicates) {
    this.source = source;
    this.values = source.values;
    this.duplicates = duplicates;
  }
  /** The value the text is. */
  root() {
    return this.source.root;
  }
  /**
   * Replaces the value `path` names with `value`, written as this document writes one. A string
   * stays between its own quotes. A value that already says what `value` says, however it is
   * written, is left as it is: `"b"` set to `b` changes nothing.
   *
   * @throws {JsonError} `no_path` or `mismatch` where the path leads nowhere, `spelling` for a
   * number JSON does not spell so or a raw value that is not one JSON value, and `too_large` or
   * `too_deep` where the text would pass the document's limits
   */
  set(path2, value) {
    return this.#plan().set(path2, value).edits;
  }
  /**
   * Sets the value `path` names, as {@link set} does, and adds the keys on the way that are
   * missing, each as an object within the one before, in the place {@link insert} chooses.
   *
   * @throws {JsonError} as {@link set}; an index that is missing is `no_path`: no element is
   * added to an array
   */
  put(path2, value) {
    return this.#plan().put(path2, value).edits;
  }
  /**
   * Adds a member of `key` and `value` to the object `path` names, in the object's own layout:
   * on a line of its own where its members are, with their indentation and the space they have
   * around their commas. Where the object has more than one member and their keys are in order,
   * the member goes where its key belongs in that order, and otherwise last.
   *
   * @throws {JsonError} `no_path` or `mismatch` where the path leads to no object, `key_exists`
   * where the object has the key, and as {@link set} for the value
   */
  insert(path2, key, value) {
    return this.#plan().insert(path2, key, value).edits;
  }
  /**
   * Adds a member as {@link insert} does, at `index` among the object's members: 0 for the
   * first, and the number of members for after the last.
   *
   * @throws {JsonError} as {@link insert}, and `no_path` where `index` is past the last member
   * @throws {RangeError} where `index` is not a whole number, or is negative
   */
  insertAt(path2, index, key, value) {
    return this.#plan().insertAt(path2, index, key, value).edits;
  }
  /**
   * Takes out the member or element `path` names, with one comma and the space between it and
   * its neighbour. Every member of its object with the same key goes too, so that no value it hid
   * comes back.
   *
   * @throws {JsonError} `no_path` or `mismatch` where the path leads nowhere, and `no_path` for
   * the empty path: the document's own value is no member or element
   */
  remove(path2) {
    return this.#plan().remove(path2).edits;
  }
  /**
   * Gives the member `path` names the key `key`, written as this document writes one, between
   * the key's own quotes.
   *
   * @throws {JsonError} `no_path` or `mismatch` where the path leads to no member, `key_exists`
   * where another member of the object has `key`, and `duplicate_key` where another has the key
   * it has: that one's value would be read in its place
   */
  rename(path2, key) {
    return this.#plan().rename(path2, key).edits;
  }
  /** What its edits are planned with, its values put in a tree once. */
  #plan() {
    this.#planner ??= new Planner(new Live(this.source));
    return this.#planner;
  }
  /**
   * What the text says. It throws `repeated` where an object has a key twice: some readers take
   * the first and others the last, so the text says two things.
   */
  value() {
    return valueOf(unique(this).root());
  }
  /**
   * Its value written as RFC 8785 writes it, as the Rust crate's `Document::canonical` writes
   * it: members sorted by their keys' UTF-16 code units, no space, strings escaped only where
   * JSON must, and every number as ECMAScript writes the double it reads as. An integer that no
   * double holds is refused unless `integers` is `rounded`.
   *
   * @throws {JsonError} `repeated` for an object with a key more than once, since RFC 8785 asks
   * for each key once and readers differ on which value of two they keep; `overflow` for a number
   * past the largest double; and `inexact` for an integer that `integers` refuses. Each is at the
   * value that has no canonical form.
   */
  canonical(integers2 = "exact") {
    return canonical(this.source, this.source.root, integers2);
  }
  /** How long the text is and how many values it has, and not what they say. */
  toJSON() {
    return { bytes: this.source.bytes.length, values: this.values.length };
  }
};
inspectedAs(Document2, "Document", (one2) => one2.toJSON());
function valueOf(node) {
  const made = [];
  const left = [[node, false]];
  let last = null;
  const make = (at3, said) => {
    made.push([at3.name(), said]);
    last = said;
  };
  for (let next = left.pop(); next !== void 0; next = left.pop()) {
    const [at3, read7] = next;
    const { children: children2 } = at3;
    if (at3.kind !== "array" && at3.kind !== "object") {
      make(at3, scalar(at3));
    } else if (read7) {
      const values = made.splice(made.length - children2.length);
      make(
        at3,
        at3.kind === "array" ? values.map(([, value]) => value) : new JsonObject2(new Map(values))
      );
    } else {
      left.push([at3, true]);
      for (const child2 of children2.toReversed()) {
        left.push([child2, false]);
      }
    }
  }
  return last;
}
function scalar(node) {
  return node.kind === "number" ? new JsonNumber(node.said) : node.said ?? null;
}
function unique(document) {
  const [first2] = document.duplicates;
  if (first2 !== void 0) {
    throw new JsonError("repeated", document.source.bytes, first2[1][0]);
  }
  return document;
}

// packages/ts/webhook/src/unique.ts
function uniqueTree(bytes4) {
  const text2 = textOf(bytes4);
  if (text2 === void 0) {
    return void 0;
  }
  try {
    parseUnique(text2, new Limits6(bytes4.length));
  } catch (error) {
    return error instanceof JsonError && error.kind === "repeated" ? "repeated" : void 0;
  }
  return jsonTree(bytes4);
}
function uniqueValue(bytes4) {
  const read7 = uniqueTree(bytes4);
  return read7 === "repeated" ? void 0 : read7?.[0];
}

// packages/ts/webhook/src/delivery.ts
var MOST_SIGNATURES = 16;
var MOST_TOLERANCE = 1200;
var DECODED = /%(?:3A|2F|3F|40|21|24|27|28|29|2A|2C|3B)/g;
function all(headers, name3) {
  return Array.from(headers).filter(([held3]) => lower(held3) === lower(name3)).map(([, value]) => value);
}
function one(headers, name3) {
  const [value, second2] = all(headers, name3);
  if (value === void 0) {
    throw new Refused2("missing", name3);
  }
  if (second2 !== void 0) {
    throw new Refused2("repeated", name3);
  }
  return value;
}
function bounded(row2, { tolerance, mostSignatures }) {
  const time2 = row2.time && tolerance !== void 0 ? { ...row2.time, tolerance: toleranceOf(tolerance) * 1e3 } : row2.time;
  const most = mostSignatures === void 0 ? row2.mostSignatures : mostOf(mostSignatures);
  return { ...row2, ...time2 && { time: time2 }, ...most !== void 0 && { mostSignatures: most } };
}
function toleranceOf(given2) {
  if (typeof given2 !== "number" || !Number.isFinite(given2)) {
    throw new TypeError("a tolerance is a number of seconds, and this is none");
  }
  return Math.min(Math.max(Math.trunc(given2), 0), MOST_TOLERANCE);
}
function mostOf(given2) {
  if (typeof given2 !== "number" || !Number.isFinite(given2)) {
    throw new TypeError("the most signatures is a number, and this is none");
  }
  return Math.min(Math.max(Math.trunc(given2), 1), MOST_SIGNATURES);
}
function claimed(row2, { headers, body }) {
  const [header3, text2] = carried(row2.carried, headers, body);
  const { time: time2, written: written6 } = split3(row2.carried, text2) ?? malformed4(header3);
  if (row2.mostSignatures !== void 0 && written6.length > row2.mostSignatures) {
    malformed4(header3);
  }
  const signatures = written6.slice(0, MOST_SIGNATURES).map((signature) => decoded4(row2.encoding, signature)).filter((signature) => signature !== void 0).filter((signature) => signature.length > 0);
  if (signatures.length === 0) {
    malformed4(header3);
  }
  return { signatures, ...signedTime(row2, headers, time2), ...signedId(row2, headers) };
}
function malformed4(what) {
  throw new Refused2("malformed", what);
}
function carried(carried3, headers, body) {
  const { as, header: header3 } = carried3;
  if (as === "several") {
    const copies = all(headers, header3);
    return [header3, copies.length > 0 ? copies.join(",") : one(headers, header3)];
  }
  if (as === "either") {
    const name3 = [header3, carried3.or].find((name4) => all(headers, name4).length > 0);
    return name3 === void 0 ? [header3, one([], `${header3} or ${carried3.or}`)] : [name3, one(headers, name3)];
  }
  if (as === "auth_scheme") {
    const token2 = Authorization.parse(one(headers, header3));
    return [
      header3,
      (token2?.is(carried3.name) === true ? token2.token68()?.expose() : void 0) ?? malformed4(header3)
    ];
  }
  if (as !== "field") {
    return [header3, one(headers, header3)];
  }
  const read7 = uniqueTree(body);
  if (read7 === "repeated") {
    malformed4(header3);
  }
  return [header3, field(read7?.[0], header3) ?? one([], header3)];
}
function held2(value, name3) {
  return value?.[name3];
}
function field(value, name3) {
  const text2 = held2(value, name3);
  return typeof text2 === "string" ? text2 : void 0;
}
function split3(carried3, text2) {
  const after2 = (prefix, entries) => entries.filter((entry) => entry.startsWith(prefix)).map((entry) => entry.slice(prefix.length));
  switch (carried3.as) {
    // The credentials were read where they were found.
    case "field":
    case "auth_scheme":
      return { written: [text2] };
    case "whole":
    case "either":
      return { written: after2(carried3.prefix, [text2]) };
    case "several":
      return { written: after2(carried3.prefix, trimmed2(text2)) };
    case "labelled":
      return { written: after2(carried3.prefix, text2.split(" ")) };
    case "paired": {
      const pair = cut(text2, ";");
      return pair && { time: pair[0], written: [pair[1]] };
    }
    case "stamped": {
      const [time2, second2] = after2("t=", trimmed2(text2));
      return time2 === void 0 || second2 !== void 0 || !namesASignature(carried3.label) ? void 0 : { time: time2, written: after2(`${carried3.label}=`, trimmed2(text2)) };
    }
  }
}
function namesASignature(label) {
  return label !== "" && label !== "t" && !/[,=]/.test(label);
}
function trimmed2(list2) {
  return list2.split(",").map(trimmedWhite);
}
function signedTime({ carried: carried3, time: time2 }, headers, stamp) {
  if (!time2) {
    return {};
  }
  const written6 = String(time2.header === void 0 ? stamp : one(headers, time2.header));
  const at3 = Number(written6) * (time2.unit === "seconds" ? 1e3 : 1);
  return /^\d+$/.test(written6) && at3 <= LATEST_TIMESTAMP_MILLIS ? { time: written6, at: at3 } : malformed4(time2.header ?? carried3.header);
}
function signedId({ id: header3 }, headers) {
  if (header3 === void 0) {
    return {};
  }
  const id = one(headers, header3);
  return id === "" || id.includes(".") ? malformed4(header3) : { id };
}
function decoded4(encoding2, written6) {
  switch (encoding2) {
    case "text":
      return utf8(written6);
    case "hex":
      return fromHex(written6);
    case "base64":
      return fromBase64(written6);
  }
}
function exposed(key) {
  const secret = key.secret;
  const value = typeof secret?.expose === "function" ? key.secret.expose() : "";
  return typeof value === "string" ? value : "";
}
function keyBytes(form, written6) {
  if (written6 === "") {
    return void 0;
  }
  if (form === "text") {
    return utf8(written6);
  }
  let key;
  if (form === "hex") {
    key = fromHex(written6);
  } else {
    const unprefixed = written6.startsWith(form.prefix) ? written6.slice(form.prefix.length) : written6;
    key = fromBase64(unprefixed);
  }
  return key?.length === 0 ? void 0 : key;
}
function addressed(row2) {
  return row2.content.some((part) => part === "url" || part === "decoded url");
}
function bodyHash(sent) {
  const parts2 = sent && cut(sent.url, "?");
  return parts2 && formFields(parts2[1]).find(([name3]) => name3 === "bodySHA256")?.[1];
}
function content(row2, { body, sent }, claim, key) {
  const parts2 = row2.content.map((part) => {
    switch (part) {
      case "body":
        return body;
      case "time":
        return claim.time;
      case "id":
        return claim.id;
      case "key id":
        return key.id;
      case "method":
        return sent?.method;
      case "url":
        return sent?.url;
      case "decoded url":
        return sent && decodedUrl(sent.url);
      case "fields":
        return bodyHash(sent) === void 0 ? fields(body) : "";
      default:
        return part.text;
    }
  });
  const known = parts2.filter((part) => part !== void 0);
  return known.length === parts2.length ? joined(known.map((part) => typeof part === "string" ? utf8(part) : part)) : void 0;
}
function decodedUrl(url) {
  const [address] = cut(url, "#") ?? [url];
  const parts2 = cut(address, "?");
  return parts2 ? `${parts2[0]}?${parts2[1].replace(DECODED, decodeURIComponent)}` : address;
}
function fields(body) {
  const pairs = formFields(body).map(([name3, value]) => `${hex(utf8(name3))} ${hex(utf8(value))}`);
  const sorted2 = Array.from(new Set(pairs)).sort(byUnits);
  return fromHex(sorted2.join("").replaceAll(" ", ""));
}

// packages/ts/webhook/src/openid.ts
var GOOGLE = ["https://accounts.google.com", "accounts.google.com"];
var HEADER2 = "authorization";
var SCHEME = "openid";
var ALGORITHM = "RsaPkcs1Sha256";
var MOST = 16 * 1024;
var SKEW = 60;
var FEWEST_RSA_BITS2 = 8 * 255 + 1;
async function verifyToken(delivery) {
  const keys = setOf(delivery.jwks);
  const token2 = read6(bearerOf(delivery.headers).expose(), HEADER2);
  const claims = uniqueValue(token2.payload()) ?? refused5(new JwsError("malformed"), HEADER2);
  const algorithm = asked2(() => token2.algorithm([ALGORITHM]), HEADER2);
  if (token2.keyId() === void 0) {
    throw new Refused2("unknown_key");
  }
  await signed2(token2, keys, algorithm, HEADER2);
  believe(claims, delivery);
  return { scheme: SCHEME, proof: "presented", id: null, until: null };
}
function bearerOf(headers) {
  const credentials = Authorization.parse(one(Array.from(headers), HEADER2));
  return credentials?.bearer() ?? refused5(new JwsError("malformed"), HEADER2);
}
function setOf(jwks) {
  try {
    return JwkSet.read(JSON.stringify(jwks ?? null));
  } catch {
    throw new Refused2("unusable_key");
  }
}
function read6(written6, what) {
  return asked2(() => Compact.read(written6, MOST), what);
}
function asked2(ask, what) {
  try {
    return ask();
  } catch (error) {
    return refused5(error, what);
  }
}
function refused5(error, what) {
  switch (error.kind) {
    case "algorithm":
    case "critical":
    case "unknown_key":
    case "unfit_key":
    case "unusable_key":
    case "wrong_signature":
      throw new Refused2(error.kind);
    default:
      if (error.chain !== void 0) {
        throw new Refused2("unusable_key");
      }
      throw new Refused2("malformed", what);
  }
}
async function signed2(token2, keys, algorithm, what, fewest = FEWEST_RSA_BITS2) {
  const key = asked2(() => token2.key(keys, algorithm), what);
  if (key.public()?.takesFrom(FEWEST_RSA_BITS2) !== true) {
    throw new Refused2("unusable_key");
  }
  if (key.public()?.takesFrom(fewest) !== true) {
    throw new Refused2("unfit_key");
  }
  const checking2 = (named5, given2, message3, signature) => verify(named5, given2, message3, signature, FEWEST_RSA_BITS2);
  try {
    await token2.verify(checking2, algorithm, key);
  } catch (error) {
    refused5(error, what);
  }
}
function believe(claims, delivery) {
  const issuer = field(claims, "iss");
  if (issuer === void 0 || !(delivery.issuers ?? GOOGLE).includes(issuer)) {
    throw new Refused2("wrong_issuer");
  }
  const is = (name3, wanted) => (field(claims, name3) ?? Number.NaN) === wanted;
  if (!is("aud", delivery.audience)) {
    throw new Refused2("wrong_audience");
  }
  if (!is("email", delivery.email) || held2(claims, "email_verified") !== true) {
    throw new Refused2("wrong_account");
  }
  const expires = time(claims, "exp", "no_expiry");
  const issued = time(claims, "iat", "no_issue");
  const now = secondAt(delivery.clock.now());
  if (now >= expires + SKEW) {
    throw outside("expired");
  }
  if (issued > now + SKEW) {
    throw outside("issued_ahead");
  }
}
function time(claims, name3, missing) {
  if (typeof claims !== "object" || claims === null || !Object.hasOwn(claims, name3)) {
    throw outside(missing);
  }
  const at3 = instant3(held2(claims, name3));
  if (at3 === void 0) {
    throw outside("not_whole");
  }
  return at3;
}
function instant3(value) {
  return Number.isSafeInteger(value) && Number(value) >= 0 ? Number(value) : void 0;
}

// packages/ts/webhook/src/bot-framework.ts
var BOT_FRAMEWORK_CLOUDS = {
  public: {
    issuer: "https://api.botframework.com",
    metadata: "https://login.botframework.com/v1/.well-known/openidconfiguration"
  },
  us_government: {
    issuer: "https://api.botframework.us",
    metadata: "https://login.botframework.azure.us/v1/.well-known/openidconfiguration"
  }
};
var SERVICE_URL = "serviceurl";
var BOT_FRAMEWORK_LEEWAY = 300;
function cloudOf(given2 = "public") {
  if (!Object.hasOwn(BOT_FRAMEWORK_CLOUDS, given2)) {
    throw new TypeError(`${JSON.stringify(given2)} is no cloud of the Bot Framework`);
  }
  return given2;
}
function endorsed(jwks, channel) {
  setOf(jwks);
  const listed2 = jwks.keys;
  return { keys: listed2.filter((key) => endorses(key, channel)) };
}
function endorses(key, channel) {
  const named5 = key?.endorsements;
  return Array.isArray(named5) && named5.includes(channel);
}
function idOf(key) {
  const id = key?.kid;
  return typeof id === "string" ? id : void 0;
}
var BotFrameworkEndorsement = class {
  /**
   * The `kid` of each key endorsed for the channel that was read, in the order the set lists
   * them, `null` for one that names none: the keys a token from the channel is checked with.
   */
  endorsed;
  /**
   * The `kid` of each key the set publishes that is not endorsed for the channel, each once, in
   * the order the set lists them. An id that a key endorsed for the channel has as well is not
   * among them, and a key with no id is not named.
   */
  passedOver;
  constructor(endorsed2, passedOver) {
    this.endorsed = endorsed2;
    this.passedOver = passedOver;
  }
  /**
   * Whether `keyId` names a key the set publishes for other channels alone: a token that names
   * one, as `screenIdToken` reads its `keyId`, is `unknown_key` for the channel, and is not
   * the sign to fetch the set again.
   */
  passesOver(keyId2) {
    return this.passedOver.includes(keyId2);
  }
};
function endorsement(jwks, channel) {
  const kept5 = endorsed(jwks, channel);
  const listed2 = jwks.keys;
  const named5 = new Set(kept5.keys.map(idOf));
  const passedOver = [];
  for (const key of listed2) {
    const id = idOf(key);
    if (!endorses(key, channel) && id !== void 0 && !named5.has(id)) {
      named5.add(id);
      passedOver.push(id);
    }
  }
  const read7 = setOf(kept5).keys().map((key) => key.id() ?? null);
  return new BotFrameworkEndorsement(read7, passedOver);
}
function botFrameworkCheck(delivery) {
  const cloud = BOT_FRAMEWORK_CLOUDS[cloudOf(delivery.cloud)];
  const jwks = endorsed(delivery.jwks, delivery.channel);
  return {
    token: bearerOf(delivery.headers),
    jwks,
    clock: delivery.clock,
    issuers: [cloud.issuer],
    audiences: [delivery.appId],
    profile: "jwt",
    algorithms: ["RsaPkcs1Sha256"],
    leeway: BOT_FRAMEWORK_LEEWAY
  };
}

// packages/ts/webhook/src/catalogue.ts
var FIVE_MINUTES = 3e5;
var SENT_AT = { unit: "seconds", tolerance: FIVE_MINUTES };
var whole5 = (header3, prefix = "") => ({ as: "whole", header: header3, prefix });
var authScheme = (name3) => ({
  as: "auth_scheme",
  header: "authorization",
  name: name3
});
var SIGNED2 = {
  encoding: "hex",
  algorithm: "SHA-256",
  key: "text",
  content: ["body"]
};
var STAMPED = { ...SIGNED2, content: ["time", { text: "." }, "body"], time: SENT_AT };
var TOKEN2 = { ...SIGNED2, encoding: "text", algorithm: "token", content: [] };
var signed3 = (header3, prefix) => ({
  ...SIGNED2,
  carried: whole5(header3, prefix)
});
var inBase64 = (header3, prefix) => ({
  ...signed3(header3, prefix),
  encoding: "base64"
});
var STAMP_LABEL = "v1";
var stamped = (header3, label = STAMP_LABEL) => ({
  ...STAMPED,
  carried: { as: "stamped", header: header3, label }
});
var token = (header3) => ({ ...TOKEN2, carried: whole5(header3) });
var github = signed3("x-hub-signature-256", "sha256=");
var standardWebhooks = {
  carried: { as: "labelled", header: "webhook-signature", prefix: "v1," },
  encoding: "base64",
  algorithm: "SHA-256",
  key: { prefix: "whsec_" },
  content: ["id", { text: "." }, "time", { text: "." }, "body"],
  time: { ...SENT_AT, header: "webhook-timestamp" },
  id: "webhook-id"
};
var CATALOGUE = {
  /** Webhooks and commands alike, as GitHub signs. The key is the app's client secret. */
  booking_experts: signed3("x-be-signature", "sha256="),
  /** Its documentation gives a delivery three minutes. */
  calendly: {
    ...stamped("calendly-webhook-signature"),
    time: { unit: "seconds", tolerance: 18e4 }
  },
  /** Interactions and webhook events. The key is the application's public key. */
  discord: {
    ...signed3("x-signature-ed25519"),
    algorithm: "Ed25519",
    key: "hex",
    content: ["time", "body"],
    time: { ...SENT_AT, header: "x-signature-timestamp" }
  },
  /**
   * Forgejo and Gitea, which sign alike, each in a header of its own name. Forgejo sends
   * Gitea's header beside its own, so its own is read where it is there.
   */
  forgejo_gitea: {
    ...SIGNED2,
    carried: {
      as: "either",
      header: "x-forgejo-signature",
      or: "x-gitea-signature",
      prefix: ""
    }
  },
  github,
  /** With a signing token. */
  gitlab: standardWebhooks,
  /** With the older secret token, which signs nothing. */
  gitlab_token: token("x-gitlab-token"),
  /** Lead forms, which send the form's key in the body and sign nothing. */
  google_ads: { ...TOKEN2, carried: { as: "field", header: "google_key" } },
  /** The third signature. It signs the address it sends to. */
  hubspot: {
    ...inBase64("x-hubspot-signature-v3"),
    content: ["method", "decoded url", "body", "time"],
    time: {
      header: "x-hubspot-request-timestamp",
      unit: "milliseconds",
      tolerance: FIVE_MINUTES
    }
  },
  leat: signed3("signature"),
  /** The key is the app's client secret. */
  linkedin: { ...signed3("x-li-signature"), content: [{ text: "hmacsha256=" }, "body"] },
  /** Webhooks that were made with a signing secret. */
  mailchimp: stamped("x-mailchimp-signature"),
  /**
   * A Matrix homeserver calling an application service. The key is the `hs_token` of the
   * service's registration, which the homeserver sends as a bearer token and which signs
   * nothing. The `access_token` in the query is not read: since version 1.4 of the
   * specification the header is required.
   */
  matrix_appservice: { ...TOKEN2, carried: authScheme("Bearer") },
  /** Facebook, Instagram and WhatsApp. The key is the app secret. */
  meta: github,
  /** With a signing secret. Classic webhooks, which carry an id alone, are not signed. */
  mollie: {
    ...SIGNED2,
    carried: { as: "several", header: "x-mollie-signature", prefix: "sha256=" }
  },
  /** It sends what it was given and signs nothing. The key is `<user name>:<password>`. */
  pipedrive: {
    ...TOKEN2,
    carried: authScheme("Basic"),
    encoding: "base64"
  },
  /** For a rule that was given a webhook key. A rule without one signs nothing. */
  plug_and_pay: signed3("x-signature"),
  /**
   * As Stripe signs, with five minutes. Resos asks that a header with any entry beside `t` and
   * `v1` be refused; such an entry is passed over, as Stripe asks, since nobody signs it.
   */
  resos: stamped("resos-signature"),
  /** The key is the app's client secret. */
  shopify: inBase64("x-shopify-hmac-sha256"),
  slack: {
    ...signed3("x-slack-signature", "v0="),
    content: [{ text: "v0:" }, "time", { text: ":" }, "body"],
    time: { ...SENT_AT, header: "x-slack-request-timestamp" }
  },
  /** Signed with a shared secret (`whsec_…`). */
  standard_webhooks: standardWebhooks,
  /**
   * Signed with the vendor's private key (`v2a`). The key is the public one (`whpk_…`), and
   * its id the endpoint id the vendor gave with it, which the signature covers.
   */
  standard_webhooks_asymmetric: {
    ...standardWebhooks,
    carried: { as: "labelled", header: "webhook-signature", prefix: "v2a," },
    algorithm: "Ed25519 of SHA-256",
    key: { prefix: "whpk_" },
    content: ["key id", { text: "." }, ...standardWebhooks.content]
  },
  stripe: stamped("stripe-signature"),
  tally: inBase64("tally-signature"),
  trengo: { ...STAMPED, carried: { as: "paired", header: "trengo-signature" } },
  /** It signs the address it sends to. The key is the auth token, or a shared key with its id. */
  twilio: {
    ...inBase64("x-twilio-signature"),
    algorithm: "SHA-1",
    content: ["url", "fields"],
    settings: "x-twilio-webhooks-signature-settings"
  },
  typeform: inBase64("typeform-signature", "sha256="),
  /** For a webhook that was given a secret. Its `ID` header is not signed, so it is no id. */
  webinargeek: signed3("signature", "sha256="),
  /** It sends the webhook's nonce and signs nothing. */
  weeztix: token("openticket-identifier"),
  woocommerce: inBase64("x-wc-webhook-signature"),
  /** Connection webhooks. */
  zapier: standardWebhooks
};
var vendors = Object.keys(CATALOGUE);
function row(scheme2) {
  if (typeof scheme2 === "string") {
    if (Object.hasOwn(CATALOGUE, scheme2)) {
      return [scheme2, CATALOGUE[scheme2]];
    }
    throw new TypeError(`${scheme2} is no vendor of the catalogue`);
  }
  return [scheme2.header, described(scheme2)];
}
function described(scheme2) {
  switch (scheme2.kind) {
    case "body":
      return {
        ...signed3(scheme2.header, scheme2.prefix),
        algorithm: scheme2.hash === "sha1" ? "SHA-1" : "SHA-256",
        encoding: scheme2.encoding
      };
    case "stamped":
      return stamped(scheme2.header, scheme2.label);
    case "token":
      return token(scheme2.header);
  }
}

// packages/ts/webhook/src/id-token.ts
var TOKEN_ALGORITHMS = [
  "RsaPkcs1Sha256",
  "RsaPkcs1Sha384",
  "RsaPkcs1Sha512",
  "RsaPssSha256",
  "RsaPssSha384",
  "RsaPssSha512",
  "EcdsaP256Sha256",
  "EcdsaP384Sha384",
  "Ed25519"
];
var WHAT = "id_token";
var LEEWAY2 = 60;
var IdToken = class {
  /** Who issued it, as the rules name it. */
  issuer;
  /**
   * What was proven: that the token was presented, which token it is, and until when it is
   * accepted. Hand it to `once` to refuse the token a second time.
   */
  verified;
  #subject;
  #claim;
  /** @internal {@link checkIdToken} answers it. */
  constructor(issuer, subject, claim, verified) {
    this.issuer = issuer;
    this.#subject = subject;
    this.#claim = claim;
    this.verified = verified;
  }
  /**
   * Whom it is about: its `sub`, unique within its issuer. An ID token always names one; a bearer
   * token of the `jwt` profile may not.
   */
  subject() {
    return this.#subject;
  }
  /**
   * Its claim `name`, as text the way a pattern reads it, or `undefined` where it carries none,
   * or one of another value.
   */
  claim(name3) {
    return this.#claim(name3);
  }
  toJSON() {
    return {
      issuer: this.issuer,
      subject: REDACTED,
      claims: REDACTED,
      verified: this.verified
    };
  }
  toString() {
    return `IdToken(${this.issuer})`;
  }
};
function rulesOf(check2) {
  const named5 = (given2, what) => {
    if (!Array.isArray(given2) || given2.length === 0 || !given2.every(isText)) {
      throw new TypeError(`an ID token is held to one ${what} at least, each a text`);
    }
    return given2;
  };
  const seconds2 = (given2) => {
    if (given2 !== void 0 && !(Number.isSafeInteger(given2) && given2 >= 0)) {
      throw new TypeError("a duration is a whole number of seconds, from zero");
    }
    return given2;
  };
  const algorithms = check2.algorithms ?? TOKEN_ALGORITHMS;
  if (!algorithms.every((one2) => TOKEN_ALGORITHMS.includes(one2))) {
    throw new TypeError(`a token is signed with ${TOKEN_ALGORITHMS.join(" or ")}`);
  }
  const claims = Object.entries(check2.claims ?? {});
  if (!claims.every(([, pattern]) => isText(pattern))) {
    throw new TypeError("a claim is held to a pattern that is a text");
  }
  const bits2 = (given2) => {
    if (given2 !== void 0 && !(Number.isSafeInteger(given2) && given2 >= 0)) {
      throw new TypeError("a number of bits is a whole number, from zero");
    }
    return given2 ?? 0;
  };
  const profile = check2.profile ?? "id_token";
  if (profile !== "id_token" && profile !== "jwt") {
    throw new TypeError("a token is held to the profile id_token or jwt");
  }
  const requireHashes = check2.requireHashes ?? false;
  if (typeof requireHashes !== "boolean") {
    throw new TypeError("whether a token carries its hashes is true or false");
  }
  return {
    profile,
    issuers: named5(check2.issuers, "issuer"),
    audiences: named5(check2.audiences, "audience"),
    party: check2.party,
    nonce: check2.nonce,
    accessToken: secretOf(check2.accessToken, "an access token"),
    code: secretOf(check2.code, "an authorization code"),
    requireHashes,
    algorithms,
    leeway: seconds2(check2.leeway) ?? LEEWAY2,
    maxAge: seconds2(check2.maxAge),
    lifetime: seconds2(check2.lifetime),
    fewestRsaBits: Math.max(FEWEST_RSA_BITS2, bits2(check2.fewestRsaBits)),
    claims: claims.toSorted(([one2], [other]) => byBytes(one2, other))
  };
}
async function checkIdToken(check2) {
  const rules = rulesOf(check2);
  const keys = setOf(check2.jwks);
  const { token: token2, claims, algorithm } = readToken(check2, rules);
  await signed2(token2, keys, algorithm, WHAT, rules.fewestRsaBits);
  const input = utf8(token2.signingInput());
  const until = await believed(claims, rules, algorithm, secondAt(check2.clock.now()));
  const at3 = Math.min(until * 1e3, LATEST_TIMESTAMP_MILLIS);
  return new IdToken(
    String(field(claims, "iss")),
    field(claims, "sub"),
    (name3) => claimed2(claims, name3),
    {
      scheme: SCHEME,
      proof: "presented",
      id: `${SCHEME}:${hex(sha256(input))}`,
      until: new Date(at3)
    }
  );
}
function screenIdToken(screen) {
  const rules = rulesOf(screen);
  const { token: token2, claims } = readToken(screen, rules);
  issuedBy(claims, rules);
  meant(claims, rules);
  timely(claims, rules, secondAt(screen.clock.now()));
  return { issuer: String(field(claims, "iss")), keyId: token2.keyId() };
}
function readToken(given2, rules) {
  const token2 = read6(given2.token.expose(), WHAT);
  const claims = jsonMembers(uniqueValue(token2.payload()));
  if (claims === void 0) {
    malformed5();
  }
  const algorithm = asked2(() => token2.algorithm(rules.algorithms), WHAT);
  return { token: token2, claims, algorithm };
}
function malformed5() {
  throw new Refused2("malformed", WHAT);
}
function issuedBy(claims, rules) {
  const issuer = field(claims, "iss");
  if (issuer === void 0 || !rules.issuers.includes(issuer)) {
    throw new Refused2("wrong_issuer");
  }
}
async function believed(claims, rules, algorithm, now) {
  issuedBy(claims, rules);
  const about = Object.hasOwn(claims, "sub") ? Boolean(field(claims, "sub")) : rules.profile === "jwt";
  if (!about) {
    malformed5();
  }
  meant(claims, rules);
  const until = timely(claims, rules, now);
  if (rules.maxAge !== void 0) {
    const signedIn = instant3(held2(claims, "auth_time")) ?? Number.NaN;
    if (!(now <= signedIn + rules.maxAge + rules.leeway)) {
      throw new Refused2("stale_sign_in");
    }
  }
  if (rules.nonce !== void 0) {
    const presented = field(claims, "nonce");
    if (presented === void 0 || !same2(utf8(rules.nonce), utf8(presented))) {
      throw new Refused2("wrong_nonce");
    }
  }
  for (const [name3, issued] of [
    ["at_hash", rules.accessToken],
    ["c_hash", rules.code]
  ]) {
    const carried3 = held2(claims, name3);
    if (issued === void 0 || carried3 === void 0 && !rules.requireHashes) {
      continue;
    }
    if (typeof carried3 !== "string" || !same2(utf8(await halfHash(algorithm, issued.expose())), utf8(carried3))) {
      throw new Refused2("wrong_claim", name3);
    }
  }
  const wrong = rules.claims.find(([name3, pattern]) => {
    const claim = claimed2(claims, name3);
    return claim === void 0 || !matches(pattern, claim);
  });
  if (wrong !== void 0) {
    throw new Refused2("wrong_claim", wrong[0]);
  }
  return until;
}
function meant(claims, rules) {
  const audience = held2(claims, "aud");
  const named5 = typeof audience === "string" ? [audience] : audience;
  const accepted2 = (one2) => rules.audiences.includes(one2);
  if (!Array.isArray(named5) || named5.length === 0 || !named5.every(accepted2)) {
    throw new Refused2("wrong_audience");
  }
  const party = held2(claims, "azp");
  let issuedTo;
  if (party === void 0) {
    issuedTo = rules.party === void 0 && named5.length === 1;
  } else {
    issuedTo = rules.party === void 0 ? accepted2(party) : party === rules.party;
  }
  if (!issuedTo) {
    throw new Refused2("wrong_audience");
  }
}
function timely(claims, rules, now) {
  const expires = time(claims, "exp", "no_expiry");
  const issued = !Object.hasOwn(claims, "iat") && rules.profile === "jwt" && rules.lifetime === void 0 ? void 0 : time(claims, "iat", "no_issue");
  const valid2 = Object.hasOwn(claims, "nbf") ? time(claims, "nbf", "not_whole") : void 0;
  const until = expires + rules.leeway;
  const latest = now + rules.leeway;
  if (now >= until) {
    throw outside("expired");
  }
  if (valid2 !== void 0 && valid2 > latest) {
    throw outside("not_yet");
  }
  if (issued !== void 0 && issued > latest) {
    throw outside("issued_ahead");
  }
  if (issued !== void 0 && expires < issued) {
    throw outside("backward");
  }
  if (issued !== void 0 && rules.lifetime !== void 0 && expires - issued > rules.lifetime) {
    throw outside("too_long");
  }
  return until;
}
function whole6(value) {
  return Number.isSafeInteger(value) ? Number(value) : Number.NaN;
}
function claimed2(claims, name3) {
  const value = Object.hasOwn(claims, name3) ? claims[name3] : void 0;
  if (typeof value === "string") {
    return value;
  }
  if (typeof value === "boolean") {
    return String(value);
  }
  const number3 = whole6(value);
  return Number.isNaN(number3) ? void 0 : String(number3);
}
var MOST_PATTERN_BYTES = 4096;
function matches(pattern, claim) {
  if (utf8(pattern).length > MOST_PATTERN_BYTES) {
    return false;
  }
  const wanted = pattern.split("/");
  const parts2 = claim.split("/");
  return wanted.length === parts2.length && wanted.every((part, at3) => wildcards(part, String(parts2[at3])));
}
function wildcards(pattern, text2) {
  const characters = Array.from(text2);
  let matched = characters.map(() => false);
  matched.unshift(true);
  for (const wanted of pattern) {
    if (wanted === "*") {
      let reached = false;
      matched = matched.map((before) => reached ||= before);
    } else {
      matched = [
        false,
        ...characters.map(
          (character, at3) => matched[at3] === true && (wanted === "?" || wanted === character)
        )
      ];
    }
  }
  return matched.at(-1) === true;
}
async function halfHash(algorithm, issued) {
  const hash = await digestBy(hashOf(algorithm), utf8(issued));
  return base64url(hash.subarray(0, hash.length / 2));
}
function secretOf(given2, what) {
  const held3 = given2;
  if (given2 !== void 0 && typeof held3?.expose !== "function") {
    throw new TypeError(`${what} is held as a Secret`);
  }
  return given2;
}
function isText(value) {
  return typeof value === "string";
}

// packages/ts/webhook/src/sign.ts
var PrivateKey3 = class {
  /** The key, as its PEM. */
  pem;
  /**
   * The id the signature covers where the scheme signs one, such as the endpoint id of the
   * asymmetric Standard Webhooks.
   */
  id;
  #read;
  /**
   * The key `pem` writes. It throws a `KeyError` of `@nightworksio/lunarlight-crypto`, which is a
   * `TypeError`, where `pem` is not one PEM block of a private key that can be read, named after
   * the secret and never showing it; and a `TypeError` where it is no `Secret`, as a key that can
   * be printed is not taken as one.
   */
  constructor(pem, id) {
    if (typeof pem?.expose !== "function") {
      throw new TypeError("a private key is held as a Secret");
    }
    this.#read = PrivateKey.fromPem(pem);
    this.pem = pem;
    this.id = id;
  }
  /**
   * The key as `lunarlight-crypto` read it, which signs. A key of another kind than Ed25519 is
   * read, and refused when it signs, as the Rust crate refuses it.
   *
   * @internal
   */
  read() {
    return this.#read;
  }
};
var MESSAGES3 = {
  presented: "the scheme signs nothing",
  wrong_key: "the key is not of the kind the scheme signs with",
  unusable_key: "the key cannot be used",
  unaddressed: "the scheme signs the address, and none was given",
  no_id: "the scheme signs an id, and none that can be signed was given",
  no_key_id: "the scheme signs the id of the key, and the key has none",
  time: "the time is before 1970",
  encoding: "the scheme writes its signature as text",
  label: "the scheme names its signatures by a label no delivery can carry",
  unwritable: "a header it would write cannot be written as one header"
};
var UNSIGNED_KINDS = Object.keys(MESSAGES3);
var Unsigned = class extends Error {
  name = "Unsigned";
  kind;
  constructor(kind) {
    super(MESSAGES3[kind]);
    this.kind = kind;
  }
};
var NAMED_KEY = "HMAC_SHA256";
async function sign3(scheme2, key, outgoing) {
  const [, vendor] = row(scheme2);
  const body = bodyOf(outgoing.body);
  if (vendor.algorithm === "token" || vendor.carried.as === "field" || vendor.carried.as === "auth_scheme") {
    throw new Unsigned("presented");
  }
  const time2 = timeOf(vendor, outgoing.at);
  if (outgoing.sent === void 0 && addressed(vendor)) {
    throw new Unsigned("unaddressed");
  }
  const id = vendor.id === void 0 ? void 0 : idOf2(outgoing.id);
  const [signature, settings] = await signed4(vendor, key, { ...outgoing, body }, time2, id);
  const written6 = encoded(vendor.encoding, signature);
  const headers = carrying(vendor.carried, time2, written6);
  if (vendor.time?.header !== void 0) {
    headers.push([vendor.time.header, time2]);
  }
  if (vendor.id !== void 0 && id !== void 0) {
    headers.push([vendor.id, id]);
  }
  if (settings !== void 0) {
    headers.push(settings);
  }
  if (headers.some(([name3, value]) => unwritable(name3, value) !== void 0)) {
    throw new Unsigned("unwritable");
  }
  return headers;
}
function bodyOf(body) {
  if (!ArrayBuffer.isView(body)) {
    throw new TypeError("a delivery is signed over the bytes of its body");
  }
  return new Uint8Array(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
}
function timeOf({ time: time2 }, at3) {
  const millis3 = instant2(at3);
  if (time2 !== void 0 && millis3 < 0) {
    throw new Unsigned("time");
  }
  return String(time2?.unit === "seconds" ? Math.floor(millis3 / 1e3) : millis3);
}
function idOf2(id) {
  if (typeof id !== "string" || id === "" || id.includes(".")) {
    throw new Unsigned("no_id");
  }
  return id;
}
async function signed4(vendor, key, { body, sent }, time2, id) {
  const claim = { signatures: [], time: time2, ...id === void 0 ? {} : { id } };
  const hmac2 = vendor.algorithm === "SHA-1" || vendor.algorithm === "SHA-256";
  if (key instanceof PrivateKey3 === hmac2) {
    throw new Unsigned("wrong_key");
  }
  const named5 = key instanceof PrivateKey3 ? { secret: key.pem, id: key.id } : key;
  const covered = content(vendor, { body, sent }, claim, named5);
  if (covered === void 0) {
    throw new Unsigned("no_key_id");
  }
  if (key instanceof PrivateKey3) {
    const message3 = vendor.algorithm === "Ed25519" ? covered : sha256(covered);
    return [await ed25519(key.read(), message3), void 0];
  }
  const secret = keyBytes(vendor.key, exposed(key));
  if (secret === void 0) {
    throw new Unsigned("unusable_key");
  }
  if (vendor.settings !== void 0 && key.id !== void 0 && /[,=]/u.test(key.id)) {
    throw new Unsigned("unwritable");
  }
  const settings = vendor.settings !== void 0 && key.id !== void 0 ? [vendor.settings, `key=${key.id},algorithm=${NAMED_KEY}`] : void 0;
  const hash = settings === void 0 && vendor.algorithm === "SHA-1" ? "SHA-1" : "SHA-256";
  return [await mac(hash, secret, covered), settings];
}
async function ed25519(key, message3) {
  try {
    const signature = await ed25519Signed(key, message3);
    if (signature !== void 0) {
      return signature;
    }
  } catch {
  }
  throw new Unsigned("unusable_key");
}
function encoded(encoding2, signature) {
  switch (encoding2) {
    case "hex":
      return hex(signature);
    case "base64":
      return base64(signature);
    case "text":
      throw new Unsigned("encoding");
  }
}
function carrying(carried3, time2, signature) {
  switch (carried3.as) {
    case "whole":
    case "several":
      return [[carried3.header, `${carried3.prefix}${signature}`]];
    case "either":
      return [
        [carried3.header, `${carried3.prefix}${signature}`],
        [carried3.or, `${carried3.prefix}${signature}`]
      ];
    case "labelled":
      return [[carried3.header, `${carried3.prefix}${signature}`]];
    case "stamped":
      if (!namesASignature(carried3.label)) {
        throw new Unsigned("label");
      }
      return [[carried3.header, `t=${time2},${carried3.label}=${signature}`]];
    case "paired":
      return [[carried3.header, `${time2};${signature}`]];
  }
}

// packages/ts/webhook/src/verified.ts
async function once(verified, seen, until) {
  if (verified.id === null) {
    throw new Refused2("unidentified");
  }
  const last = Math.max(until.getTime(), verified.until?.getTime() ?? 0);
  const inserted = await insert(seen, verified.id, new Date(nearest2(last)));
  if (inserted !== true) {
    throw new Refused2("replayed");
  }
  return verified;
}
async function release(verified, seen) {
  if (verified.id === null) {
    return;
  }
  try {
    await seen.release(verified.id);
  } catch (error) {
    throw unkept(error);
  }
}
async function insert(seen, id, until) {
  try {
    return await seen.insert(id, until);
  } catch (error) {
    throw unkept(error);
  }
}
function unkept(error) {
  return new Refused2("unkept", withheldText(String(error)));
}

// packages/ts/webhook/src/signature.ts
async function holds6(algorithm, key, content2, signature) {
  switch (algorithm) {
    case "SHA-1":
    case "SHA-256":
      return macHolds(algorithm, key, content2, signature);
    case "Ed25519":
      return ed255192(key, content2, signature);
    case "Ed25519 of SHA-256":
      return ed255192(key, sha256(content2), signature);
    case "token":
      return macHolds("SHA-256", key, signature, await mac("SHA-256", key, key));
  }
}
async function ed255192(key, content2, signature) {
  let checking2;
  try {
    checking2 = PublicKey.ed25519(key);
  } catch {
    return false;
  }
  return ed25519Verifies(checking2, content2, signature);
}

// packages/ts/webhook/src/verify.ts
async function verify2(scheme2, delivery) {
  const [name3, listed2] = row(scheme2);
  const vendor = bounded(listed2, delivery);
  const headers = Array.from(delivery.headers);
  const received = { ...delivery, headers, body: bytes2(delivery.body) };
  if (delivery.keys.length === 0) {
    throw new Refused2("no_key");
  }
  if (!delivery.sent && addressed(vendor)) {
    throw new Refused2("unaddressed");
  }
  const claim = claimed(vendor, received);
  const digest = vendor.content.includes("fields") ? bodyHash(delivery.sent) : void 0;
  if (digest !== void 0 && lower(digest) !== hex(sha256(received.body))) {
    throw new Refused2("wrong_signature");
  }
  const [algorithm, keys] = chosen(vendor, received);
  return proven(name3, { ...vendor, algorithm }, received, claim, keys);
}
function bytes2(body) {
  if (!ArrayBuffer.isView(body)) {
    throw new TypeError("the body of a delivery is verified as the bytes that were received");
  }
  return new Uint8Array(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
}
function chosen({ algorithm, settings: header3 }, { headers, keys }) {
  if (header3 === void 0) {
    return [algorithm, keys];
  }
  const settings = all(headers, header3).length === 0 ? void 0 : trimmed2(one(headers, header3));
  const named5 = (wanted) => settings?.map((entry) => cut(entry, "=")).find((pair) => pair?.[0] === wanted)?.[1];
  const id = named5("key");
  const known = keys.filter((key) => key.id === id);
  const hash = settings === void 0 ? algorithm : HASHES.get(named5("algorithm"));
  if (hash === void 0) {
    throw new Refused2("algorithm");
  }
  if (known.length === 0) {
    throw new Refused2("unknown_key");
  }
  return [hash, known];
}
var HASHES = /* @__PURE__ */ new Map([
  ["HMAC_SHA1", "SHA-1"],
  ["HMAC_SHA256", "SHA-256"]
]);
async function proven(name3, vendor, delivery, claim, keys) {
  let usable = true;
  for (const key of keys) {
    const secret = keyBytes(vendor.key, exposed(key));
    const signed5 = content(vendor, delivery, claim, key);
    if (!secret || !signed5) {
      usable = false;
      continue;
    }
    const made = await Promise.all(
      claim.signatures.map((signature) => holds6(vendor.algorithm, secret, signed5, signature))
    );
    if (made.includes(true)) {
      const until = accepted(vendor, claim, delivery.clock);
      const proof = vendor.algorithm === "token" ? "presented" : "signed";
      const id = claim.id ?? (proof === "signed" ? hex(sha256(signed5)) : void 0);
      return { scheme: name3, proof, id: id === void 0 ? null : `${name3}:${id}`, until };
    }
  }
  throw new Refused2(usable ? "wrong_signature" : "unusable_key");
}
function accepted({ time: time2 }, { at: at3 }, clock) {
  if (!time2 || at3 === void 0) {
    return null;
  }
  const since = instant2(clock.now()) - at3;
  if (since > time2.tolerance) {
    throw outside("expired");
  }
  if (since < -time2.tolerance) {
    throw outside("issued_ahead");
  }
  return new Date(at3 + time2.tolerance);
}

// packages/ts/webhook/src/wasm.ts
var VERSION4 = "0.0.0";
var taken4 = handoff("webhook", VERSION4, ["verify", "verifyToken", "once", "release"]);
var checking = handoff("webhook-id-token", VERSION4, [
  "checkIdToken",
  "screenIdToken",
  "checkBotFramework",
  "botFrameworkEndorsement"
]);
var signing = handoff("webhook-sign", VERSION4, ["sign"]);
var handles = /* @__PURE__ */ new WeakMap();
async function useWasm4(given2, options) {
  if (options?.required === true) {
    await requireWasm4(given2);
    return true;
  }
  const [verifies] = await Promise.all([
    taken4.use(given2),
    checking.use(given2),
    signing.use(given2)
  ]);
  return verifies;
}
async function requireWasm4(given2) {
  await Promise.all([
    taken4.require(given2),
    // What a build may leave out throws where it is called, and not here.
    checking.require(given2).catch(() => void 0),
    signing.require(given2).catch(() => void 0)
  ]);
}
function whyNot4() {
  return taken4.whyNot();
}
function whyNotCheckingIdTokens() {
  return checking.whyNot();
}
function whyNotSigning() {
  return signing.whyNot();
}
async function verify3(scheme2, delivery) {
  const asked3 = taken4.module();
  if (asked3 === void 0) {
    return verify2(scheme2, delivery);
  }
  const [under] = row(scheme2);
  const body = bytes3(delivery.body);
  const secrets = [];
  const request = {
    ...typeof scheme2 === "string" ? { vendor: scheme2 } : { scheme: described2(scheme2) },
    headers: carried2(delivery.headers, secrets),
    // The keys, each handed to the module beside the request and to nothing else.
    keys: delivery.keys.map((key) => ({ secret: lent2(exposed(key), secrets), id: key.id })),
    now: told(delivery.clock),
    // Each bound as the package's own code takes it, so the module is handed one it reads.
    tolerance: delivery.tolerance === void 0 ? void 0 : toleranceOf(delivery.tolerance),
    most_signatures: delivery.mostSignatures === void 0 ? void 0 : mostOf(delivery.mostSignatures),
    method: delivery.sent?.method,
    url: delivery.sent?.url
  };
  return kept4(
    under,
    through2(() => asked3.verify(JSON.stringify(request), body, secrets))
  );
}
async function sign4(scheme2, key, outgoing) {
  const asked3 = signing.module();
  if (asked3 === void 0) {
    return sign3(scheme2, key, outgoing);
  }
  row(scheme2);
  const body = bodyOf(outgoing.body);
  const secrets = [];
  const request = {
    ...typeof scheme2 === "string" ? { vendor: scheme2 } : { scheme: described2(scheme2) },
    // The key to sign with, handed to the module beside the request and to nothing else.
    key: key instanceof PrivateKey3 ? { pem: lent2(exposed({ secret: key.pem }), secrets), id: key.id } : { secret: lent2(exposed(key), secrets), id: key.id },
    at: named4(outgoing.at),
    id: outgoing.id,
    method: outgoing.sent?.method,
    url: outgoing.sent?.url
  };
  const written6 = through(() => asked3.sign(JSON.stringify(request), body, secrets), unsigned3);
  return JSON.parse(written6);
}
function unsigned3(kind) {
  return UNSIGNED_KINDS.includes(kind) ? new Unsigned(kind) : void 0;
}
async function verifyToken2(delivery) {
  const asked3 = taken4.module();
  if (asked3 === void 0) {
    return verifyToken(delivery);
  }
  const secrets = [];
  const request = {
    headers: carried2(delivery.headers, secrets),
    // Keys that are not there are none, which is what JSON says with `null`.
    jwks: delivery.jwks ?? null,
    audience: delivery.audience,
    email: delivery.email,
    issuers: delivery.issuers,
    now: told(delivery.clock)
  };
  return kept4(
    SCHEME,
    through2(() => asked3.verifyToken(JSON.stringify(request), secrets))
  );
}
async function checkIdToken2(check2) {
  const asked3 = checking.module();
  if (asked3 === void 0) {
    return checkIdToken(check2);
  }
  const secrets = [];
  const request = {
    ...stated(check2, secrets),
    // Keys that are not there are none, which is what JSON says with `null`.
    jwks: check2.jwks ?? null
  };
  return tokenOf(through2(() => asked3.checkIdToken(JSON.stringify(request), secrets)));
}
async function verifyBotFramework(delivery) {
  const asked3 = checking.module();
  if (asked3 === void 0) {
    return checkIdToken(botFrameworkCheck(delivery));
  }
  const secrets = [];
  const request = {
    headers: carried2(delivery.headers, secrets),
    // Keys that are not there are none, which is what JSON says with `null`.
    jwks: delivery.jwks ?? null,
    cloud: cloudOf(delivery.cloud),
    app_id: delivery.appId,
    channel: delivery.channel,
    now: told(delivery.clock)
  };
  return tokenOf(through2(() => asked3.checkBotFramework(JSON.stringify(request), secrets)));
}
function botFrameworkEndorsement(jwks, channel) {
  const asked3 = checking.module();
  if (asked3 === void 0) {
    return endorsement(jwks, channel);
  }
  const written6 = JSON.stringify(jwks ?? null);
  const named5 = JSON.parse(through2(() => asked3.botFrameworkEndorsement(written6, channel)));
  return new BotFrameworkEndorsement(named5.endorsed, named5.passed_over);
}
function tokenOf(checked3) {
  const said = JSON.parse(checked3.said());
  const { issuer } = said;
  const subject = said.subject ?? void 0;
  const claim = (name3) => checked3.claim(name3) ?? void 0;
  return new IdToken(issuer, subject, claim, kept4(SCHEME, checked3.verified()));
}
function screenIdToken2(screen) {
  const asked3 = checking.module();
  if (asked3 === void 0) {
    return screenIdToken(screen);
  }
  const secrets = [];
  const request = stated(screen, secrets);
  const written6 = through2(() => asked3.screenIdToken(JSON.stringify(request), secrets));
  const screened = JSON.parse(written6);
  return { issuer: screened.issuer, keyId: screened.key_id ?? void 0 };
}
function stated(given2, secrets) {
  const rules = rulesOf(given2);
  const maybe = (value) => value === void 0 ? void 0 : lent2(value, secrets);
  return {
    token: lent2(given2.token.expose(), secrets),
    issuers: rules.issuers,
    audiences: rules.audiences,
    profile: rules.profile,
    party: rules.party,
    nonce: maybe(rules.nonce),
    access_token: maybe(rules.accessToken?.expose()),
    code: maybe(rules.code?.expose()),
    require_hashes: rules.requireHashes,
    algorithms: rules.algorithms.map(nameOf),
    leeway: rules.leeway,
    max_age: rules.maxAge,
    lifetime: rules.lifetime,
    fewest_rsa_bits: rules.fewestRsaBits,
    claims: Object.fromEntries(rules.claims),
    now: told(given2.clock)
  };
}
async function once2(verified, seen, until) {
  const last = until.getTime();
  if (Number.isNaN(last)) {
    throw new TypeError("a delivery is remembered until a time, and this is none");
  }
  const module = taken4.module();
  const handle = handles.get(verified);
  if (module === void 0 || handle === void 0) {
    return once(verified, seen, until);
  }
  const latest = new Date(nearest2(last)).toISOString();
  let failed;
  const watched = {
    insert: async (id, at3) => {
      try {
        return await seen.insert(id, at3);
      } catch (error) {
        failed = unkept(error);
        throw error;
      }
    }
  };
  try {
    await module.once(handle, watched, latest);
  } catch (error) {
    throw failed ?? translated(error, refusal4);
  }
  return verified;
}
async function release2(verified, seen) {
  const module = taken4.module();
  const handle = handles.get(verified);
  if (module === void 0 || handle === void 0) {
    return release(verified, seen);
  }
  let failed;
  const watched = {
    release: async (id) => {
      try {
        await seen.release(id);
      } catch (error) {
        failed = unkept(error);
        throw error;
      }
    }
  };
  try {
    await module.release(handle, watched);
  } catch (error) {
    throw failed ?? translated(error, refusal4);
  }
}
function lent2(value, secrets) {
  secrets.push(value);
  return secrets.length - 1;
}
function carried2(headers, secrets) {
  return Array.from(
    headers,
    ([name3, value]) => sameAscii(name3, "authorization") ? [name3, [{ secret: lent2(value, secrets) }]] : [name3, value]
  );
}
function bytes3(body) {
  if (!ArrayBuffer.isView(body)) {
    throw new TypeError("the body of a delivery is verified as the bytes that were received");
  }
  return new Uint8Array(body.buffer, body.byteOffset, body.byteLength);
}
function described2(scheme2) {
  if (scheme2.kind === "body") {
    return {
      kind: scheme2.kind,
      header: scheme2.header,
      prefix: scheme2.prefix,
      hash: scheme2.hash,
      encoding: scheme2.encoding
    };
  }
  return scheme2.kind === "stamped" ? { kind: scheme2.kind, header: scheme2.header, label: scheme2.label } : { kind: scheme2.kind, header: scheme2.header };
}
function named4(at3) {
  return new Date(instant2(at3)).toISOString();
}
function told(clock) {
  return named4(clock.now());
}
function kept4(scheme2, handle) {
  const { proof, id, until } = JSON.parse(handle.proven());
  const verified = {
    scheme: scheme2,
    proof,
    id,
    until: until === null ? null : new Date(until)
  };
  handles.set(verified, handle);
  return verified;
}
function through2(call) {
  return through(call, refusal4);
}
function refusal4(kind, _said, detail) {
  if (!KINDS6.includes(kind)) {
    return void 0;
  }
  const timing = TIMING_NAMES.find((one2) => one2 === detail["timing"]);
  return new Refused2(kind, detail["what"], timing);
}

// packages/ts/clock/src/index.ts
var src_exports8 = {};
__export(src_exports8, {
  StoppedClock: () => StoppedClock,
  StoppedTimer: () => StoppedTimer,
  systemClock: () => systemClock,
  systemTimer: () => systemTimer
});

// packages/ts/clock/src/clock.ts
var systemClock = { now: () => /* @__PURE__ */ new Date() };
var StoppedClock = class {
  /** The time it tells, in milliseconds since 1970. */
  #at;
  /** A clock at `at`. */
  constructor(at3) {
    this.#at = at3.getTime();
  }
  now() {
    return new Date(this.#at);
  }
  /** It tells `at` from now on, forwards or back, as a host does that sets its own clock. */
  set(at3) {
    this.#at = at3.getTime();
  }
  /** It tells the time `milliseconds` later, or earlier where that is below zero. */
  advance(milliseconds) {
    this.#at += milliseconds;
  }
};

// packages/ts/clock/src/timer.ts
var LONGEST_TIMEOUT = 2147483647;
var systemTimer = {
  sleep: async (milliseconds) => {
    let left = milliseconds;
    do {
      const turn = Math.min(left, LONGEST_TIMEOUT);
      await new Promise((resolve) => {
        setTimeout(resolve, turn);
      });
      left -= turn;
    } while (left > 0);
  }
};
var StoppedTimer = class {
  #clock;
  #waits = [];
  /** A timer that moves `clock` by each wait. */
  constructor(clock) {
    this.#clock = clock;
  }
  sleep(milliseconds) {
    this.#waits.push(milliseconds);
    this.#clock.advance(Math.max(milliseconds, 0));
    return Promise.resolve();
  }
  /** Each wait it was asked for, in the order it was asked, as it was asked. */
  waits() {
    return [...this.#waits];
  }
};

// target/lunarlight-auth/.stage/auth/signing.ts
var signing_exports = {};
__export(signing_exports, {
  publicOf: () => publicOf,
  sign: () => sign2,
  verify: () => verify
});

// target/lunarlight-auth/.stage/auth/index.ts
var ENGINES = ["session", "token", "webauthn", "webhook"];
async function requireExports(started) {
  await Promise.all([
    requireWasm(started),
    requireWasm2(started),
    requireWasm3(started),
    requireWasm4(started)
  ]);
}
function whyNot5() {
  const why = Object.entries({
    session: whyNot(),
    token: whyNot2(),
    webauthn: whyNot3(),
    webhook: whyNot4(),
    "webhook-sign": whyNotSigning()
  }).filter((entry) => entry[1] !== void 0);
  return why.length === 0 ? void 0 : Object.fromEntries(why);
}

export {
  src_exports,
  ModuleRequired,
  src_exports2,
  src_exports3,
  src_exports4,
  src_exports5,
  src_exports6,
  src_exports7,
  src_exports8,
  signing_exports,
  ENGINES,
  requireExports,
  whyNot5 as whyNot
};
