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
  let written5 = "";
  for (let at2 = 0; at2 < bytes4.length; at2 += 3) {
    const [a = 0, b = 0, c = 0] = bytes4.subarray(at2, at2 + 3);
    const group = a << 16 | b << 8 | c;
    const characters = Math.min(bytes4.length - at2, 3) + 1;
    for (let index = 0; index < 4; index += 1) {
      written5 += index < characters ? BASE64_ALPHABET.charAt(group >> 18 - 6 * index & 63) : "=";
    }
  }
  return padded ? written5 : written5.replaceAll("=", "");
}
function fromBase64(text) {
  const decoded4 = decode(text);
  return base64(decoded4) === text ? decoded4 : void 0;
}
function fromLenientBase64(text) {
  return decode(text);
}
function decode(text) {
  const out = [];
  let bits3 = 0;
  let held3 = 0;
  for (const character of text) {
    const value = VALUES.get(character);
    if (value !== void 0) {
      bits3 = bits3 << 6 | value;
      held3 += 6;
      if (held3 >= 8) {
        held3 -= 8;
        out.push(bits3 >> held3 & 255);
      }
      bits3 &= (1 << held3) - 1;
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
function numbered(count3, one2, ones) {
  return `${count3} ${count3 === 1 ? one2 : ones}`;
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
function utf8(text) {
  return ENCODER.encode(text);
}
function points(text) {
  return Array.from(text, (character) => Number(character.codePointAt(0)));
}
function byteLength(text) {
  return utf8(text).length;
}
function longerThan(text, most) {
  return utf8(text.slice(0, most + 1)).length > most;
}
var HALVES = /[\uD800-\uDFFF]/gu;
function wellFormed(text) {
  return text.replace(HALVES, "\uFFFD");
}
function endOf(text, taken2) {
  let end2 = text.length;
  while (end2 > 0 && taken2(text.charAt(end2 - 1))) {
    end2 -= 1;
  }
  return end2;
}
function startOf(text, taken2) {
  let start = 0;
  for (let unit = text[start]; unit !== void 0 && taken2(unit); unit = text[start]) {
    start += 1;
  }
  return start;
}
function around(text, taken2) {
  return text.slice(startOf(text, taken2), endOf(text, taken2));
}
function trimmed(text, characters) {
  return around(text, (unit) => characters.includes(unit));
}
function trimmedEnd(text, characters) {
  return text.slice(
    0,
    endOf(text, (unit) => characters.includes(unit))
  );
}
function cut(text, separator) {
  const at2 = text.indexOf(separator);
  return at2 < 0 ? void 0 : [text.slice(0, at2), text.slice(at2 + separator.length)];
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
function holdsControl(text) {
  return Array.from(text).some((character) => isControl(Number(character.codePointAt(0))));
}
function trimmedWhiteEnd(text) {
  return text.slice(0, endOf(text, isWhite));
}
function trimmedWhiteStart(text) {
  return text.slice(startOf(text, isWhite));
}
function trimmedWhite(text) {
  return around(text, isWhite);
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
function trimmedAscii(text) {
  return trimmed(text, " 	\n\f\r");
}
function first(text, most) {
  let [end2, count3] = [0, 0];
  for (const character of text) {
    if (count3 >= most) {
      break;
    }
    end2 += character.length;
    count3 += 1;
  }
  return text.slice(0, end2);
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
  let at2 = 0;
  for (const character of lossy(bytes4)) {
    const written5 = utf8(character);
    if (!same(written5, bytes4.subarray(at2, at2 + written5.length))) {
      break;
    }
    at2 += written5.length;
  }
  return at2;
}
function joined(parts2) {
  const all2 = new Uint8Array(parts2.reduce((length, part) => length + part.length, 0));
  let at2 = 0;
  for (const part of parts2) {
    all2.set(part, at2);
    at2 += part.length;
  }
  return all2;
}
function bytewise(one2, other) {
  const at2 = one2.findIndex((byte, index) => byte !== other[index]);
  if (at2 < 0) {
    return one2.length - other.length;
  }
  return Number(one2[at2]) - (other[at2] ?? -1);
}
function byBytes(one2, other) {
  for (let at2 = 0; at2 < one2.length && at2 < other.length; at2++) {
    const [a, b] = [one2.charCodeAt(at2), other.charCodeAt(at2)];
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
  return one2.length === other.length && one2.every((byte, at2) => byte === other[at2]);
}
function lower(text) {
  return text.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
}
function upper(text) {
  return text.replace(/[a-z]/g, (small) => small.toUpperCase());
}
function upperHex(value, width) {
  return upper(value.toString(16)).padStart(width, "0");
}
function sameAscii(one2, other) {
  return lower(one2) === lower(other);
}
var ESCAPED = /["\\\p{Cc}\p{Cf}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Grapheme_Extend}]|(?! )\p{Zs}/gu;
var HALF = /\p{Cs}/gu;
function debugQuoted(text) {
  return `"${text.replace(HALF, "\uFFFD").replace(ESCAPED, escape)}"`;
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
function hostNameFault(text, rules = {}) {
  const name3 = rules.rooted === true && text.endsWith(".") ? text.slice(0, -1) : text;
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
    const fault2 = wild ? void 0 : labelFault(label);
    if (fault2 !== void 0) {
      return [fault2[0], start + fault2[1]];
    }
    start += label.length + 1;
  }
  const last = name3.slice(name3.lastIndexOf(".") + 1);
  return isNumberLabel(last) ? ["numeric", name3.length - last.length] : void 0;
}
function isHostName(text) {
  return hostNameFault(text) === void 0;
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
  const run3 = label.search(/[^A-Za-z0-9-]|$/);
  if (run3 < label.length && run3 < MOST_HOST_LABEL_BYTES) {
    return ["character", run3];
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
  const text = typeof json === "string" ? wellFormed(json) : textOf(json);
  if (text === void 0 || tooDeep(text)) {
    return void 0;
  }
  try {
    return [
      JSON.parse(text, (name3, value, context = {}) => {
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
function tooDeep(text) {
  let depth = 0;
  let within2 = false;
  let escaped2 = false;
  for (const character of text) {
    if (within2) {
      within2 = escaped2 || character !== '"';
      escaped2 = !escaped2 && character === "\\";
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
    const Reader7 = this.constructor;
    return new Reader7(bytes4, depth);
  }
};

// packages/ts/bytes/src/timestamp.ts
var EARLIEST_TIMESTAMP = -377705023201;
var LATEST_TIMESTAMP = 253402207200;
var EARLIEST_TIMESTAMP_MILLIS = EARLIEST_TIMESTAMP * 1e3;
var LATEST_TIMESTAMP_MILLIS = LATEST_TIMESTAMP * 1e3 + 999;
function secondsOf(date) {
  const at2 = date.getTime();
  return at2 >= EARLIEST_TIMESTAMP_MILLIS && at2 <= LATEST_TIMESTAMP_MILLIS ? Math.trunc(at2 / 1e3) : void 0;
}

// packages/ts/bytes/src/instant.ts
var NANOS_PER_SECOND = 1000000000n;
var NANOS_PER_MILLISECOND = 1000000n;
var LATEST_INSTANT = (BigInt(LATEST_TIMESTAMP) + 1n) * NANOS_PER_SECOND - 1n;
function epochNanos(at2) {
  return BigInt(at2.getTime()) * NANOS_PER_MILLISECOND;
}
function nanosAt(second) {
  return BigInt(second) * NANOS_PER_SECOND;
}
function asSecond(at2) {
  return Number(at2 / NANOS_PER_SECOND);
}
function secondIn(at2) {
  const toward = at2 / NANOS_PER_SECOND;
  return Number(toward * NANOS_PER_SECOND > at2 ? toward - 1n : toward);
}
function secondInDate(date) {
  return Number.isNaN(date.getTime()) ? Number.NaN : secondIn(epochNanos(date));
}
function nanosPast(at2) {
  return Number(at2 - nanosAt(secondIn(at2)));
}
function secondBefore(at2) {
  return secondIn(at2 - 1n);
}
function dateAt(at2) {
  const millis = at2 / NANOS_PER_MILLISECOND;
  return new Date(Number(millis * NANOS_PER_MILLISECOND > at2 ? millis - 1n : millis));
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
  constructor(bytes4, refused5) {
    this.#rest = bytes4;
    this.#refused = refused5;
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
    const taken2 = this.#rest.subarray(0, length);
    this.#rest = this.#rest.subarray(length);
    return taken2;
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
  constructor(kind, says3, at2) {
    super(`${says3}, at byte ${at2}`);
    this.kind = kind;
    this.at = at2;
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
  constructor(kind, says3, text, at2, ends) {
    const line2 = typeof text === "number" ? text : lineAt(text, at2, ends === "all");
    super(`line ${line2}: ${says3}`);
    this.kind = kind;
    this.at = at2;
    this.line = line2;
  }
};
function lineAt(bytes4, at2, lone = true) {
  let line2 = 1;
  const end2 = Math.min(at2, bytes4.length);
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
function fromHex(text) {
  if (text.length % 2 !== 0 || !/^[0-9A-Fa-f]*$/u.test(text)) {
    return void 0;
  }
  return Uint8Array.from(
    { length: text.length / 2 },
    (_, at2) => Number.parseInt(text.slice(2 * at2, 2 * at2 + 2), 16)
  );
}
function isLowerHex(text) {
  return /^[0-9a-f]*$/u.test(text);
}

// packages/ts/bytes/src/words.ts
var HALF3 = 4294967296;
function turned32(word, by) {
  return (word << by | word >>> 32 - by) >>> 0;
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
    INITIAL.forEach((word, at2) => {
      this.#hash.setUint32(at2 * 4, word);
    });
  }
  /** Adds `bytes` after those before them, and answers this hash for the next. */
  update(bytes4) {
    this.#length += bytes4.length;
    for (let at2 = 0; at2 < bytes4.length; ) {
      const taken2 = Math.min(64 - this.#filled, bytes4.length - at2);
      this.#block.set(bytes4.subarray(at2, at2 + taken2), this.#filled);
      this.#filled += taken2;
      at2 += taken2;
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
  const word = (t) => w.getUint32(t * 4);
  for (let t = 0; t < 64; t++) {
    if (t < 16) {
      w.setUint32(t * 4, view.getUint32(t * 4));
    } else {
      const [early, late] = [word(t - 15), word(t - 2)];
      const s0 = turned32(early, 32 - 7) ^ turned32(early, 32 - 18) ^ early >>> 3;
      const s1 = turned32(late, 32 - 17) ^ turned32(late, 32 - 19) ^ late >>> 10;
      w.setUint32(t * 4, word(t - 16) + s0 + word(t - 7) + s1);
    }
  }
  let [a, b, c, d, e, f, g, h] = Array.from(
    { length: 8 },
    (_, at2) => hash.getUint32(at2 * 4)
  );
  for (const [t, k] of K.entries()) {
    const s1 = turned32(e, 32 - 6) ^ turned32(e, 32 - 11) ^ turned32(e, 32 - 25);
    const choice = e & f ^ ~e & g;
    const first2 = h + s1 + choice + k + word(t) >>> 0;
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
  [a, b, c, d, e, f, g, h].forEach((added, at2) => {
    hash.setUint32(at2 * 4, hash.getUint32(at2 * 4) + added);
  });
}

// packages/ts/bytes/src/uuid.ts
var UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu;
function uuidText(bytes4) {
  if (bytes4.length !== 16) {
    throw new RangeError(`a UUID is 16 bytes, and ${String(bytes4.length)} are none`);
  }
  const digits2 = hex(bytes4);
  return `${digits2.slice(0, 8)}-${digits2.slice(8, 12)}-${digits2.slice(12, 16)}-${digits2.slice(16, 20)}-${digits2.slice(20)}`;
}
function uuidBytes(text) {
  if (!UUID.test(text)) {
    return void 0;
  }
  return fromHex(text.replaceAll("-", ""));
}

// packages/ts/bytes/src/xml.ts
var Refusal = class extends Error {
  name = "Refusal";
  kind;
  /** The unit of the text where what is refused starts. */
  at;
  constructor(kind, at2) {
    super(`the XML is refused as ${kind} at ${String(at2)}`);
    this.kind = kind;
    this.at = at2;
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
function nameAt(text, at2) {
  NAME.lastIndex = at2;
  return NAME.exec(text)?.[0];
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
  constructor(text, depth) {
    this.text = text;
    this.depth = depth;
    const found = UNALLOWED.exec(text);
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
  complete(element2) {
    const open = [element2];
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
    return element2;
  }
  #step() {
    const { text } = this;
    if (this.#closing) {
      this.#closing = false;
      this.#open.pop();
      return { end: true };
    }
    const at2 = this.#at;
    if (at2 >= text.length) {
      if (this.#open.length > 0) {
        throw new Refusal("malformed", text.length);
      }
      if (!this.#rooted) {
        throw new Refusal("no_root", text.length);
      }
      return { eof: true };
    }
    if (text[at2] !== "<") {
      return this.#characters(at2);
    }
    if (text.startsWith("<?", at2)) {
      this.#at = this.#past(at2, 2, "?>");
      return { other: true };
    }
    if (text.startsWith("<!--", at2)) {
      this.#at = this.#past(at2, 4, "-->");
      return { other: true };
    }
    if (text.startsWith("<![CDATA[", at2)) {
      const end2 = this.#past(at2, 9, "]]>");
      if (this.#open.length === 0) {
        throw new Refusal("malformed", at2);
      }
      this.#at = end2;
      const said = text.slice(at2 + 9, end2 - 3).replace(/\r\n?/g, "\n");
      return { text: { said, start: at2 } };
    }
    if (text.startsWith("<!DOCTYPE", at2)) {
      throw new Refusal("doctype", at2);
    }
    if (text.startsWith("</", at2)) {
      return this.#close(at2);
    }
    return this.#opening(at2);
  }
  /** Where the first `close` ends that is past the `opened` units that open what starts at `at`. */
  #past(at2, opened, close) {
    const end2 = this.text.indexOf(close, at2 + opened);
    if (end2 === -1) {
      throw new Refusal("malformed", at2);
    }
    return end2 + close.length;
  }
  #characters(at2) {
    const { text } = this;
    let end2 = text.indexOf("<", at2);
    if (end2 === -1) {
      end2 = text.length;
    }
    const raw = text.slice(at2, end2);
    if (UNALLOWED.test(raw)) {
      throw new Refusal("malformed", this.#unallowed);
    }
    this.#at = end2;
    if (this.#open.length === 0) {
      const written5 = raw.search(/[^ \t\n\r]/);
      if (written5 >= 0) {
        throw new Refusal("malformed", at2 + written5);
      }
      return { other: true };
    }
    const close = raw.indexOf("]]>");
    if (close >= 0) {
      throw new Refusal("malformed", at2 + close);
    }
    return { text: { said: decoded(raw, at2, false), start: at2 } };
  }
  #close(at2) {
    const { text } = this;
    const name3 = nameAt(text, at2 + 2);
    const end2 = text.indexOf(">", at2);
    if (name3 === void 0 || end2 === -1 || !/^[ \t\n\r]*$/.test(text.slice(at2 + 2 + name3.length, end2))) {
      throw new Refusal("malformed", at2);
    }
    if (this.#open.at(-1) !== name3) {
      throw new Refusal("malformed", at2);
    }
    this.#open.pop();
    this.#at = end2 + 1;
    return { end: true };
  }
  #opening(at2) {
    const { text } = this;
    if (this.#open.length === 0 && this.#rooted) {
      throw new Refusal("malformed", at2);
    }
    if (this.#open.length >= this.depth) {
      throw new Refusal("too_deep", at2);
    }
    const name3 = nameAt(text, at2 + 1);
    if (name3 === void 0) {
      throw new Refusal("malformed", at2);
    }
    let place2 = at2 + 1 + name3.length;
    const attributes = [];
    const names2 = /* @__PURE__ */ new Set();
    for (; ; ) {
      const spaced = SPACE.test(text.charAt(place2));
      place2 = spaceEnd(text, place2);
      if (text.startsWith("/>", place2) || text.charAt(place2) === ">") {
        break;
      }
      const [attribute, next] = attributeAt(text, place2, spaced, names2);
      attributes.push(attribute);
      place2 = next;
    }
    const empty = text.startsWith("/>", place2);
    this.#at = place2 + (empty ? 2 : 1);
    this.#open.push(name3);
    this.#rooted = true;
    this.#closing = empty;
    return { start: { local: local(name3), attributes, start: at2, content: [] } };
  }
};
function spaceEnd(text, place2) {
  let end2 = place2;
  while (SPACE.test(text.charAt(end2))) {
    end2++;
  }
  return end2;
}
function attributeAt(text, start, spaced, names2) {
  const name3 = spaced ? nameAt(text, start) : void 0;
  if (name3 === void 0 || names2.has(name3)) {
    throw new Refusal("malformed", start);
  }
  names2.add(name3);
  let place2 = spaceEnd(text, start + name3.length);
  if (text.charAt(place2) !== "=") {
    throw new Refusal("malformed", place2);
  }
  place2 = spaceEnd(text, place2 + 1);
  const quote = text.charAt(place2);
  const closing = quote === '"' || quote === "'" ? text.indexOf(quote, place2 + 1) : -1;
  const raw = closing === -1 ? "<" : text.slice(place2 + 1, closing);
  if (raw.includes("<")) {
    throw new Refusal("malformed", place2);
  }
  return [{ local: local(name3), value: decoded(raw, place2 + 1, true) }, closing + 1];
}
function decoded(raw, at2, attribute) {
  return raw.replace(/&[^;]*;?|\r\n?|[\n\t]/g, (found, place2) => {
    if (found.startsWith("&")) {
      if (!found.endsWith(";")) {
        throw new Refusal("malformed", at2 + place2);
      }
      return referenced(found.slice(1, -1), at2 + place2);
    }
    if (attribute) {
      return " ";
    }
    return found.startsWith("\r") ? "\n" : found;
  });
}
function referenced(name3, at2) {
  if (/^#(?:\d+|x[\dA-Fa-f]+)$/.test(name3)) {
    const point = name3.startsWith("#x") ? Number.parseInt(name3.slice(2), 16) : Number(name3.slice(1));
    const character = point <= 1114111 ? String.fromCodePoint(point) : "\0";
    if (UNALLOWED.test(character) || point >= 55296 && point < 57344) {
      throw new Refusal("malformed", at2);
    }
    return character;
  }
  const named4 = ENTITIES.get(name3);
  if (named4 !== void 0) {
    return named4;
  }
  throw new Refusal(nameAt(name3, 0) === name3 ? "entity" : "malformed", at2);
}
function child(element2, name3) {
  for (const node of element2.content) {
    if ("local" in node && node.local === name3) {
      return node;
    }
  }
  return void 0;
}
function children(element2, name3) {
  return element2.content.filter(
    (node) => "local" in node && node.local === name3
  );
}
function path(element2, names2) {
  let found = element2;
  for (const name3 of names2) {
    found = found === void 0 ? void 0 : child(found, name3);
  }
  return found;
}
function ownText(element2) {
  return element2.content.map((node) => "said" in node ? node.said : "").join("");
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
  withExpires(at2) {
    const held3 = new _Secret(this.#value, this.name);
    held3.#expires = instant(at2);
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
  const at2 = instant(now);
  return expires !== void 0 && at2 >= expires;
}
function instant(at2) {
  const milliseconds = at2.getTime();
  if (Number.isNaN(milliseconds)) {
    throw new RangeError("an Invalid Date is no instant");
  }
  return milliseconds;
}
function same2(held3, presented) {
  let differs = held3.length ^ presented.length;
  presented.forEach((byte, at2) => {
    differs |= byte ^ Number(held3[at2 % held3.length]);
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
  withExpires(at2) {
    const held3 = new _SecretBytes(this.#value, this.name);
    held3.#expires = instant(at2);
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
    (whole5, token2) => whole5.slice(0, whole5.length - token2.length) + marker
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
  return [...CREDENTIAL_WORDS, ...ACCOUNT_WORDS].some((word) => joined2.includes(lower(word))) || raised.split(/[^A-Z0-9]/).some((word) => WHOLE_WORDS.includes(word));
}

// packages/ts/secret/src/login.ts
var SECRET_HEADERS = /* @__PURE__ */ new Set([
  "AUTHORIZATION",
  "PROXY-AUTHORIZATION",
  "COOKIE",
  "SET-COOKIE"
]);
var KEY_LENGTH = 20;
function words(text) {
  return Array.from(text, (unit) => isWhite(unit) ? " " : unit).join("").split(" ").filter((word) => word !== "");
}
function hidesTheLine(name3) {
  return SECRET_HEADERS.has(upper(name3));
}
function readsAsName(text) {
  return /^[\p{Alphabetic}\p{N}_.-]+$/u.test(text);
}
function namesAField(word) {
  return !/^\p{Alphabetic}[^\P{Lowercase}\P{Alphabetic}]*$/u.test(word);
}
function readsAsSetting(name3, value) {
  return namesAField(name3) || words(value).length === 1;
}
function namesAKey(segment) {
  const raised = upper(segment);
  return CREDENTIAL_WORDS.some((marker) => raised.includes(marker));
}
function end(text, ends) {
  const at2 = text.split("").findIndex(ends);
  return at2 < 0 ? text.length : at2;
}
function login(value) {
  const address = cut(value, "://");
  if (address === void 0) {
    return void 0;
  }
  const [scheme2, rest] = address;
  const at2 = loginEnds(rest);
  return at2 === void 0 ? void 0 : [scheme2, rest.slice(0, at2), rest.slice(at2)];
}
function opensPath(unit) {
  return "/?#".includes(unit);
}
function endsHost(unit) {
  return opensPath(unit) || isWhite(unit);
}
function loginEnds(rest) {
  const ends = end(rest, opensPath);
  const authority2 = rest.slice(0, ends);
  const closes = authority2.lastIndexOf("@");
  if (closes >= 0) {
    return closes;
  }
  const password = cut(authority2, ":")?.[1];
  if (password === void 0 || authority2.startsWith("[") || /^\d*$/.test(password)) {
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
  const at2 = ends + between2.length;
  return at2 + 1 + host2.slice(0, end(host2, endsHost)).lastIndexOf("@");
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
  const [authority2, path2] = located;
  return { scheme: scheme2, authority: authority2, path: path2, tail: rest.slice(ends) };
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
  and(text) {
    return new _SecretText([...this.segments, text]);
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
function withoutSecrets(text, secrets, standIn) {
  return [...secrets].filter((secret) => secret.expose() !== "").map((secret) => ({ secret, bytes: byteLength(secret.expose()) })).sort((one2, other) => other.bytes - one2.bytes).reduce((said, { secret }) => said.split(secret.expose()).join(standIn(secret)), text);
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
  withheldText(text) {
    return lines(text).map((line2) => this.withheld(line2)).join("\n");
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
    const [count3] = counts(most);
    const read5 = first(wellFormed(said), Math.max(4 * count3, 1024));
    return this.withheldText(first(this.withheldText(read5), count3));
  }
  /**
   * One line as it is safe to show: a setting whose name is not vouched for keeps its name and
   * loses its value.
   *
   * The separator is whichever of `:` and `=` comes first, because either can appear inside the
   * other's value. What stands before it is a name only where it is one and what follows is a
   * value rather than a clause; a sentence is read for the credentials inside it instead.
   */
  withheldBy(given, vouchedFor) {
    const line2 = withoutJwts(given, this.marker);
    const at2 = line2.search(/[:=]/);
    if (at2 < 0) {
      return line2;
    }
    const [name3, separator, value] = [line2.slice(0, at2), line2.charAt(at2), line2.slice(at2 + 1)];
    if (this.alreadyWithheld(value)) {
      return line2;
    }
    const named4 = trimmedWhite(name3);
    if (hidesTheLine(named4)) {
      return `${name3}${separator} ${this.marker}`;
    }
    if (!readsAsName(named4) || !readsAsSetting(named4, value) || vouchedFor(named4)) {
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
      const at2 = loginEnds(after2);
      shown += `${before}://${at2 === void 0 ? "" : this.marker}`;
      rest = after2.slice(at2);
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
      const named4 = namesAKey(segment);
      const keyed2 = afterAName && !named4 || readsAsKey(segment);
      afterAName = named4;
      return keyed2 && !this.alreadyWithheld(segment) ? this.marker : segment;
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
    const at2 = [token2.indexOf(":"), token2.indexOf("=")].filter((found) => found !== -1).sort((one2, other) => one2 - other).find((found) => isSecret(token2.slice(0, found)));
    if (at2 === void 0) {
      return void 0;
    }
    return !this.alreadyWithheld(token2.slice(at2 + 1)) ? `${token2.slice(0, at2 + 1)}${this.marker}` : void 0;
  }
  /**
   * A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is secret
   * withheld: each piece between `&` or `;` is asked as a setting of its own.
   */
  paired(word) {
    return word.replace(/[^&;]+/g, (pair) => this.joined(pair) ?? pair);
  }
  /** One token carrying a query of parameters, with the query withheld wholesale. */
  queried(token2) {
    return cut(token2, "?")?.[1].includes("=") === true ? this.withoutQuery(token2) : void 0;
  }
};
function lines(text) {
  const all2 = text.split("\n");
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
function withheldText(text) {
  return standard.withheldText(text);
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
function fromCose(number2) {
  return BY_CURVE[number2] ?? ALGORITHMS.find((algorithm) => coseOf(algorithm) === number2);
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
function fromBase642(text) {
  return fromBase64(text);
}
function fromBase64Into(text, into) {
  return written(fromBase642(text), into);
}
function written(read5, into) {
  if (read5 === void 0 || read5.length > into.length) {
    return void 0;
  }
  into.set(read5);
  return read5.length;
}
function hex2(bytes4) {
  return hex(bytes4);
}
function fromHex2(text) {
  return fromHex(text);
}
function isLowerHex2(text) {
  return isLowerHex(text);
}

// packages/ts/crypto/src/base64url.ts
function base64url(bytes4) {
  return base64(bytes4, false).replaceAll("+", "-").replaceAll("/", "_");
}
function fromBase64url(text) {
  if (!/^[A-Za-z0-9_-]*$/.test(text)) {
    return void 0;
  }
  const standard2 = text.replaceAll("-", "+").replaceAll("_", "/");
  return fromBase64(standard2.padEnd(Math.ceil(standard2.length / 4) * 4, "="));
}
function fromBase64urlInto(text, into) {
  return written(fromBase64url(text), into);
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
function naming(name3, read5) {
  try {
    return read5();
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
  static fromBase64url(text) {
    return _AgreementPublicKey.of(fromBase64url(text) ?? throwing(new KeyError("encoding")));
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
  constructor(publicKey2, auth) {
    this.public = publicKey2;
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
function readCoded(sealed2) {
  const reader = new ByteReader(sealed2.slice(), () => {
    throw new CutShort();
  });
  try {
    const salt = reader.take(SALT_LENGTH);
    const recordSize = reader.u32();
    const keyId = reader.countedU8();
    return recordSize < FEWEST_RECORD_BYTES ? void 0 : { salt, coding: { recordSize, keyId }, records: reader.left() };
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
function tag(tagClass2, constructed, number2) {
  return (CLASSES.indexOf(tagClass2) * 2 + (constructed ? 1 : 0)) * FORM + number2;
}
function explicit(number2) {
  return tag("context", true, number2);
}
function implicit(number2) {
  return tag("context", false, number2);
}
function tagFromByte(byte) {
  const written5 = Uint8Array.of(byte);
  return written5[0] === byte ? tagAt(written5)?.[0] : void 0;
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
  let number2 = 0;
  for (let at2 = 1; at2 <= 4; at2 += 1) {
    const byte = der[at2];
    if (byte === void 0 || at2 === 1 && byte === 128) {
      return void 0;
    }
    number2 = number2 * 128 + (byte & 127);
    if (byte < 128) {
      return number2 >= 31 ? [form * FORM + number2, at2 + 1] : void 0;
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
      const count3 = first2 & 127;
      const bytes4 = this.#rest.subarray(start, start + count3);
      length = bytes4.reduce((sum, byte) => sum * 256 + byte, 0);
      if (bytes4[0] === 0 || length < 128) {
        return void 0;
      }
      start += count3;
    }
    if (this.#rest.length - start < length) {
      return void 0;
    }
    const element2 = {
      tag: found[0],
      content: this.#rest.subarray(start, start + length),
      encoded: this.#rest.subarray(0, start + length)
    };
    this.#rest = this.#rest.subarray(start + length);
    return element2;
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
  const [first2, second] = content2 ?? [];
  if (content2 === void 0 || first2 === void 0 || first2 >= 128) {
    return void 0;
  }
  if (first2 !== 0) {
    return content2;
  }
  return second !== void 0 && second < 128 ? void 0 : content2.subarray(1);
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
  const number2 = tagNumber(of);
  const first2 = (Math.floor(of / FORM) >> 1) * 64 + (tagConstructed(of) ? 32 : 0);
  if (number2 < 31) {
    return [first2 + number2];
  }
  const groups = [];
  for (let left = number2; left > 0; left = Math.floor(left / 128)) {
    groups.unshift(left % 128 | (groups.length === 0 ? 0 : 128));
  }
  return [first2 + 31, ...groups];
}
function header(tag2, length) {
  const head = [];
  for (let left = length; left > 0; left = Math.floor(left / 256)) {
    head.unshift(left % 256);
  }
  const written5 = length < 128 ? [length] : [128 | head.length, ...head];
  return Uint8Array.of(...identifier(tag2), ...written5);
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
function unarmour(text, decode2 = true) {
  const trimmed3 = trimmedWhite(text);
  if (!trimmed3.startsWith("-----BEGIN ")) {
    return void 0;
  }
  const opened = trimmed3.slice("-----BEGIN ".length);
  const at2 = opened.indexOf("-----");
  const after2 = opened.slice(at2 + 5);
  const label = opened.slice(0, at2);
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
function low(view, word) {
  return view.getUint32(8 * word, true);
}
function high(view, word) {
  return view.getUint32(8 * word + 4, true);
}
function put(view, word, upper2, lower2) {
  view.setUint32(8 * word, lower2, true);
  view.setUint32(8 * word + 4, upper2, true);
}
function add(view, word, upper2, lower2) {
  const sum = low(view, word) + lower2;
  put(view, word, high(view, word) + upper2 + Math.floor(sum / HALF4), sum);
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
function xorTurned(view, word, other, by) {
  const upper2 = high(view, word) ^ high(view, other);
  const lower2 = low(view, word) ^ low(view, other);
  const [top, bottom] = turned64(upper2, lower2, 64 - by);
  put(view, word, top, bottom);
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
    const [first2, second, third, fourth] = [place2(a), place2(b), place2(c), place2(d)];
    sum(view, first2, second, 0, quarter);
    xorTurned(view, fourth, first2, 32);
    sum(view, third, fourth, 1, quarter);
    xorTurned(view, second, third, 24);
    sum(view, first2, second, 2, quarter);
    xorTurned(view, fourth, first2, 16);
    sum(view, third, fourth, 3, quarter);
    xorTurned(view, second, third, 63);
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
  IV.forEach(([upper2, lower2], word) => {
    put(hash, word, upper2, lower2);
  });
  put(hash, 0, high(hash, 0), low(hash, 0) ^ 16842752 ^ length);
  const state = new DataView(new ArrayBuffer(128));
  const blocks = Math.max(1, Math.ceil(bytes4.length / 128));
  for (let block2 = 0; block2 < blocks; block2 += 1) {
    const words2 = new Uint8Array(128);
    words2.set(bytes4.subarray(128 * block2, 128 * block2 + 128));
    const message = new DataView(words2.buffer);
    const last = block2 === blocks - 1;
    const counted2 = last ? bytes4.length : 128 * (block2 + 1);
    IV.forEach(([upper2, lower2], word) => {
      put(state, word, high(hash, word), low(hash, word));
      put(state, word + 8, upper2, lower2);
    });
    const [countHigh, countLow] = halves(counted2);
    put(state, 12, high(state, 12) ^ countHigh, low(state, 12) ^ countLow);
    if (last) {
      put(state, 14, ~high(state, 14), ~low(state, 14));
    }
    for (let turn = 0; turn < 12; turn += 1) {
      round(
        state,
        (at2) => at2,
        (view, into, from, step2, quarter) => {
          add(view, into, high(view, from), low(view, from));
          if (step2 % 2 === 0) {
            const at2 = 16 * (turn % 10) + 2 * quarter + step2 / 2;
            const word = Number.parseInt(SIGMA.charAt(at2), 16);
            add(view, into, high(message, word), low(message, word));
          }
        }
      );
    }
    for (let word = 0; word < 8; word += 1) {
      put(
        hash,
        word,
        high(hash, word) ^ high(state, word) ^ high(state, word + 8),
        low(hash, word) ^ low(state, word) ^ low(state, word + 8)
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
  const chained = Math.ceil(length / 32) - 2;
  const out = new Uint8Array(length);
  let hash = blake2b(first2, 64);
  out.set(hash.subarray(0, 32));
  for (let link = 1; link < chained; link += 1) {
    hash = blake2b(hash, 64);
    out.set(hash.subarray(0, 32), 32 * link);
  }
  out.set(blake2b(hash, length - 32 * chained), 32 * chained);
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
function compress2(x, y, into, kept2) {
  for (let at2 = 0; at2 < BLOCK; at2 += 4) {
    const mixed = x.getUint32(at2, true) ^ y.getUint32(at2, true);
    WORKING.setUint32(at2, mixed, true);
    KEPT.setUint32(at2, kept2 ? mixed ^ into.getUint32(at2, true) : mixed, true);
  }
  for (let row2 = 0; row2 < 8; row2 += 1) {
    round(WORKING, (at2) => 16 * row2 + at2, multiplied);
  }
  for (let column = 0; column < 8; column += 1) {
    round(WORKING, (at2) => 2 * column + 16 * (at2 >>> 1) + (at2 & 1), multiplied);
  }
  for (let at2 = 0; at2 < BLOCK; at2 += 4) {
    into.setUint32(at2, KEPT.getUint32(at2, true) ^ WORKING.getUint32(at2, true), true);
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
  const finished = pass === 0 ? slice * segment : lane - segment;
  const passed = index === 0 ? -1 : 0;
  const area = finished + (sameLane ? index - 1 : passed);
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
  [pass, lane, slice, filling.lane * lanes, filling.passes, 2].forEach((value, word) => {
    put(input, word, 0, value);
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
    const word = independent ? index % 128 : 0;
    const pseudo = [high(source, word), low(source, word)];
    const other = block(filling, ...reference(filling, pass, slice, lane, index, pseudo));
    compress2(previous, other, block(filling, lane, column), true);
  }
}
function argon2id(password, salt, memory, passes2, lanes, length) {
  const start = blake2b(
    joined([
      le32(lanes),
      le32(length),
      le32(memory),
      le32(passes2),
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
    passes: passes2,
    lane,
    segment: lane / 4
  };
  for (let at2 = 0; at2 < lanes; at2 += 1) {
    for (const column of [0, 1]) {
      const made = stretched(joined([start, le32(column), le32(at2)]), BLOCK);
      new Uint8Array(filling.memory, BLOCK * (lane * at2 + column), BLOCK).set(made);
    }
  }
  for (let pass = 0; pass < passes2; pass += 1) {
    for (let slice = 0; slice < 4; slice += 1) {
      for (let at2 = 0; at2 < lanes; at2 += 1) {
        fillSegment(filling, pass, slice, at2);
      }
    }
  }
  const last = new DataView(new ArrayBuffer(BLOCK));
  for (let at2 = 0; at2 < lanes; at2 += 1) {
    const column = block(filling, at2, lane - 1);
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
  const bits3 = BigInt(WORDS * 32);
  const scale = 1n << bits3 + GUARD;
  const pi = 16n * arctangentOf(5n, scale) - 4n * arctangentOf(239n, scale);
  const written5 = (pi - 3n * scale >> GUARD).toString(16);
  const words2 = new DataView(new ArrayBuffer(WORDS * 4));
  for (let word = 0; word < WORDS; word += 1) {
    words2.setUint32(4 * word, Number.parseInt(written5.slice(8 * word, 8 * word + 8), 16));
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
  #word(at2) {
    return this.#words.getUint32(4 * at2);
  }
  /** Blowfish's round function: the four tables looked up by the four bytes of `half`. */
  #mixed(half2) {
    const first2 = this.#word(18 + (half2 >>> 24));
    const second = this.#word(18 + 256 + (half2 >>> 16 & 255));
    const third = this.#word(18 + 512 + (half2 >>> 8 & 255));
    const fourth = this.#word(18 + 768 + (half2 & 255));
    return (first2 + second >>> 0 ^ third) + fourth >>> 0;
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
    for (let word = 0; word < 18; word += 1) {
      this.#words.setUint32(4 * word, this.#word(word) ^ streamed(key, keyAt));
    }
    const saltAt = { at: 0 };
    let [left, right] = [0, 0];
    for (let word = 0; word < WORDS; word += 2) {
      if (salt !== void 0) {
        left ^= streamed(salt, saltAt);
        right ^= streamed(salt, saltAt);
      }
      [left, right] = this.encrypted(left >>> 0, right >>> 0);
      this.#words.setUint32(4 * word, left);
      this.#words.setUint32(4 * word + 4, right);
    }
  }
};
function streamed(bytes4, from) {
  let word = 0;
  for (let byte = 0; byte < 4; byte += 1) {
    word = (word << 8 | bytes4.getUint8(from.at)) >>> 0;
    from.at = (from.at + 1) % bytes4.byteLength;
  }
  return word;
}
var ORPHEAN = [
  [1332899944, 1700884034],
  [1701343084, 1684370003],
  [1668446532, 1869963892]
];
function bcrypt(cost, salt, password) {
  const taken2 = password.subarray(0, 72);
  const bytes4 = new Uint8Array(Math.min(taken2.length + 1, 72));
  bytes4.set(taken2);
  const key = new DataView(bytes4.buffer);
  const salted = new DataView(salt.buffer, salt.byteOffset, salt.byteLength);
  const state = new Blowfish();
  state.expanded(key, salted);
  for (let round2 = 0; round2 < 2 ** cost; round2 += 1) {
    state.expanded(key);
    state.expanded(salted);
  }
  const out = new DataView(new ArrayBuffer(24));
  ORPHEAN.forEach(([first2, second], pair) => {
    let [left, right] = [first2, second];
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
  constructor(memory = 262144, passes2 = 32, lanes = 16, cost = 16) {
    [this.#memory, this.#passes, this.#lanes, this.#cost] = counts(memory, passes2, lanes, cost);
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
  passes(passes2) {
    return new _Limits(this.#memory, passes2, this.#lanes, this.#cost);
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
function translated(text, from, to) {
  let out = "";
  for (const character of text) {
    const at2 = from.indexOf(character);
    if (at2 < 0) {
      return void 0;
    }
    out += to.charAt(at2);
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
function fromUnpadded(text, alphabet) {
  const read5 = fromBase64url(translated(text, alphabet, BASE64URL_ALPHABET) ?? "=");
  if (read5 === void 0) {
    throw new PasswordError("malformed");
  }
  return read5;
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
      const { memory, passes: passes2, lanes } = hashing;
      return Object.freeze({ name: hashing.name, memory, passes: passes2, lanes });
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
function decimal(text) {
  const value = /^(?:0|[1-9]\d*)$/.test(text) ? Number(text) : Number.NaN;
  if (!(value <= MOST_PARAMETER)) {
    throw new PasswordError("malformed");
  }
  return value;
}
function namedDecimal(text, name3) {
  if (!text.startsWith(name3)) {
    throw new PasswordError("malformed");
  }
  return decimal(text.slice(name3.length));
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
  const named4 = parameters.split(",");
  if (named4.length > 3 && named4.slice(3).every((one2) => one2.startsWith("keyid=") || one2.startsWith("data="))) {
    throw new PasswordError("unsupported");
  }
  if (named4.length !== 3) {
    throw new PasswordError("malformed");
  }
  const [memory, passes2, lanes] = named4;
  return {
    hashing: {
      name: "argon2id",
      memory: namedDecimal(memory, "m="),
      passes: namedDecimal(passes2, "t="),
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
  constructor(read5) {
    super(SecretBytes.of(read5.hash));
    this.#hashing = copied(read5.hashing);
    this.#letter = read5.letter;
    this.#salt = new Uint8Array(read5.salt);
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
  static read(text, limits = new Limits2(), qtIterations = QT_ITERATIONS) {
    if (byteLength(text) > MOST_WRITTEN_BYTES) {
      throw new PasswordError("malformed");
    }
    let read5;
    if (text.startsWith("$argon2")) {
      read5 = argon2Read(text.slice("$argon2".length));
    } else if (text.startsWith("$2")) {
      read5 = bcryptRead(text.slice("$2".length));
    } else if (text.startsWith("@ByteArray(")) {
      read5 = qtRead(text.slice("@ByteArray(".length), qtIterations);
    } else {
      throw new PasswordError("malformed");
    }
    if (!valid(read5.hashing) || !lengthsFit(read5.hashing, read5.salt.length, read5.hash.length)) {
      throw new PasswordError("invalid");
    }
    if (!within(read5.hashing, limits)) {
      throw new PasswordError("too_costly");
    }
    return new _PasswordHash(read5);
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
        const { memory, passes: passes2, lanes } = hashing;
        const parameters = `m=${memory},t=${passes2},p=${lanes}`;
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
      const kept2 = this.exposeSecret();
      const hash = await derived(this.#hashing, bytes4, this.#salt, kept2.expose().length);
      return SecretBytes.of(hash).sameAs(kept2);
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
function unarmour2(text) {
  const label = unarmour(text, false)?.[0];
  if (label === void 0) {
    throw new PemError("armour");
  }
  publicLabel(label);
  const der = unarmour(text)?.[1];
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
  constructor(kind, at2) {
    super(at2 === void 0 ? SAYS4[kind] : `${SAYS4[kind]}, at byte ${String(at2)}`);
    this.kind = kind;
    this.at = at2;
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
  static readPrefix(given, limits = new Limits3()) {
    if (given.length > limits.mostBytes()) {
      throw new CborError("too_long");
    }
    const bytes4 = Uint8Array.from(given);
    const nodes = [];
    const open = [];
    let at2 = 0;
    for (; ; ) {
      const head = readHead(bytes4, at2);
      check(head, at2);
      if (nodes.length >= limits.mostItems()) {
        throw new CborError("items", at2);
      }
      const node = shape(bytes4, head, at2, open.length, limits);
      const index = nodes.length;
      node.next = index + 1;
      nodes.push(node);
      const start = at2;
      at2 = node.end;
      if (node.count > 0) {
        open.push({
          node,
          left: node.count,
          map: node.shape === "map",
          keyNext: true,
          lastKey: void 0
        });
      } else if (closed(bytes4, open, nodes.length, start, at2)) {
        return new _Document(bytes4, nodes, at2);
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
function closed(bytes4, open, next, start, at2) {
  let from = start;
  for (let container = open.at(-1); container !== void 0; container = open.at(-1)) {
    if (container.map) {
      if (container.keyNext) {
        const key = bytes4.subarray(from, at2);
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
    const finished = container.node;
    finished.end = at2;
    finished.next = next;
    from = finished.start;
  }
  return true;
}
var WIDTHS = { 24: 1, 25: 2, 26: 4, 27: 8 };
function readHead(bytes4, at2) {
  const first2 = bytes4[at2];
  if (first2 === void 0) {
    throw new CborError("truncated", at2);
  }
  const info = first2 & 31;
  if (info >= 28) {
    throw new CborError(info === 31 ? "indefinite" : "reserved", at2);
  }
  const width = WIDTHS[info] ?? 0;
  const end2 = at2 + 1 + width;
  if (end2 > bytes4.length) {
    throw new CborError("truncated", at2);
  }
  let argument = BigInt(info);
  if (width > 0) {
    argument = 0n;
    for (const byte of bytes4.subarray(at2 + 1, end2)) {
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
function check({ major, info, argument }, at2) {
  if (major === 7) {
    if (info >= 20 && info <= 22) {
      return;
    }
    throw new CborError(info >= 25 ? "float" : "simple", at2);
  }
  if (argument < (FEWEST[info] ?? 0n)) {
    throw new CborError("not_minimal", at2);
  }
  if (major === 6) {
    throw new CborError("tag", at2);
  }
}
function shape(bytes4, head, at2, depth, limits) {
  const { major, info, argument, end: end2 } = head;
  const left = BigInt(bytes4.length - end2);
  const made = (shaped, value, count3, after2 = end2) => ({
    shape: shaped,
    value,
    count: count3,
    start: at2,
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
        throw new CborError("truncated", at2);
      }
      const content2 = bytes4.slice(end2, end2 + Number(argument));
      const after2 = end2 + content2.length;
      return major === 2 ? made("bytes", content2, 0, after2) : made("text", textAt(content2, at2), 0, after2);
    }
    case 4:
    case 5: {
      if (depth >= limits.mostDepth()) {
        throw new CborError("depth", at2);
      }
      const count3 = major === 5 ? 2n * argument : argument;
      if (count3 > left) {
        throw new CborError("truncated", at2);
      }
      return made(major === 5 ? "map" : "array", null, Number(count3));
    }
    default:
      return info === 22 ? made("null", null, 0) : made("bool", info === 21, 0);
  }
}
function textAt(content2, at2) {
  const text = textOf(content2);
  if (text === void 0) {
    throw new CborError("utf8", at2);
  }
  return text;
}
function keyed(last, key, at2) {
  if (last === void 0) {
    return;
  }
  const order = bytewise(last, key);
  if (order < 0) {
    return;
  }
  throw new CborError(order === 0 ? "duplicate_key" : "unsorted", at2);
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
    this.#numbers = numbers.map((number2) => new Uint8Array(number2));
  }
  /**
   * The ML-DSA key of the kind `kind` that FIPS 204 encodes as `key`; refused as `unsupported`
   * where `kind` is not one of ML-DSA's, and as `invalid` where `key` is not as long as a key of
   * it.
   */
  static mlDsa(kind, key) {
    const length = ML_DSA.find(([named4]) => named4 === kind)?.[1];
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
  static fromPem(text) {
    if (longerThan(text, MOST_TEXT_BYTES)) {
      throw new KeyError("too_large");
    }
    const [label, der] = unarmour(text) ?? notArmoured();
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
    const bits3 = this.bits();
    const [last = 0] = modulus.subarray(-1);
    const value = exponent.reduce((value2, byte) => value2 * 256 + byte, 0);
    return bits3 >= fewestBits && bits3 <= MOST_RSA_BITS && (last & 1) === 1 && value % 2 === 1 && value > 1 && value <= LARGEST_EXPONENT;
  }
  /** The numbers the key is, each a copy. */
  material() {
    const [first2 = new Uint8Array(), second = new Uint8Array()] = this.#numbers.map(
      (number2) => new Uint8Array(number2)
    );
    const curve = curveOf(this.#kind);
    if (this.#kind === "rsa") {
      return { kind: "rsa", modulus: first2, exponent: second };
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
    const mlDsa = ML_DSA.find(([named4]) => named4 === this.#kind);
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
    const [first2 = new Uint8Array(), second = new Uint8Array()] = this.#numbers;
    const curve = curveOf(this.#kind);
    if (isMlDsa(this.#kind)) {
      return void 0;
    }
    if (this.#kind === "rsa") {
      return `{"e":"${base64url(second)}","kty":"RSA","n":"${base64url(first2)}"}`;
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
  return ML_DSA.some(([named4]) => named4 === kind);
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
  const integer2 = value.integer();
  if (integer2 === void 0) {
    return value.text() === void 0 ? encoding() : unsupported();
  }
  return integer2.toNumber() ?? unsupported();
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
function civil(count3) {
  const shifted = count3 + EPOCH;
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
  const written5 = century || tag2 === GENERALIZED_TIME ? reader.element(tag2) : void 0;
  const text = lossy(written5 ?? new Uint8Array());
  if (!(century ? /^\d{12}Z$/ : /^\d{14}Z$/).test(text)) {
    return void 0;
  }
  const field2 = (at2, length = 2) => Number(text.slice(at2, at2 + length));
  const short = field2(0);
  const [year, rest] = century ? [short + (short >= 50 ? 1900 : 2e3), 2] : [field2(0, 4), 4];
  const [month, day, hour, minute, second] = [0, 2, 4, 6, 8].map((at2) => field2(rest + at2));
  if (day < 1 || day > daysIn(year, month) || hour > 23 || minute > 59 || second > 59) {
    return void 0;
  }
  return days(year, month, day) * 86400 + hour * 3600 + minute * 60 + second;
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
  const named4 = digestHashNamed(hash);
  if (named4 === void 0) {
    throw new TypeError(`no hash is named ${JSON.stringify(hash)}`);
  }
  return new Uint8Array(await crypto.subtle.digest(named4, bytes4));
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
    writtenOf = (named4) => [named4.#general, named4.#dns];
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
  constructor(asked2) {
    this.#asked = asked2;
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
    const count3 = Array.from(name3).length;
    if (count3 === 0 || count3 > MOST_COMMON_NAME || holdsControl(name3)) {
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
    const written5 = (second) => Number.isSafeInteger(second) && second >= FIRST_SECOND && second <= LAST_SECOND;
    if (!written5(notBefore) || !written5(notAfter) || notBefore > notAfter) {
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
    const named4 = IDENTIFIERS[algorithm];
    if (named4 === void 0 || !fits(algorithm, kind)) {
      throw new MadeError("algorithm");
    }
    const [content2, isNull] = named4;
    const identifier2 = write(SEQUENCE, oid(content2), ...isNull ? [write(NULL)] : []);
    const tbs = await this.#toBeSigned(identifier2, await publicOf2(key));
    if (tbs.length > MOST_CERTIFICATE_BYTES) {
      throw new X509Error("too_large");
    }
    const signature = new Uint8Array(await sign5(algorithm, key, tbs));
    const curve = curveOf(kind);
    const written5 = curve === void 0 ? signature : signatureToDer(curve, signature);
    if (written5 === void 0) {
      throw new CryptoError("refused", key.name());
    }
    const bits3 = write(BIT_STRING, Uint8Array.of(0), written5);
    return Certificate.read(write(SEQUENCE, tbs, identifier2, bits3));
  }
  /** The signed part of the certificate of `key`, under the algorithm `identifier` names. */
  async #toBeSigned(identifier2, key) {
    const asked2 = this.#asked;
    const spki = key.toSpki();
    const named4 = asked2.commonName ?? asked2.names.map((name3) => writtenOf(name3)[1]).find((name3) => name3 !== void 0 && name3.length <= MOST_COMMON_NAME);
    const subject = named4 === void 0 ? write(SEQUENCE) : write(
      SEQUENCE,
      write(
        SET,
        write(SEQUENCE, oid(COMMON_NAME), write(UTF8_STRING, utf8(named4)))
      )
    );
    const validity2 = write(SEQUENCE, moment2(asked2.notBefore), moment2(asked2.notAfter));
    const extensions = await this.#extensions(key, spki, named4 === void 0);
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
    const asked2 = this.#asked;
    const usage = key.kind() === "rsa" ? SIGNS_AND_ENCIPHERS : SIGNS;
    const written5 = [
      extension(BASIC_CONSTRAINTS, true, NO_AUTHORITY),
      extension(KEY_USAGE, true, usage)
    ];
    const purposes = [
      ["server", SERVER_AUTH],
      ["client", CLIENT_AUTH]
    ].filter(([purpose]) => asked2.purposes.includes(purpose)).map(([, named4]) => oid(named4));
    if (purposes.length > 0) {
      written5.push(extension(EXTENDED_KEY_USAGE, false, write(SEQUENCE, ...purposes)));
    }
    const names2 = asked2.names.map((name3) => writtenOf(name3)[0]);
    written5.push(extension(SUBJECT_ALT_NAME, unnamed, write(SEQUENCE, ...names2)));
    const identifier2 = (await digestBy("SHA-256", subjectKey(spki))).subarray(
      0,
      IDENTIFIER_BYTES
    );
    written5.push(extension(SUBJECT_KEY_IDENTIFIER, false, write(OCTET_STRING, identifier2)));
    return write(SEQUENCE, ...written5);
  }
};
function extension(named4, critical, value) {
  return write(SEQUENCE, oid(named4), ...critical ? [CRITICAL] : [], write(OCTET_STRING, value));
}
function subjectKey(spki) {
  const info = new Reader2(whole(spki, SEQUENCE));
  info.element(SEQUENCE);
  const element2 = info.rest();
  const length = new DataView(element2.buffer, element2.byteOffset, element2.byteLength).getUint8(1);
  const header3 = 2 + (length >> 7) * (length & 127);
  return element2.subarray(header3 + 1);
}
function moment2(seconds3) {
  const days2 = Math.floor(seconds3 / DAY);
  const within2 = seconds3 - days2 * DAY;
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
  const named4 = dotted(reader.element(OID)) ?? malformed();
  const signed4 = Object.hasOwn(SIGNED, named4) ? SIGNED[named4] : void 0;
  if (signed4 === void 0) {
    return "other";
  }
  const ecdsa = signed4.startsWith("ecdsa-");
  const nulls = ecdsa || signed4.startsWith("rsa-") ? reader.optional(NULL) : void 0;
  if ((nulls?.length ?? 0) > 0 || !reader.empty()) {
    return malformed();
  }
  if (ecdsa && nulls !== void 0 && reading === "strict") {
    throw new X509Error("null_parameters");
  }
  return signed4;
}
function serialOf(content2) {
  const [first2 = 0, second = 0] = content2;
  const negative = first2 >= 128;
  let magnitude;
  if (negative) {
    if (first2 === 255 && second >= 128) {
      return malformed();
    }
    const complement = content2.map((byte) => ~byte & 255);
    for (let at2 = complement.length - 1; at2 >= 0; at2 -= 1) {
      complement[at2] = Number(complement[at2]) + 1 & 255;
      if (complement[at2] !== 0) {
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
  constructor(der, attributes) {
    this.#der = der;
    this.#attributes = attributes;
  }
  /** The name whose `SEQUENCE` is `der`, and has the content `content`. */
  static read(der, content2) {
    const attributes = [];
    const names2 = new Reader2(content2);
    while (!names2.empty()) {
      const written5 = names2.element(SET);
      if (written5 === void 0 || written5.length === 0) {
        return void 0;
      }
      const set = new Reader2(written5);
      while (!set.empty()) {
        const reader = new Reader2(set.element(SEQUENCE));
        const oid2 = dotted(reader.element(OID));
        const value = reader.any();
        if (oid2 === void 0 || value === void 0 || !reader.empty()) {
          return void 0;
        }
        attributes.push(new Attribute(oid2, value.tag, value.content));
      }
    }
    return new _Name(der, attributes);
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
  constructor(authority2, longest) {
    this.#authority = authority2;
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
    partsOf = (certificate) => certificate.#parts;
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
    const signed4 = outer.any();
    const algorithm = outer.any();
    const signature = bits(outer.element(BIT_STRING));
    if (signed4?.tag !== SEQUENCE || algorithm?.tag !== SEQUENCE || signature === void 0 || !outer.empty()) {
      return malformed();
    }
    const tbs = new Reader2(signed4.content);
    const written5 = tbs.optional(explicit(0));
    let version = 1;
    if (written5 !== void 0) {
      version = same(written5, VERSION_32) ? 3 : malformed();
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
    const listed5 = tbs.optional(explicit(3));
    if (listed5 !== void 0 && version !== 3) {
      return malformed();
    }
    const extensions = listed5 === void 0 ? [] : extensionsOf(listed5);
    if (!tbs.empty()) {
      return malformed();
    }
    return new _Certificate(copy, {
      signed: signed4.encoded,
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
    const second = secondsOf(now) ?? Number.NaN;
    return this.#parts.notBefore <= second && second <= this.#parts.notAfter;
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
  constructor(roots, now, accepted2 = ACCEPTED, keysDates = true) {
    this.#roots = roots;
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
  async verify(verify4, chain) {
    const last = chain.at(-1);
    if (last === void 0) {
      throw new ChainError("empty");
    }
    if (chain.length > MOST_CHAIN) {
      throw new ChainError("too_long");
    }
    if (!chain.every((certificate) => certificate.understood())) {
      throw new ChainError("critical_extension");
    }
    const dated = chain.filter((_, at2) => this.#keysDates || at2 > 0);
    if (!dated.every((certificate) => certificate.holdsAt(this.#now))) {
      throw new ChainError("out_of_date");
    }
    await this.#linked(verify4, chain);
    await this.#rooted(verify4, last, chain.length === 1);
  }
  /**
   * That each certificate of `chain` after the first is an authority that signed the one before
   * it, checked from the key's own up, one at a time, so the error is the first link's that
   * breaks a rule.
   */
  async #linked(verify4, chain) {
    for (const [at2, upper2] of chain.entries()) {
      const lower2 = chain[at2 - 1];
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
      if (at2 - 1 > (constraints.longestPath() ?? Infinity)) {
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
    for (const root of this.#roots) {
      const itself = own && last.subject().is(root.subject()) && last.key().equals(root.key());
      if (last.issuer().is(root.subject()) && !itself) {
        try {
          await signedBy(last, root.key(), verify4, this.#accepted);
          return;
        } catch {
        }
      }
    }
    throw new ChainError("no_root");
  }
};
async function signedBy(certificate, key, verify4, accepted2) {
  const algorithm = certificate.signedWith(key);
  if (algorithm === void 0 || !accepted2.includes(algorithm)) {
    throw new ChainError("unaccepted_algorithm");
  }
  const { signed: signed4, signature } = partsOf(certificate);
  const curve = curveOf(key.kind());
  const fixed = curve === void 0 ? signature : signatureFromDer(curve, signature);
  let holds3 = false;
  try {
    holds3 = fixed !== void 0 && await verify4(algorithm, key, new Uint8Array(signed4), new Uint8Array(fixed));
  } catch {
  }
  if (!holds3) {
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
  const element2 = reader.any();
  const read5 = element2?.tag === SEQUENCE ? Name.read(element2.encoded, element2.content) : void 0;
  if (read5 === void 0) {
    return malformed();
  }
  if (read5.attributes().length > MOST_PARTS) {
    throw new X509Error("too_large");
  }
  return read5;
}
function extensionsOf(written5) {
  const list = new Reader2(whole(written5, SEQUENCE) ?? malformed());
  const read5 = [];
  while (!list.empty()) {
    if (read5.length === MOST_PARTS) {
      throw new X509Error("too_large");
    }
    const extension2 = extensionOf(list.element(SEQUENCE)) ?? malformed();
    if (read5.some((other) => other.oid() === extension2.oid())) {
      return malformed();
    }
    read5.push(extension2);
  }
  return read5.length === 0 ? malformed() : read5;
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
  let authority2 = false;
  if (flag !== void 0) {
    authority2 = boolean(flag) === true ? true : void 0;
  }
  const written5 = reader.optional(INTEGER2);
  const digits2 = unsigned(written5);
  if (authority2 === void 0 || written5 !== void 0 && (digits2 === void 0 || digits2.length > 4 || !authority2) || !reader.empty()) {
    return void 0;
  }
  const longest = digits2?.reduce((sum, byte) => sum * 256 + byte, 0);
  return new BasicConstraints(authority2, longest);
}
function purposesOf(value) {
  const reader = new Reader2(whole(value, SEQUENCE));
  const named4 = [];
  while (!reader.empty()) {
    const purpose = dotted(reader.element(OID));
    if (named4.length === MOST_PARTS || purpose === void 0) {
      return void 0;
    }
    named4.push(purpose);
  }
  return named4.length === 0 ? void 0 : named4;
}

// packages/ts/crypto/src/ed25519.ts
var WEAK = new RegExp(
  "^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$"
);
function ed25519Weak(point) {
  const last = ED25519_LENGTH - 1;
  const unsigned3 = Uint8Array.from(point, (byte, at2) => at2 === last ? byte & 127 : byte);
  return WEAK.test(hex(unsigned3));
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
  static fromPem(text) {
    return naming(text.name, () => {
      if (longerThan(text.expose(), MOST_TEXT_BYTES)) {
        throw new KeyError("too_large");
      }
      const [label, der] = unarmour(text.expose()) ?? notArmoured();
      if (label === PRIVATE_KEY) {
        return _PrivateKey.#pkcs8(der, text.name);
      }
      if (label === RSA_PRIVATE_KEY) {
        return _PrivateKey.#pkcs1(der, text.name);
      }
      return label === EC_PRIVATE_KEY ? _PrivateKey.#sec1(der, text.name) : notArmoured();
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
    const integers = numbers.map(integer);
    try {
      return _PrivateKey.#pkcs1(write(SEQUENCE, VERSION_0, ...integers), name3);
    } finally {
      for (const one2 of integers) {
        one2.fill(0);
      }
    }
  }
  /**
   * The key on `curve` whose private value is `secret` and whose public point is `point`, written
   * as RFC 5915 writes it, in PKCS#8. For {@link Jwk}.
   */
  static ec(curve, secret, point, name3) {
    const half2 = write(CONTEXT_1, write(BIT_STRING, Uint8Array.of(0), point));
    return wiping(
      write(OCTET_STRING, secret),
      (value) => wiping(
        write(SEQUENCE, EC_VERSION, value, half2),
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
  for (let number2 = 0; number2 < 6; number2++) {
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
  const named4 = key.optional(CONTEXT_0) ?? encoding();
  return curveOfOid(whole(named4, OID) ?? encoding());
}
function ecKey(der, curve) {
  const key = new Reader2(whole(der, SEQUENCE) ?? encoding());
  if ((key.version() ?? encoding()) !== 1) {
    encoding();
  }
  const secret = key.element(OCTET_STRING) ?? encoding();
  const named4 = key.optional(CONTEXT_0);
  if (named4 !== void 0 && curveOfOid(whole(named4, OID) ?? encoding()) !== curve) {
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
  constructor(bytes4 = BYTES, keys2 = KEYS) {
    [this.#bytes, this.#keys] = counts(bytes4, keys2);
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
  keys(keys2) {
    return new _Limits(this.#bytes, keys2);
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
  constructor([key, half2], [id, algorithm, usage] = []) {
    this.#id = id;
    this.#algorithm = algorithm;
    this.#usage = usage;
    this.#key = key;
    this.#private = half2;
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
    const written5 = this.public()?.toJwk();
    if (written5 === void 0) {
      return void 0;
    }
    const members = new Map(Object.entries(JSON.parse(written5)));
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
  constructor(keys2, skipped) {
    this.#keys = keys2;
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
    const listed5 = (jsonObject(bytes4) ?? refused("json"))["keys"];
    if (!Array.isArray(listed5)) {
      refused("json");
    }
    if (listed5.length > limits.mostKeys()) {
      refused("too_large");
    }
    const keys2 = [];
    const skipped = [];
    for (const member3 of listed5) {
      const one2 = member3 ?? {};
      try {
        keys2.push(fromMembers(one2, void 0));
      } catch {
        const id = one2["kid"];
        skipped.push(typeof id === "string" ? id : void 0);
      }
    }
    return new _JwkSet(keys2, skipped);
  }
  /** A set of `keys`, in their order, to be published with {@link JwkSet.toJson}. */
  static of(keys2) {
    return new _JwkSet([...keys2], []);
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
    const keys2 = this.#keys.flatMap((key) => key.toPublicJson() ?? []);
    return `{"keys":[${keys2.join(",")}]}`;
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
  const given = numbers.filter((number2) => number2 !== void 0);
  if (given.length !== numbers.length) {
    refused("unsupported");
  }
  return [public_, PrivateKey.rsaNumbers([modulus, exponent, secret, ...given], name3)];
}
function ec(members, name3) {
  const named4 = member(members, "crv") ?? refused("json");
  const curve = named4 === "P-256" || named4 === "P-384" ? named4 : refused("unsupported");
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
  const text = member(members, name3);
  return text === void 0 ? void 0 : fromBase64url(text) ?? refused("encoding");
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
  static read(algorithm, text) {
    return new _Key(
      keyOf(algorithm) === "shared" ? SharedKey.fromText(text) : PrivateKey.fromPem(text)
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
  constructor(signed4, header3, [payload, signature]) {
    this.#signed = signed4;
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
    const [head, body, written5] = parts2.map((part) => fromBase64url(part) ?? malformed2());
    const header3 = jsonObject(head) ?? malformed2();
    if (Object.hasOwn(header3, "kid") && typeof header3["kid"] !== "string") {
      malformed2();
    }
    const signed4 = token2.slice(0, token2.lastIndexOf("."));
    return new _Compact(signed4, header3, [body, written5]);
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
    const named4 = this.member("alg");
    const algorithm = named4 === void 0 ? void 0 : fromJws(named4);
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
  key(keys2, algorithm) {
    const id = this.keyId();
    let key;
    if (id === void 0) {
      key = keys2.only();
    } else {
      key = keys2.find(id);
      if (key === void 0 && keys2.skips(id)) {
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
    const listed5 = this.#header["x5c"];
    if (!Array.isArray(listed5) || listed5.length === 0 || listed5.length > MOST_CHAIN) {
      return malformed2();
    }
    return listed5.map((written5) => {
      const der = typeof written5 === "string" ? fromBase64(written5) : void 0;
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
  async verifyChained(verify4, algorithm, check3) {
    const chain = this.certificates();
    try {
      await check3.verify(verify4, chain);
    } catch (error) {
      throw new JwsError(error);
    }
    const [own] = chain;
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
    let holds3;
    try {
      holds3 = await verify4(algorithm, key, utf8(this.#signed), this.signature());
    } catch {
      throw new JwsError("unusable_key");
    }
    if (!holds3) {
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
    if (this.#members.some(([named4]) => named4 === name3)) {
      throw new RangeError("a claim is named once");
    }
    const claims = new _JwtClaims();
    claims.#members = [...this.#members, [name3, value]];
    return claims;
  }
};
inspectedAs(JwtClaims, "JwtClaims", (one2) => one2.toJSON());
function jwtHeader(algorithm, keyId) {
  if (keyId !== void 0 && typeof keyId !== "string") {
    throw new RangeError("a key is named by a string");
  }
  const alg = jwsNameOf(algorithm);
  if (alg === void 0) {
    throw new RangeError("JWS gives the algorithm no name");
  }
  return object([
    ["alg", alg],
    ["typ", "JWT"],
    ...keyId === void 0 ? [] : [["kid", keyId]]
  ]);
}
function object(members) {
  const written5 = members.map(
    ([name3, value]) => `${JSON.stringify(name3)}:${JSON.stringify(value)}`
  );
  return `{${written5.join(",")}}`;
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
    for (const written5 of framed(this.#framing, typeof part === "string" ? utf8(part) : part)) {
      this.#hash.update(written5);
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
  bucket(count3) {
    if (!Number.isInteger(count3) || count3 < 1 || count3 >= WORDS2) {
      throw new RangeError(`a count of buckets is from 1 to 4294967295, not ${count3}`);
    }
    const limit = WORDS2 - WORDS2 % count3;
    let digest = this.#bytes;
    for (; ; ) {
      const view = new DataView(digest.buffer, digest.byteOffset, DIGEST_LENGTH);
      for (let at2 = 0; at2 < DIGEST_LENGTH; at2 += 4) {
        const word = view.getUint32(at2);
        if (word < limit) {
          return word % count3;
        }
      }
      digest = sha256(digest);
    }
  }
};
var BUCKET_TAG = "lunarlight-crypto/bucket/1";
var ROLLOUT_TAG = "lunarlight-crypto/rollout/1";
function bucket(experiment, subject, count3) {
  return new Parts("big_endian", BUCKET_TAG).part(experiment).part(subject).digest().bucket(count3);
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
  const named4 = utf8(purpose);
  return cipher === "AES-256-GCM" ? named4 : joined([named4, Uint8Array.of(0), utf8(cipher)]);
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
  static fromBase64url(point, scalar3) {
    const bytes4 = fromBase64url(point) ?? refused2("encoding");
    PublicKey.ec("P-256", bytes4);
    const value = fromBase64url(scalar3.expose()) ?? refused2("encoding", scalar3.name);
    if (value.length !== curveLength("P-256")) {
      refused2("invalid", scalar3.name);
    }
    const key = PrivateKey.ec("P-256", value, bytes4, scalar3.name);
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
  constructor(text) {
    this.#text = text;
  }
  /**
   * The contact `text`: `mailto:` and a mailbox with an `@` that is neither first nor last, or
   * `https://` and a host, with no login, in at most {@link MOST_SUBJECT_BYTES} bytes. It throws
   * a {@link VapidError} of `subject` where it is not one.
   */
  static of(text) {
    const at2 = text.startsWith(MAILTO) ? text.indexOf("@", MAILTO.length) : 0;
    const addressed2 = at2 > MAILTO.length && at2 + 1 < text.length;
    const site = text.startsWith(HTTPS) && host(text.slice(HTTPS.length)) !== void 0;
    if (utf8(text).length <= MOST_SUBJECT_BYTES && UNENCODED.test(text) && (addressed2 || site)) {
      return new _Subject(text);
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
    const seconds3 = secondInDate(now);
    if (Number.isNaN(seconds3)) {
      throw new RangeError("a token is made at a time a clock reads, not at an invalid date");
    }
    return new _Claims(audience, seconds3 + Math.floor(lifetime), subject);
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

// packages/ts/ip/src/index.ts
var src_exports4 = {};
__export(src_exports4, {
  Address: () => Address,
  IpError: () => IpError,
  KEY_PREFIX_V6: () => KEY_PREFIX_V6,
  KINDS: () => KINDS3,
  MOST_ADDRESS_BYTES: () => MOST_ADDRESS_BYTES,
  MOST_RANGE_BYTES: () => MOST_RANGE_BYTES,
  Range: () => Range,
  SPECIAL: () => SPECIAL,
  says: () => says
});

// packages/ts/ip/src/error.ts
var KINDS3 = [
  ["empty", "the text is empty"],
  ["too_long", "the text is longer than any address or range is written in"],
  ["zone", "the address names a zone, which means nothing off this machine"],
  ["address", "the text is not an IPv4 or IPv6 address as one is written"],
  [
    "prefix",
    "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one"
  ],
  ["host_bits", "the range has a bit set past its prefix"]
];
var WORDS3 = Object.fromEntries(KINDS3);
function says(reason) {
  return WORDS3[reason];
}
var IpError = class extends Error {
  name = "IpError";
  /** The reason's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(says(kind));
    this.kind = kind;
  }
};

// packages/ts/ip/src/parser.ts
var Parser = class {
  at = 0;
  text;
  constructor(text) {
    this.text = text;
  }
  /** What `step` reads, or `undefined` with the place where it was. */
  atomically(step2) {
    const at2 = this.at;
    const read5 = step2();
    if (read5 === void 0) {
      this.at = at2;
    }
    return read5;
  }
  /**
   * The next character, read, or `undefined` at the end, past which the step that asked for it
   * goes back to where it was.
   */
  char() {
    const char = this.text[this.at];
    this.at += 1;
    return char;
  }
  /** Whether the next character is `char`, which is read where it is. */
  given(char) {
    return this.atomically(() => this.char() === char ? true : void 0) === true;
  }
  /** What `inner` reads, after `separator` where `index` is not the first. */
  separated(separator, index, inner) {
    return this.atomically(() => index > 0 && !this.given(separator) ? void 0 : inner());
  }
  /**
   * A number of at most `most` digits of `radix` no larger than `largest`, a zero before a digit
   * taken only where `zeros` is.
   */
  number(radix, most, largest, zeros) {
    return this.atomically(() => {
      const leading = this.text[this.at] === "0";
      let digits2 = 0;
      let value = 0;
      for (; ; ) {
        const digit2 = this.atomically(() => digitOf(this.char(), radix));
        if (digit2 === void 0) {
          break;
        }
        value = value * radix + digit2;
        digits2 += 1;
        if (digits2 > most) {
          return void 0;
        }
      }
      if (digits2 === 0 || !zeros && leading && digits2 > 1) {
        return void 0;
      }
      return value <= largest ? value : void 0;
    });
  }
  /** The four bytes of an IPv4 address in dotted decimal. */
  ipv4() {
    return this.atomically(() => {
      const bytes4 = [];
      for (let index = 0; index < 4; index += 1) {
        const part = this.separated(".", index, () => this.number(10, 3, 255, false));
        if (part === void 0) {
          return void 0;
        }
        bytes4.push(part);
      }
      return bytes4;
    });
  }
  /**
   * Up to `limit` groups parted by `:`, the last two of which may be an IPv4 address, and whether
   * the IPv4 address was read.
   */
  groups(limit) {
    const groups = [];
    for (let index = 0; index < limit; index += 1) {
      if (index < limit - 1) {
        const ipv4 = this.separated(":", index, () => this.ipv4());
        if (ipv4 !== void 0) {
          const [a = 0, b = 0, c = 0, d = 0] = ipv4;
          groups.push(a << 8 | b, c << 8 | d);
          return [groups, true];
        }
      }
      const group = this.separated(":", index, () => this.number(16, 4, 65535, true));
      if (group === void 0) {
        break;
      }
      groups.push(group);
    }
    return [groups, false];
  }
  /** The eight groups of an IPv6 address as RFC 4291 writes it. */
  ipv6() {
    return this.atomically(() => {
      const [head, ipv4] = this.groups(8);
      if (head.length === 8) {
        return head;
      }
      if (ipv4 || !this.given(":") || !this.given(":")) {
        return void 0;
      }
      const [tail] = this.groups(8 - (head.length + 1));
      return [...head, ...new Array(8 - head.length - tail.length).fill(0), ...tail];
    });
  }
};
function digitOf(char, radix) {
  if (char === void 0 || !/[0-9a-fA-F]/.test(char)) {
    return void 0;
  }
  const value = Number.parseInt(char, 16);
  return value < radix ? value : void 0;
}
function bytesOf(groups) {
  return Uint8Array.from(groups.flatMap((group) => [group >> 8, group & 255]));
}
function parseAddress(text) {
  const parser = new Parser(text);
  const ipv4 = parser.ipv4();
  const read5 = ipv4 === void 0 ? parser.ipv6() : void 0;
  if (parser.at !== text.length) {
    return void 0;
  }
  return ipv4 !== void 0 ? Uint8Array.from(ipv4) : read5 && bytesOf(read5);
}
function parseIpv6(text) {
  const parser = new Parser(text);
  const read5 = parser.ipv6();
  return parser.at === text.length && read5 !== void 0 ? bytesOf(read5) : void 0;
}

// packages/ts/ip/src/data.ts
var SPECIAL = 'iana-ipv4-special-registry 2026-12-08\niana-ipv6-special-registry 2025-10-09\n0.0.0.0/8 tffft "This network"\n0.0.0.0/32 tffft "This host on this network"\n10.0.0.0/8 tttff Private-Use\n100.64.0.0/10 tttff Shared Address Space\n127.0.0.0/8 fffft Loopback\n169.254.0.0/16 ttfft Link Local\n172.16.0.0/12 tttff Private-Use\n192.0.0.0/24 fffff IETF Protocol Assignments\n192.0.0.0/29 tttff IPv4 Service Continuity Prefix\n192.0.0.8/32 tffff IPv4 dummy address\n192.0.0.9/32 ttttf Port Control Protocol Anycast\n192.0.0.10/32 ttttf Traversal Using Relays around NAT Anycast\n192.0.0.170/32 fffft NAT64/DNS64 Discovery\n192.0.0.171/32 fffft NAT64/DNS64 Discovery\n192.0.2.0/24 fffff Documentation (TEST-NET-1)\n192.31.196.0/24 ttttf AS112-v4\n192.52.193.0/24 ttttf AMT\n192.88.99.0/24 ----- Deprecated (6to4 Relay Anycast)\n192.88.99.2/32 tttff 6a44-relay anycast address\n192.168.0.0/16 tttff Private-Use\n192.175.48.0/24 ttttf Direct Delegation AS112 Service\n198.18.0.0/15 tttff Benchmarking\n198.51.100.0/24 fffff Documentation (TEST-NET-2)\n203.0.113.0/24 fffff Documentation (TEST-NET-3)\n240.0.0.0/4 fffft Reserved\n255.255.255.255/32 ftfft Limited Broadcast\n::/128 tffft Unspecified Address\n::1/128 fffft Loopback Address\n::ffff:0.0.0.0/96 fffft IPv4-mapped Address\n64:ff9b::/96 ttttf IPv4-IPv6 Translat.\n64:ff9b:1::/48 tttff IPv4-IPv6 Translat.\n100::/64 tttff Discard-Only Address Block\n100:0:0:1::/64 tffff Dummy IPv6 Prefix\n2001::/23 fffff IETF Protocol Assignments\n2001::/32 ttt-f TEREDO\n2001:1::1/128 ttttf Port Control Protocol Anycast\n2001:1::2/128 ttttf Traversal Using Relays around NAT Anycast\n2001:1::3/128 ttttf DNS-SD Service Registration Protocol Anycast\n2001:2::/48 tttff Benchmarking\n2001:3::/32 ttttf AMT\n2001:4:112::/48 ttttf AS112-v6\n2001:10::/28 ----- Deprecated (previously ORCHID)\n2001:20::/28 ttttf ORCHIDv2\n2001:30::/28 ttttf Drone Remote ID Protocol Entity Tags (DETs) Prefix\n2001:db8::/32 fffff Documentation\n2002::/16 ttt-f 6to4\n2620:4f:8000::/48 ttttf Direct Delegation AS112 Service\n3fff::/20 fffff Documentation\n5f00::/16 tttff Segment Routing (SRv6) SIDs\nfc00::/7 tttff Unique-Local\nfe80::/10 ttfft Link-Local Unicast\n';

// packages/ts/ip/src/address.ts
var MOST_ADDRESS_BYTES = 45;
var Address = class _Address {
  #bytes;
  constructor(bytes4) {
    this.#bytes = bytes4;
  }
  /**
   * `text`, where it is an address as it is written.
   *
   * @throws {IpError} where it is empty, longer than {@link MOST_ADDRESS_BYTES} in UTF-8 (refused
   * before it is read), an IPv6 address with a zone, or not an address
   */
  static read(text) {
    if (text === "") {
      throw new IpError("empty");
    }
    if (longerThan(text, MOST_ADDRESS_BYTES)) {
      throw new IpError("too_long");
    }
    const zoned = cut(text, "%");
    if (zoned !== void 0) {
      throw new IpError(parseIpv6(zoned[0]) === void 0 ? "address" : "zone");
    }
    const bytes4 = parseAddress(text);
    if (bytes4 === void 0) {
      throw new IpError("address");
    }
    return new _Address(bytes4);
  }
  /**
   * The address of these 4 or 16 bytes, in the order a network sends them.
   *
   * @throws {IpError} where they are neither 4 nor 16
   */
  static ofBytes(bytes4) {
    if (bytes4.length !== 4 && bytes4.length !== 16) {
      throw new IpError("address");
    }
    return new _Address(Uint8Array.from(bytes4));
  }
  /** 4 or 6. */
  version() {
    return this.#bytes.length === 4 ? 4 : 6;
  }
  /** A copy of its 4 or 16 bytes, in the order a network sends them. */
  bytes() {
    return Uint8Array.from(this.#bytes);
  }
  /** Whether two addresses are the same, in the same family. */
  same(other) {
    const theirs = other.#bytes;
    return theirs.length === this.#bytes.length && this.#bytes.every((byte, at2) => byte === theirs[at2]);
  }
  /** The IPv4 address an IPv4-mapped one maps, and any other address as it is. */
  unmapped() {
    return this.#mapped() ? new _Address(this.#bytes.slice(12)) : this;
  }
  /**
   * The IPv4 address this IPv6 one carries, and its form, or `undefined`. The forms of a prefix
   * are asked before ISATAP, whose identifier may sit under any of them.
   */
  carried() {
    if (this.#bytes.length !== 16) {
      return void 0;
    }
    const s = this.#groups();
    const zeros = (from, to) => s.slice(from, to).every((group) => group === 0);
    const last = new _Address(this.#bytes.slice(12));
    const plain = (form, ipv4 = last) => ({
      form,
      ipv4,
      server: void 0
    });
    if (zeros(0, 5) && s[5] === 65535) {
      return plain("mapped");
    }
    if (zeros(0, 7) && Number(s[7]) <= 1) {
      return void 0;
    }
    if (zeros(0, 6)) {
      return plain("compatible");
    }
    if (zeros(0, 4) && s[4] === 65535 && s[5] === 0) {
      return plain("translated");
    }
    if (s[0] === 100 && s[1] === 65435 && zeros(2, 6)) {
      return plain("nat64");
    }
    if (s[0] === 8194) {
      return plain("6to4", new _Address(this.#bytes.slice(2, 6)));
    }
    if (s[0] === 8193 && s[1] === 0) {
      const client = new _Address(this.#bytes.slice(12).map((byte) => ~byte & 255));
      return { form: "teredo", ipv4: client, server: new _Address(this.#bytes.slice(4, 8)) };
    }
    if ((s[4] === 0 || s[4] === 512) && s[5] === 24318) {
      return plain("isatap");
    }
    return void 0;
  }
  /**
   * Every block of IANA's registries of special-purpose addresses that holds the address, the
   * widest first, of its own family alone: an IPv4-mapped address is in the IPv4-mapped block.
   */
  special() {
    return BLOCKS.filter(
      ({ range }) => range.first().version() === this.version() && range.contains(this)
    ).map(({ special }) => special);
  }
  /**
   * Whether the address is public: no registry of IANA's says it is not out on the internet, and,
   * where it carries an IPv4 address, that address is public too, as the Rust crate's `public`
   * answers. No IPv4-compatible address is public.
   *
   * A block of the special-purpose registries that holds it and says it is not globally reachable
   * refuses it, whatever a narrower block says. IPv4's multicast is not public, nor is IPv6
   * outside `2000::/3`, the one block addresses on the internet are handed out from, nor
   * `3ff0::/12` around the retired 6bone. An IPv6 address that carries an IPv4 one is judged by
   * that address, as a connection to it ends there; Teredo, which lies in `2001::/23`, and
   * IPv4-compatible, which lies outside `2000::/3` (RFC 4291 deprecates it and nothing routes
   * it), are judged as themselves, and ISATAP by both its prefix and the IPv4 address it carries.
   */
  public() {
    if (this.#bytes.length === 4) {
      return reachable(this) && !listed(MULTICAST_V4, this);
    }
    const carried3 = this.carried();
    if (carried3 === void 0 || carried3.form === "teredo" || carried3.form === "compatible" || carried3.form === "isatap") {
      return (carried3?.form !== "isatap" || carried3.ipv4.public()) && listed(GLOBAL_V6, this) && !listed(RETIRED_V6, this) && reachable(this);
    }
    return carried3.ipv4.public();
  }
  /** The address as RFC 5952 recommends it be written. */
  toString() {
    if (this.#bytes.length === 4) {
      return this.#bytes.join(".");
    }
    if (this.#mapped()) {
      return `::ffff:${this.unmapped().toString()}`;
    }
    const groups = this.#groups();
    const hex3 = groups.map((group) => group.toString(16));
    let [start, length, current] = [0, 0, 0];
    groups.forEach((group, at2) => {
      current = group === 0 ? current + 1 : 0;
      if (current > length) {
        [start, length] = [at2 - current + 1, current];
      }
    });
    if (length < 2) {
      return hex3.join(":");
    }
    return `${hex3.slice(0, start).join(":")}::${hex3.slice(start + length).join(":")}`;
  }
  /** Whether the address is IPv4-mapped: `::ffff:0:0/96`. An IPv4 address has no tenth byte. */
  #mapped() {
    return this.#bytes.slice(0, 10).every((byte) => byte === 0) && this.#bytes[10] === 255 && this.#bytes[11] === 255;
  }
  /** The eight groups of an IPv6 address. */
  #groups() {
    return Array.from(
      { length: 8 },
      (_, at2) => Number(this.#bytes[2 * at2]) << 8 | Number(this.#bytes[2 * at2 + 1])
    );
  }
};
var MULTICAST_V4 = "224.0.0.0/4";
var GLOBAL_V6 = "2000::/3";
var RETIRED_V6 = "3ff0::/12";
function reachable(address) {
  return address.special().every((block2) => block2.globallyReachable !== false);
}
function listed(range, address) {
  return Range.read(range).contains(address);
}
var MAPPED_BITS = 96;
var MOST_RANGE_BYTES = 49;
var KEY_PREFIX_V6 = 64;
function mask(length, prefix) {
  return Uint8Array.from({ length }, (_, at2) => {
    const left = Math.max(0, Math.min(8, prefix - at2 * 8));
    return 255 << 8 - left & 255;
  });
}
var Range = class _Range {
  #first;
  #prefix;
  constructor(first2, prefix) {
    this.#first = first2;
    this.#prefix = prefix;
  }
  /**
   * `text`, where it is a range: an address and a prefix after a slash, or an address alone, which
   * is the range of that one address.
   *
   * @throws {IpError} where it is empty, longer than {@link MOST_RANGE_BYTES} in UTF-8, its address
   * is none, its prefix is none of its address, or a bit past the prefix is set
   */
  static read(text) {
    if (longerThan(text, MOST_RANGE_BYTES)) {
      throw new IpError("too_long");
    }
    const slash = text.lastIndexOf("/");
    if (slash < 0) {
      const address2 = Address.read(text);
      return new _Range(address2, bits2(address2));
    }
    const address = Address.read(text.slice(0, slash));
    const written5 = text.slice(slash + 1);
    const prefix = Number(written5);
    if (!/^(?:0|[1-9]\d{0,2})$/.test(written5) || prefix > bits2(address)) {
      throw new IpError("prefix");
    }
    const range = new _Range(masked(address, prefix), prefix);
    if (!range.#first.same(address)) {
      throw new IpError("host_bits");
    }
    return range;
  }
  /**
   * The range of `prefix` bits that holds `address`: the address with every bit past the prefix
   * cleared.
   *
   * An IPv4-mapped address is the IPv4 host it maps, which {@link Range.contains} matches only by
   * an IPv4 range or one within `::ffff:0:0/96`, so no range of fewer than 96 bits holds it:
   * `::ffff:192.0.2.77` around 64 would be `::/64`, and a ban of it would ban everyone but the
   * client. Such a prefix is refused, and a caller that wants the client's neighbours asks around
   * the IPv4 address it maps.
   *
   * @throws {IpError} where `prefix` is no whole number from 0 to the address's bits, or is
   *   shorter than 96 for an IPv4-mapped address
   */
  static around(address, prefix) {
    const mapped = address.unmapped().version() !== address.version();
    if (!Number.isInteger(prefix) || prefix < 0 || prefix > bits2(address) || mapped && prefix < MAPPED_BITS) {
      throw new IpError("prefix");
    }
    return new _Range(masked(address, prefix), prefix);
  }
  /**
   * The range a client at `address` is counted by: an IPv4 address on its own, an IPv6 address by
   * the range of {@link KEY_PREFIX_V6} bits that holds it, and an IPv4-mapped address as the IPv4
   * host it maps. Its text is the same for every address of the client in every language.
   */
  static key(address) {
    const host2 = address.unmapped();
    return _Range.around(host2, host2.version() === 4 ? 32 : KEY_PREFIX_V6);
  }
  /** The first address of the range. */
  first() {
    return this.#first;
  }
  /**
   * The last address of the range: the first with every bit past the prefix set.
   *
   * An IPv6 range of fewer than 96 bits holds no IPv4-mapped address, as {@link Range.contains}
   * says, so one that ends with the IPv4-mapped block, from `::/80` to `::fffe:0:0/95`, ends at the
   * address before it, `::fffe:ffff:ffff`: the last it holds.
   */
  last() {
    const bytes4 = this.#first.bytes();
    const kept2 = mask(bytes4.length, this.#prefix);
    const last = Address.ofBytes(bytes4.map((byte, at2) => byte | ~Number(kept2[at2]) & 255));
    const mapped = last.unmapped().version() !== last.version();
    return mapped && this.#prefix < MAPPED_BITS ? Address.read("::fffe:ffff:ffff") : last;
  }
  /** How many leading bits every address of the range shares. */
  prefix() {
    return this.#prefix;
  }
  /**
   * Whether `address` is in the range. An IPv4-mapped address is matched as the IPv4 host it maps,
   * and a range within `::ffff:0:0/96` whose prefix reaches into the IPv4 part as the IPv4 range it
   * maps; every other address is in a range of its own family alone.
   */
  contains(address) {
    let [first2, prefix] = [this.#first, this.#prefix];
    if (first2.unmapped().version() !== first2.version()) {
      [first2, prefix] = [first2.unmapped(), prefix - MAPPED_BITS];
    }
    const ours = first2.bytes();
    const theirs = address.unmapped().bytes();
    const kept2 = mask(ours.length, prefix);
    return ours.length === theirs.length && ours.every(
      (byte, at2) => (byte & Number(kept2[at2])) === (Number(theirs[at2]) & Number(kept2[at2]))
    );
  }
  /** The first address, a slash and the prefix: `192.0.2.0/24`. */
  toString() {
    return `${this.#first.toString()}/${String(this.#prefix)}`;
  }
};
function masked(address, prefix) {
  const bytes4 = address.bytes();
  const kept2 = mask(bytes4.length, prefix);
  return Address.ofBytes(bytes4.map((byte, at2) => byte & Number(kept2[at2])));
}
function bits2(address) {
  return address.version() === 4 ? 32 : 128;
}
var FLAGS = /* @__PURE__ */ new Map([
  ["t", true],
  ["f", false]
]);
var BLOCKS = SPECIAL.split("\n").flatMap((line2) => {
  const fields2 = line2.split(" ");
  if (fields2.length < 3) {
    return [];
  }
  const [written5, flags] = fields2;
  const flag = (at2) => FLAGS.get(flags.charAt(at2));
  return [
    {
      range: Range.read(written5),
      special: {
        range: written5,
        name: fields2.slice(2).join(" "),
        source: flag(0),
        destination: flag(1),
        forwardable: flag(2),
        globallyReachable: flag(3),
        reservedByProtocol: flag(4)
      }
    }
  ];
});

// packages/ts/http/src/index.ts
var src_exports5 = {};
__export(src_exports5, {
  AuthorityError: () => AuthorityError,
  Authorization: () => Authorization,
  Base: () => Base,
  BaseError: () => BaseError,
  ByteRange: () => ByteRange,
  ByteRangeError: () => ByteRangeError,
  ByteRanges: () => ByteRanges,
  CallError: () => CallError,
  ContentRange: () => ContentRange,
  CookieError: () => CookieError,
  Credential: () => Credential,
  CredentialError: () => CredentialError,
  Cursor: () => Cursor,
  EARLIEST_TIMESTAMP: () => EARLIEST_TIMESTAMP,
  FORM_BYTES: () => FORM_BYTES,
  FORM_FIELDS: () => FORM_FIELDS,
  FORM_KEPT: () => FORM_KEPT,
  FORM_TYPE: () => FORM_TYPE,
  Form: () => Form,
  FormError: () => FormError,
  FormLimits: () => FormLimits,
  HANDED: () => HANDED,
  HOP_BY_HOP: () => HOP_BY_HOP,
  HTML_TYPE: () => HTML_TYPE,
  HeaderError: () => HeaderError,
  HostName: () => HostName,
  HostNameError: () => HostNameError,
  HttpError: () => HttpError,
  IDEMPOTENCY_HEADER: () => IDEMPOTENCY_HEADER,
  IdempotencyKey: () => IdempotencyKey,
  IdempotencyKeyError: () => IdempotencyKeyError,
  JAR_PER_KEY: () => JAR_PER_KEY,
  JAR_TOTAL: () => JAR_TOTAL,
  JSON_TYPE: () => JSON_TYPE,
  Jar: () => Jar,
  JarError: () => JarError,
  LATEST_TIMESTAMP: () => LATEST_TIMESTAMP,
  LED: () => LED,
  Link: () => Link,
  LinkError: () => LinkError,
  Listening: () => Listening,
  MOST_BYTES: () => MOST_BYTES2,
  MOST_COOKIE_BYTES: () => MOST_COOKIE_BYTES,
  MOST_COOKIE_HEADER_BYTES: () => MOST_COOKIE_HEADER_BYTES,
  MOST_KEY_BYTES: () => MOST_KEY_BYTES2,
  MOST_LABEL_BYTES: () => MOST_LABEL_BYTES,
  MOST_MAX_AGE: () => MOST_MAX_AGE,
  MOST_RANGES: () => MOST_RANGES,
  MOST_RESPONSE: () => MOST_RESPONSE,
  MOST_SAID: () => MOST_SAID,
  MediaType: () => MediaType,
  NextPageError: () => NextPageError,
  NotHere: () => NotHere,
  OCTET_STREAM_TYPE: () => OCTET_STREAM_TYPE,
  PROBLEM_TYPE: () => PROBLEM_TYPE,
  Part: () => Part,
  PartError: () => PartError,
  PercentError: () => PercentError,
  Polled: () => Polled,
  ReadBack: () => ReadBack,
  SIGNED_OUT: () => SIGNED_OUT,
  SPECIAL_USE: () => SPECIAL_USE,
  Session: () => Session,
  SessionError: () => SessionError,
  SetCookie: () => SetCookie,
  Stamped: () => Stamped,
  StructuredError: () => StructuredError,
  TEXT_TYPE: () => TEXT_TYPE,
  Target: () => Target,
  TargetError: () => TargetError,
  UNANSWERED: () => UNANSWERED,
  UNRESERVED: () => UNRESERVED,
  Validators: () => Validators,
  WrittenLink: () => WrittenLink,
  XML_TYPE: () => XML_TYPE,
  announcedLengthOf: () => announcedLengthOf,
  connected: () => connected,
  cookieHeader: () => cookieHeader,
  cookiesOf: () => cookiesOf,
  cookiesSetBy: () => cookiesSetBy,
  customary: () => customary,
  dictionary: () => dictionary,
  endToEnd: () => endToEnd,
  exposedBody: () => exposedBody,
  formFields: () => formFields,
  forwardedClient: () => forwardedClient,
  graphqlEndpoint: () => graphqlEndpoint,
  hasLogin: () => hasLogin,
  header: () => header2,
  headerIn: () => headerIn,
  headerOf: () => headerOf,
  headerValues: () => headerValues,
  hostAndPort: () => hostAndPort,
  httpDate: () => httpDate,
  httpRequest: () => httpRequest,
  idempotent: () => idempotent,
  isSegmentValue: () => isSegmentValue,
  isToken: () => isToken,
  jsonBodyOf: () => jsonBodyOf,
  led: () => led,
  linksAsWrittenOf: () => linksAsWrittenOf,
  linksLenientOf: () => linksLenientOf,
  linksOf: () => linksOf,
  mailDate: () => mailDate,
  malformed: () => malformed3,
  mediaTypeOf: () => mediaTypeOf,
  nextPageAsWrittenOf: () => nextPageAsWrittenOf,
  nextPageOf: () => nextPageOf,
  numeric: () => numeric,
  originOf: () => originOf,
  passes: () => passes,
  percentDecode: () => percentDecode,
  percentDecodeText: () => percentDecodeText,
  percentEncode: () => percentEncode,
  percentForm: () => percentForm,
  rangeAnswer: () => rangeAnswer,
  rangeReceived: () => rangeReceived,
  rateLimitRemainingOf: () => rateLimitRemainingOf,
  rateLimitWait: () => rateLimitWait,
  rateLimited: () => rateLimited,
  refusalOf: () => refusalOf,
  refusedBeforeSending: () => refusedBeforeSending,
  repeats: () => repeats,
  replacing: () => replacing,
  resolve: () => resolve,
  retryAfter: () => retryAfter,
  retryAfterOf: () => retryAfterOf,
  run: () => run,
  specialUse: () => specialUse,
  split: () => split,
  succeeded: () => succeeded,
  timestamp: () => timestamp,
  tooLongClause: () => tooLongClause,
  unansweredSays: () => unansweredSays,
  unsendable: () => unsendable,
  unsent: () => unsent,
  unwritable: () => unwritable,
  uuidBytes: () => uuidBytes,
  uuidText: () => uuidText,
  withHeader: () => withHeader,
  withHeaders: () => withHeaders,
  withJson: () => withJson,
  withoutLogin: () => withoutLogin
});

// packages/ts/http/src/field.ts
var TOKEN = /[!#$%&'*+\-.^_`|~0-9A-Za-z]+/y;
function tokenAt(text, at2) {
  TOKEN.lastIndex = at2;
  const found = TOKEN.exec(text)?.[0];
  return found === void 0 ? void 0 : [found, at2 + found.length];
}
function isToken(text) {
  return tokenAt(text, 0)?.[1] === text.length;
}
function unwrittenAt(value) {
  return /(?:^ )|[^ -~]|(?: $)/.exec(value)?.index;
}
function quotedAt(text, at2) {
  let end2 = at2;
  for (; ; ) {
    const character = text[end2];
    if (character === void 0) {
      return void 0;
    }
    if (character === '"') {
      break;
    }
    end2 += character === "\\" ? 2 : 1;
  }
  const value = text.slice(at2, end2).replace(/\\(.)/gsu, "$1");
  return /[^\P{Cc}\t]/u.test(value) ? void 0 : [value, end2 + 1];
}
function parameterIn(parameters, name3) {
  const wanted = lower(name3);
  return parameters.find(([held3]) => held3 === wanted)?.[1];
}

// packages/ts/http/src/authorization.ts
function parametersAt(text, from) {
  const parameters = [];
  let at2 = skip(text, from, BETWEEN);
  while (at2 < text.length) {
    const name3 = tokenAt(text, at2);
    const equals = name3 === void 0 ? at2 : skip(text, name3[1], SPACE2);
    if (name3 === void 0 || text[equals] !== "=") {
      return void 0;
    }
    const start = skip(text, equals + 1, SPACE2);
    const said = text[start] === '"' ? quotedAt(text, start + 1) : tokenAt(text, start);
    const named4 = lower(name3[0]);
    if (said === void 0 || parameters.some(([held3]) => held3 === named4) || parameters.length === Authorization.MOST_PARAMETERS) {
      return void 0;
    }
    parameters.push([named4, Secret.of(said[0])]);
    const after2 = skip(text, said[1], SPACE2);
    if (after2 < text.length && text[after2] !== ",") {
      return void 0;
    }
    at2 = skip(text, after2, BETWEEN);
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
    const text = trimmed(value, " 	");
    const scheme2 = tokenAt(text, 0);
    if (scheme2 === void 0) {
      return void 0;
    }
    let at2 = scheme2[1];
    if (at2 === text.length) {
      return new _Authorization(scheme2[0], void 0, []);
    }
    if (text[at2] !== " " && text[at2] !== "	") {
      return void 0;
    }
    at2 = skip(text, at2, SPACE2);
    const rest = text.slice(at2);
    if (/^[A-Za-z0-9\-._~+/]+=*$/.test(rest)) {
      return new _Authorization(scheme2[0], Secret.of(rest), []);
    }
    const parameters = parametersAt(text, at2);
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
    const decoded4 = token2 === void 0 ? void 0 : fromBase64(token2);
    const text = decoded4 === void 0 ? void 0 : textOf(decoded4);
    const pair = text === void 0 ? void 0 : cut(text, ":");
    return pair === void 0 ? void 0 : [Secret.of(pair[0]), Secret.of(pair[1])];
  }
};
function controlled(text) {
  for (const character of text) {
    const point = Number(character.codePointAt(0));
    if (point < 32 || point === 127) {
      return true;
    }
  }
  return false;
}
var SPACE2 = /* @__PURE__ */ new Set([" ", "	"]);
var BETWEEN = /* @__PURE__ */ new Set([" ", "	", ","]);
function skip(text, at2, these) {
  let end2 = at2;
  while (these.has(text.charAt(end2))) {
    end2++;
  }
  return end2;
}

// packages/ts/http/src/reference.ts
function split(text) {
  const at2 = text.search(/[:/?#]/);
  const schemed = at2 > 0 && text[at2] === ":";
  const scheme2 = schemed ? text.slice(0, at2) : void 0;
  let rest = schemed ? text.slice(at2 + 1) : text;
  let authority2;
  if (rest.startsWith("//")) {
    const after2 = rest.slice(2);
    const end2 = after2.search(/[/?#]/);
    authority2 = end2 < 0 ? after2 : after2.slice(0, end2);
    rest = end2 < 0 ? "" : after2.slice(end2);
  }
  const [before, fragment] = parted(rest, "#");
  const [path2, query] = parted(before, "?");
  return { scheme: scheme2, authority: authority2, path: path2, query, fragment };
}
function resolve(base, reference2) {
  const of = split(base);
  if (of.scheme === void 0) {
    return void 0;
  }
  const to = split(reference2);
  let { authority: authority2, query } = to;
  let path2;
  if (to.scheme !== void 0 || to.authority !== void 0) {
    path2 = withoutDots(to.path);
  } else if (to.path === "") {
    ({ authority: authority2, path: path2 } = of);
    query = to.query ?? of.query;
  } else {
    authority2 = of.authority;
    path2 = withoutDots(to.path.startsWith("/") ? to.path : merged(of, to.path));
  }
  return `${to.scheme ?? of.scheme}:` + (authority2 === void 0 ? "" : `//${authority2}`) + path2 + (query === void 0 ? "" : `?${query}`) + (to.fragment === void 0 ? "" : `#${to.fragment}`);
}
function parted(text, mark) {
  const at2 = text.indexOf(mark);
  return at2 < 0 ? [text, void 0] : [text.slice(0, at2), text.slice(at2 + 1)];
}
function merged(base, path2) {
  if (base.authority !== void 0 && base.path === "") {
    return `/${path2}`;
  }
  return base.path.slice(0, base.path.lastIndexOf("/") + 1) + path2;
}
function withoutDots(path2) {
  let input = path2;
  let output = "";
  while (input !== "") {
    if (input.startsWith("../")) {
      input = input.slice(3);
    } else if (input.startsWith("./") || input.startsWith("/./")) {
      input = input.slice(2);
    } else if (input === "/.") {
      input = "/";
    } else if (input.startsWith("/../") || input === "/..") {
      input = input === "/.." ? "/" : input.slice(3);
      output = output.slice(0, Math.max(output.lastIndexOf("/"), 0));
    } else if (input === "." || input === "..") {
      input = "";
    } else {
      const end2 = input.indexOf("/", 1);
      const cut2 = end2 === -1 ? input.length : end2;
      output += input.slice(0, cut2);
      input = input.slice(cut2);
    }
  }
  return output;
}

// packages/ts/http/src/base.ts
var SAYS7 = {
  character: "holds a character a URL writes encoded",
  scheme: "is neither https nor http",
  plain: "is plain http to a host it may not be sent to",
  login: "has a login in it",
  host: "has no host that every reader finds, or a port that is not a number up to 65535",
  query: "has a query",
  fragment: "has a fragment"
};
var LOOPBACK = /* @__PURE__ */ new Set(["localhost", "127.0.0.1", "[::1]"]);
var READ_AS_WRITTEN = /^[\x21-\x5b\x5d-\x7e]*$/;
var READ_OTHERWISE = /[%<>[\]^|]/;
var ADDRESS = /^\[[\da-fA-F:.]+\]/;
var OWN_PORTS = /* @__PURE__ */ new Map([
  ["https", 443],
  ["http", 80]
]);
var BaseError = class extends Error {
  name = "BaseError";
  /** The fault's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(`the URL ${SAYS7[kind]}`);
    this.kind = kind;
  }
};
var Base = class _Base {
  #text;
  constructor(text) {
    this.#text = text;
  }
  /**
   * `text` as a base: a root other URLs are below, with no query.
   *
   * @throws {BaseError} where it is no base, as its fault says
   */
  static new(text, plain = "refused") {
    return _Base.#read(text, plain, false);
  }
  /**
   * `text` as an endpoint: a URL that is itself asked, which may have a query, kept as
   * parameters are added to it.
   *
   * @throws {BaseError} where it is no endpoint: as {@link Base.new} refuses, but for a query
   */
  static endpoint(text, plain = "refused") {
    return _Base.#read(text, plain, true);
  }
  static #read(text, plain, query) {
    if (!/^[\x21-\x7e]*$/.test(text)) {
      throw new BaseError("character");
    }
    const parts2 = split(text);
    if (parts2.authority === void 0 || parts2.scheme !== "https" && parts2.scheme !== "http") {
      throw new BaseError("scheme");
    }
    if (hasLogin(text)) {
      throw new BaseError("login");
    }
    const found = agreed(text);
    if (found === void 0) {
      throw new BaseError("host");
    }
    if (parts2.fragment !== void 0) {
      throw new BaseError("fragment");
    }
    if (parts2.query !== void 0 && !query) {
      throw new BaseError("query");
    }
    const reached = parts2.scheme === "https" || plain === "allowed" || plain === "loopback" && LOOPBACK.has(lower(found[1]));
    if (!reached) {
      throw new BaseError("plain");
    }
    return new _Base(text);
  }
  /** The URL, as it was written. */
  asStr() {
    return this.#text;
  }
  /** The URL, as it was written: {@link Base.asStr}. */
  toString() {
    return this.#text;
  }
  /** Whether it is plain `http`. */
  isPlain() {
    return this.#text.startsWith("http:");
  }
  /** Its path, as it was written: empty where it has none. */
  path() {
    return split(this.#text).path;
  }
  /** Its query, as it was written, where it has one. */
  query() {
    return split(this.#text).query;
  }
  /** Whether it is an origin alone: a path of at most `/`, and no query. */
  isOrigin() {
    return ["", "/"].includes(this.path()) && this.query() === void 0;
  }
  /** Its origin, in the form origins are compared in, as {@link originOf} writes it. */
  origin() {
    return String(originOf(this.#text));
  }
  /**
   * Whether `url` is below it, where its credential may go: of the same origin, with no login,
   * with a path that is its path, its `/` at the end left out, and then a `/` and more.
   *
   * A URL with a login in it is below no base, as no base has one: a client sends the login on
   * as a credential of its own, beside the base's.
   *
   * The path is compared as it is written, so it is below only where a client sends that path:
   * one with a `\`, which a client reads as a `/`, a character that is not printable ASCII,
   * among them the tab and the newline a client drops, or a dot segment, which a client
   * resolves, is below no base. `/api/v4/../../admin` begins with `/api/v4/` and is sent as
   * `/admin`.
   */
  holds(url) {
    const root = trimmedEnd(this.path(), "/");
    const { path: path2 } = split(url);
    return originOf(url) === this.origin() && !hasLogin(url) && sentAsWritten(path2) && path2.startsWith(root) && path2[root.length] === "/";
  }
};
function hasLogin(url) {
  return split(url).authority?.includes("@") === true || webAuthority(url)?.includes("@") === true;
}
function withoutLogin(url) {
  if (!hasLogin(url)) {
    return url;
  }
  const { scheme: scheme2, authority: authority2 } = split(url);
  if (authority2 === void 0 || !/^[!-[\]-~]*$/.test(authority2)) {
    return void 0;
  }
  const at2 = authority2.lastIndexOf("@");
  const opening = (scheme2 === void 0 ? 0 : scheme2.length + 1) + 2;
  const without = url.slice(0, opening) + authority2.slice(at2 + 1) + url.slice(opening + authority2.length);
  return hasLogin(without) ? void 0 : without;
}
var SPECIAL2 = /* @__PURE__ */ new Set(["http", "https", "ws", "wss", "ftp"]);
var C0_AND_SPACE = String.fromCharCode(...Array.from({ length: 33 }, (_, unit) => unit));
function webAuthority(url) {
  const text = trimmed(url, C0_AND_SPACE).replace(/[\t\n\r]/g, "");
  const scheme2 = /^([A-Za-z][A-Za-z0-9+.-]*):/.exec(text)?.[1];
  const rest = scheme2 === void 0 ? text : text.slice(scheme2.length + 1);
  const special = scheme2 === void 0 || SPECIAL2.has(lower(scheme2));
  let after2;
  if (special) {
    after2 = rest.replace(/^[/\\]+/, "");
    if (scheme2 === void 0 && rest.length - after2.length < 2) {
      return void 0;
    }
  } else if (rest.startsWith("//")) {
    after2 = rest.slice(2);
  } else {
    return void 0;
  }
  const end2 = after2.search(special ? /[/\\?#]/ : /[/?#]/);
  return end2 < 0 ? after2 : after2.slice(0, end2);
}
function originOf(url) {
  const found = agreed(url);
  if (found === void 0) {
    return void 0;
  }
  const [scheme2, host2, port] = found;
  const shownPort = port === void 0 || port === OWN_PORTS.get(scheme2) ? "" : `:${port}`;
  return `${scheme2}://${lower(host2)}${shownPort}`;
}
function graphqlEndpoint(base, version) {
  const [written5] = base.split(/[?#]/u);
  const { path: path2 } = split(written5);
  const before = written5.slice(0, written5.length - path2.length);
  const kept2 = trimmedEnd(path2, "/");
  const rest = kept2.endsWith(version) ? kept2.slice(0, kept2.length - version.length) : void 0;
  const root = rest?.endsWith("/") === true ? rest.slice(0, -1) : kept2;
  return `${before}${root}/graphql`;
}
function led(url, name3) {
  const origin = originOf(url);
  return origin !== void 0 && url.startsWith(origin) ? SecretText.of(origin).andSecret(Secret.named(name3, url.slice(origin.length))) : SecretText.of(Secret.named(name3, url));
}
var LED = "a URL the service led to";
function agreed(url) {
  const { scheme: written5, authority: authority2 } = split(url);
  if (written5 === void 0 || authority2 === void 0) {
    return void 0;
  }
  const scheme2 = lower(written5);
  if (!OWN_PORTS.has(scheme2) || !READ_AS_WRITTEN.test(authority2)) {
    return void 0;
  }
  const found = authorityOf(authority2.slice(authority2.lastIndexOf("@") + 1));
  if (typeof found === "string") {
    return void 0;
  }
  const [host2, port] = found;
  const alike = host2.startsWith("[") ? ADDRESS.test(host2) : !READ_OTHERWISE.test(host2);
  return alike ? [scheme2, host2, port] : void 0;
}
function sentAsWritten(path2) {
  return READ_AS_WRITTEN.test(path2) && !path2.split("/").some((segment) => {
    const dots = lower(segment).replaceAll("%2e", ".");
    return dots === "." || dots === "..";
  });
}
var AUTHORITY_SAYS = {
  host: "has no host that can be read",
  port: "has a port that is not a number up to 65535"
};
var AuthorityError = class extends Error {
  name = "AuthorityError";
  /** The fault's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(`the authority ${AUTHORITY_SAYS[kind]}`);
    this.kind = kind;
  }
};
function hostAndPort(authority2) {
  const found = authorityOf(authority2);
  if (typeof found === "string") {
    throw new AuthorityError(found);
  }
  return found;
}
function authorityOf(authority2) {
  const parts2 = authority2.startsWith("[") ? bracketed(authority2) : named(authority2);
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
  const number2 = Number(port);
  return /^\d+$/.test(port) && number2 <= 65535 ? [host2, number2] : "port";
}
function bracketed(authority2) {
  const end2 = authority2.indexOf("]");
  if (end2 === -1) {
    return "host";
  }
  const after2 = authority2.slice(end2 + 1);
  if (after2 !== "" && !after2.startsWith(":")) {
    return "port";
  }
  return [authority2.slice(0, end2 + 1), after2 === "" ? void 0 : after2.slice(1)];
}
function named(authority2) {
  const at2 = authority2.indexOf(":");
  return at2 < 0 ? [authority2, void 0] : [authority2.slice(0, at2), authority2.slice(at2 + 1)];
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
  constructor(kind, at2, secret) {
    super(kind, SAYS8[kind], at2);
    this.secretName = secret;
    if (secret !== void 0) {
      this.message = `${this.message}, in the secret ${secret}`;
    }
  }
};
function unwritable(name3, value) {
  return faultOf(name3, value, /(?:^[ \t])|[^\t\x20-\x7e]|(?:[ \t]$)/);
}
function malformed3(name3, value) {
  return faultOf(name3, value, /(?:^[ \t])|[\0-\x08\x0a-\x1f\x7f]|(?:[ \t]$)/);
}
function faultOf(name3, value, refused5) {
  const named4 = name3 === "" ? 0 : /[^!#$%&'*+\-.^_`|~0-9A-Za-z]/.exec(name3)?.index;
  if (named4 !== void 0) {
    return new HeaderError("name", named4);
  }
  const at2 = refused5.exec(value)?.index;
  return at2 === void 0 ? void 0 : new HeaderError("value", utf8(value.slice(0, at2)).length);
}
function unsendable(request) {
  for (const [name3, value] of request.headers) {
    const fault2 = unwritableText(name3, value);
    if (fault2 !== void 0) {
      return fault2;
    }
  }
  return void 0;
}
function unwritableText(name3, value) {
  const fault2 = unwritable(name3, value.expose());
  if (fault2?.kind !== "value") {
    return fault2;
  }
  return new HeaderError("value", fault2.at, secretAt(value, fault2.at));
}
function secretAt(value, at2) {
  let end2 = 0;
  const holding = value.segments.find((segment) => {
    end2 += utf8(typeof segment === "string" ? segment : segment.expose()).length;
    return at2 < end2;
  });
  return typeof holding === "object" ? holding.name : void 0;
}

// packages/ts/http/src/flow.ts
var MOST_RESPONSE = 32 << 20;
function headerIn(request, name3) {
  const wanted = lower(name3);
  return request.headers.find(([held3]) => lower(held3) === wanted)?.[1];
}
function withHeader(request, name3, value) {
  refuse(name3, value);
  return { ...request, headers: [...request.headers, [name3, value]] };
}
function withHeaders(request, headers) {
  let given = request;
  for (const [name3, value] of headers) {
    given = withHeader(given, name3, value);
  }
  return given;
}
function httpRequest({
  method,
  url,
  headers = [],
  body,
  mostBytes = MOST_RESPONSE
}) {
  return withHeaders({ method, url, headers: [], body, mostBytes }, headers);
}
function replacing(request, name3, value) {
  refuse(name3, value);
  const wanted = lower(name3);
  const kept2 = request.headers.filter(([held3]) => lower(held3) !== wanted);
  return { ...request, headers: [...kept2, [name3, value]] };
}
function exposedBody(request) {
  const { body } = request;
  return body instanceof Secret ? body.expose() : body;
}
function repeats(request) {
  return request.method === "GET" || request.method === "HEAD" || request.repeatable === true;
}
async function run(flow, send, sending) {
  let request = flow.start();
  for (; ; ) {
    const fault2 = unsendable(request);
    if (fault2 !== void 0) {
      throw fault2;
    }
    sending?.signal?.throwIfAborted();
    const step2 = flow.answer(await send(request, sending));
    if (step2.act === "done") {
      return step2.found;
    }
    request = step2.request;
  }
}
function refuse(name3, value) {
  const fault2 = unwritableText(name3, value);
  if (fault2 !== void 0) {
    throw fault2;
  }
}

// packages/ts/http/src/media.ts
var JSON_TYPE = "application/json";
var PROBLEM_TYPE = "application/problem+json";
var FORM_TYPE = "application/x-www-form-urlencoded";
var OCTET_STREAM_TYPE = "application/octet-stream";
var XML_TYPE = "application/xml";
var TEXT_TYPE = "text/plain";
var HTML_TYPE = "text/html";
var MediaType = class _MediaType {
  /** The most bytes of a media type that are read, its parameters among them. */
  static MOST_BYTES = 1024;
  /** The most bytes of a type or a subtype (RFC 6838, section 4.2). */
  static MOST_NAME_BYTES = 127;
  /** The most parameters read on one media type. */
  static MOST_PARAMETERS = 16;
  #type;
  #subtype;
  #parameters;
  constructor(type, subtype, parameters) {
    this.#type = type;
    this.#subtype = subtype;
    this.#parameters = parameters;
  }
  /**
   * `text` read as a media type, as a `Content-Type` writes one, with space around it read past;
   * nothing where it is not one: longer than {@link MediaType.MOST_BYTES}, a type or a subtype
   * longer than {@link MediaType.MOST_NAME_BYTES}, more than {@link MediaType.MOST_PARAMETERS}
   * parameters, or not wholly in the grammar. An empty parameter, as a `;` at the end writes one,
   * is read past.
   */
  static parse(text) {
    return _MediaType.read(text, "strict");
  }
  /**
   * `text` read as a media type as `reading` says, strictly as {@link MediaType.parse} reads it
   * or leniently, within the same bounds; nothing where it is not one.
   */
  static read(text, reading) {
    const lenient2 = reading === "lenient";
    if (longerThan(text, _MediaType.MOST_BYTES)) {
      return void 0;
    }
    let at2 = space(text, 0);
    const type = name2(text, at2);
    if (type === void 0 || text[type[1]] !== "/") {
      return void 0;
    }
    const subtype = name2(text, type[1] + 1);
    if (subtype === void 0) {
      return void 0;
    }
    at2 = subtype[1];
    const parameters = [];
    for (; ; ) {
      at2 = space(text, at2);
      if (at2 === text.length) {
        return new _MediaType(type[0], subtype[0], parameters);
      }
      if (text[at2] !== ";") {
        return void 0;
      }
      at2 = space(text, at2 + 1);
      if (at2 === text.length || text[at2] === ";") {
        continue;
      }
      if (parameters.length === _MediaType.MOST_PARAMETERS) {
        return void 0;
      }
      const end2 = parameterAt(text, at2, lenient2, parameters);
      if (end2 === void 0) {
        return void 0;
      }
      at2 = end2;
    }
  }
  /** What the media type is beneath its parameters, its base value: type and subtype, in lower case. */
  essence() {
    return `${this.#type}/${this.#subtype}`;
  }
  /** The type, such as `application` or `text`. */
  type() {
    return this.#type;
  }
  /** The subtype, such as `vnd.api+json`. */
  subtype() {
    return this.#subtype;
  }
  /** What follows the subtype's last `+`, such as `json` or `xml`; nothing where nothing does. */
  suffix() {
    const plus = this.#subtype.lastIndexOf("+");
    const suffix = plus < 0 ? "" : this.#subtype.slice(plus + 1);
    return suffix === "" ? void 0 : suffix;
  }
  /** Whether the body is JSON: `application/json`, or any type with the `+json` suffix. */
  isJson() {
    return this.essence() === JSON_TYPE || this.suffix() === "json";
  }
  /** Whether the body is XML: `application/xml` or `text/xml`, or any type with the `+xml` suffix. */
  isXml() {
    return [XML_TYPE, "text/xml"].includes(this.essence()) || this.suffix() === "xml";
  }
  /** The value of the parameter `name`, whatever its case, as the first that names it writes it. */
  parameter(name3) {
    return parameterIn(this.#parameters, name3);
  }
  /**
   * Every parameter, in the order written, each name in lower case: a frozen copy, so that what a
   * caller does with it changes nothing the media type writes.
   */
  parameters() {
    return Object.freeze(
      this.#parameters.map(([name3, value]) => Object.freeze([name3, value]))
    );
  }
  /** The media type as a `Content-Type` writes it, each value quoted where it is no token. */
  written() {
    return this.#parameters.reduce(
      (written5, [name3, value]) => `${written5}; ${name3}=${parameterValue(value)}`,
      this.essence()
    );
  }
};
function parameterAt(text, at2, lenient2, parameters) {
  const named4 = tokenAt(text, at2);
  if (named4 === void 0) {
    return void 0;
  }
  const after2 = lenient2 ? space(text, named4[1]) : named4[1];
  if (lenient2 && (after2 === text.length || text[after2] === ";")) {
    return after2;
  }
  if (text[after2] !== "=") {
    return void 0;
  }
  const value = valueAt(text, lenient2 ? space(text, after2 + 1) : after2 + 1, lenient2);
  if (value === void 0) {
    return void 0;
  }
  parameters.push([lower(named4[0]), value[0]]);
  return value[1];
}
function valueAt(text, at2, lenient2) {
  if (text[at2] === '"') {
    return quotedAt(text, at2 + 1);
  }
  return lenient2 ? loose(text, at2) : tokenAt(text, at2);
}
function parameterValue(value) {
  if (isToken(value)) {
    return value;
  }
  const escaped2 = value.replace(/["\\]/g, String.raw`\$&`);
  return `"${escaped2}"`;
}
function loose(text, at2) {
  const semicolon = text.indexOf(";", at2);
  const end2 = semicolon === -1 ? text.length : semicolon;
  const value = trimmedEnd(text.slice(at2, end2), " 	");
  return /^[\t !#-~]*$/.test(value) ? [value, end2] : void 0;
}
function space(text, at2) {
  let end2 = at2;
  while (text[end2] === " " || text[end2] === "	") {
    end2++;
  }
  return end2;
}
function name2(text, at2) {
  const found = tokenAt(text, at2);
  return found === void 0 || found[0].length > MediaType.MOST_NAME_BYTES ? void 0 : [lower(found[0]), found[1]];
}

// packages/ts/http/src/date.ts
var MOST = 64;
var WEEKDAYS = /* @__PURE__ */ new Set(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
var MAIL_WEEKDAYS = new Set([...WEEKDAYS].map((weekday2) => lower(weekday2)));
var MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
var ZONES = {
  ut: 0,
  gmt: 0,
  z: 0,
  est: -5,
  edt: -4,
  cst: -6,
  cdt: -5,
  mst: -7,
  mdt: -6,
  pst: -8,
  pdt: -7
};
var S = String.raw`[ \t\n\f\r]`;
var DATE = new RegExp(
  String.raw`^${S}*(\d{1,2})${S}+([A-Za-z]{3})${S}+(\d{2,4})${S}+(\d{2})${S}*:${S}*(\d{2})` + String.raw`(?:${S}*:${S}*(\d{2})${S}+|${S}+)([+-]\d{4}|[^ \t\n\f\r]{1,5})([^]*)$`
);
function httpDate(text) {
  let date = trimmed(text, " 	");
  if (longerThan(date, MOST)) {
    return void 0;
  }
  const weekday2 = cut(date, ",");
  if (weekday2 !== void 0) {
    if (!WEEKDAYS.has(weekday2[0]) || weekday2[1].includes(",")) {
      return void 0;
    }
    date = weekday2[1];
  }
  return mailDate(date);
}
function mailDate(text) {
  const date = text.replace(/^[ \t\n\f\r]+/, "");
  if (/^\d/.test(date)) {
    return read(date);
  }
  const weekday2 = lower(date.slice(0, 3));
  const comma = /^[ \t\n\f\r]*,/.exec(date.slice(3));
  return MAIL_WEEKDAYS.has(weekday2) && comma !== null ? read(date.slice(3 + comma[0].length)) : void 0;
}
function read(text) {
  const found = DATE.exec(text);
  if (found === null) {
    return void 0;
  }
  const [, day, month, written5, hour, minute, second, zone, rest] = [...found];
  if (!commentAlone(rest)) {
    return void 0;
  }
  const months = MONTHS.indexOf(lower(month));
  const offset = offsetOf(zone);
  const year = yearOf(written5);
  const [d, h, m] = [day, hour, minute].map(Number);
  const s = second === void 0 ? 0 : Number(second);
  if (offset === void 0 || d < 1 || d > daysIn(year, months + 1) || h > 23 || m > 59 || s > 60) {
    return void 0;
  }
  const at2 = days(year, months + 1, d) * 86400 + h * 3600 + m * 60 + Math.min(s, 59) - offset;
  return at2 <= LATEST_TIMESTAMP ? at2 : void 0;
}
function yearOf(digits2) {
  const year = Number(digits2);
  if (digits2.length === 2) {
    return year <= 49 ? year + 2e3 : year + 1900;
  }
  return digits2.length === 3 ? year + 1900 : year;
}
function offsetOf(zone) {
  const numeric2 = /([+-])(\d{2})(\d{2})/.exec(zone);
  if (numeric2 !== null) {
    const [hours, minutes] = [Number(numeric2[2]), Number(numeric2[3])];
    if (hours > 25 || minutes > 59) {
      return void 0;
    }
    return (numeric2[1] === "-" ? -1 : 1) * (hours * 3600 + minutes * 60);
  }
  const name3 = lower(zone);
  const known = ZONES[name3];
  if (known !== void 0) {
    return known * 3600;
  }
  return /^(?:[a-ik-z]|[a-z]{3,})$/.test(name3) ? 0 : void 0;
}
function commentAlone(rest) {
  const trimmed3 = rest.replace(/^[ \t\n\f\r]+/, "");
  if (trimmed3 === "") {
    return true;
  }
  if (!trimmed3.startsWith("(")) {
    return false;
  }
  let depth = 0;
  let escaped2 = false;
  for (const [at2, character] of trimmed3.split("").entries()) {
    if (escaped2) {
      escaped2 = false;
    } else if (character === "\\") {
      escaped2 = true;
    } else if (character === "(") {
      depth++;
    } else if (character === ")") {
      depth--;
      if (depth === 0) {
        return /^[ \t\n\f\r]*$/.test(trimmed3.slice(at2 + 1));
      }
    }
  }
  return false;
}

// packages/ts/http/src/timestamp.ts
var MOST_OFFSET = 93599;
var DATE_PART = String.raw`(?:([+-])(\d{6})|(\d{4}))(-?)(\d{2})\4(\d{2})`;
var TIME_PART = String.raw`(\d{2})(?:(:?)(\d{2})(?:\8(\d{2})(?:[.,](\d{1,9}))?)?)?`;
var OFFSET_PART = String.raw`(?:([Zz])|([+-])(\d{2})(?:(:?)(\d{2})(?:\15(\d{2})(?:[.,](\d{1,9}))?)?)?)`;
var TIMESTAMP = new RegExp(String.raw`^${DATE_PART}[Tt ]${TIME_PART}${OFFSET_PART}(\[[^\n]*)?$`);
var ZONE_STARTS = /[_.A-Za-z]/;
var ZONE_GOES_ON = /[_.+\-0-9A-Za-z]/;
var KEY_STARTS = /[_a-z]/;
var KEY_GOES_ON = /[_\-0-9a-z]/;
var VALUE = /[0-9A-Za-z]/;
function timestamp(text) {
  const found = TIMESTAMP.exec(text);
  if (found === null || !annotated(found[19] ?? "")) {
    return void 0;
  }
  const [, sign5, signed4, plain, , month, day, hour, , minute, second] = found;
  const year = Number(signed4 ?? plain);
  if (sign5 === "-" && year === 0) {
    return void 0;
  }
  const [y, mo, d, h, mi, s] = [
    sign5 === "-" ? -year : year,
    Number(month),
    Number(day),
    Number(hour),
    Number(minute ?? 0),
    Number(second ?? 0)
  ];
  const offset = offsetOf2(found);
  if (offset === void 0 || d < 1 || d > daysIn(y, mo) || h > 23 || mi > 59 || s > 60) {
    return void 0;
  }
  const at2 = days(y, mo, d) * 86400 + h * 3600 + mi * 60 + Math.min(s, 59) - offset;
  return at2 < EARLIEST_TIMESTAMP || at2 > LATEST_TIMESTAMP ? void 0 : nanosAt(at2) + BigInt(nanosOf(found[11]));
}
function offsetOf2(found) {
  const [hours, minutes, seconds3] = [found[14], found[16], found[17]].map(
    (part) => Number(part ?? 0)
  );
  if (minutes > 59 || seconds3 > 59) {
    return void 0;
  }
  const offset = hours * 3600 + minutes * 60 + seconds3 + (nanosOf(found[18]) >= 5e8 ? 1 : 0);
  if (offset > MOST_OFFSET) {
    return void 0;
  }
  return found[13] === "-" ? -offset : offset;
}
function annotated(rest) {
  let at2 = offsetEnd(rest) ?? zoneEnd(rest);
  while (at2 !== void 0 && at2 < rest.length) {
    at2 = annotation(rest, at2);
  }
  return at2 !== void 0;
}
function offsetEnd(rest) {
  const offset = /\[!?[+-](\d{2})(?::(\d{2})|(\d{2}))?\]/y.exec(rest);
  if (offset === null || Number(offset[1]) > 25 || Number(offset[2] ?? offset[3] ?? 0) > 59) {
    return void 0;
  }
  return offset[0].length;
}
function zoneEnd(rest) {
  const start = rest.startsWith("[!") ? 2 : 1;
  let end2 = zonePart(rest, start);
  if (end2 <= start || rest.charAt(end2) === "=") {
    return 0;
  }
  while (rest.charAt(end2) === "/" && zonePart(rest, end2 + 1) > end2 + 1) {
    end2 = zonePart(rest, end2 + 1);
  }
  return rest.charAt(end2) === "]" ? end2 + 1 : void 0;
}
function run2(text, at2, allowed) {
  let end2 = at2;
  while (allowed.test(text.charAt(end2))) {
    end2++;
  }
  return end2 - at2;
}
function zonePart(text, at2) {
  return ZONE_STARTS.test(text.charAt(at2)) ? at2 + 1 + run2(text, at2 + 1, ZONE_GOES_ON) : at2;
}
function annotation(text, at2) {
  if (text.charAt(at2) !== "[" || !KEY_STARTS.test(text.charAt(at2 + 1))) {
    return void 0;
  }
  let end2 = at2 + 2 + run2(text, at2 + 2, KEY_GOES_ON);
  if (text.charAt(end2) !== "=") {
    return void 0;
  }
  do {
    const value = run2(text, end2 + 1, VALUE);
    if (value === 0) {
      return void 0;
    }
    end2 += 1 + value;
  } while (text.charAt(end2) === "-");
  return text.charAt(end2) === "]" ? end2 + 1 : void 0;
}
function nanosOf(digits2) {
  return Number((digits2 ?? "").padEnd(9, "0"));
}

// packages/ts/http/src/cookie.ts
var MOST_COOKIE_BYTES = 4096;
var MOST_COOKIE_HEADER_BYTES = 16 << 10;
var MOST_MAX_AGE = 400 * 24 * 60 * 60;
var MOST_SECONDS = 4294967295;
var SAME_SITE = ["Strict", "Lax", "None"];
var SAYS9 = {
  name: "a cookie's name is a token",
  value: "a cookie's value is printable ASCII without a space, `\"`, `,`, `;` or `\\`",
  attribute: "a cookie's domain is letters, digits, `-` and `.`, and its path starts with `/` and holds no `;` or control"
};
var CookieError = class extends Error {
  name = "CookieError";
  /** The kind's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(SAYS9[kind]);
    this.kind = kind;
  }
};
var NONE = {
  expires: void 0,
  maxAge: void 0,
  domain: void 0,
  path: void 0,
  secure: false,
  httpOnly: false,
  sameSite: void 0
};
var SetCookie = class _SetCookie {
  #name;
  #value;
  #attributes;
  constructor(name3, value, attributes) {
    this.#name = name3;
    this.#value = value;
    this.#attributes = attributes;
  }
  /**
   * The cookie `name` of `value`, with no attribute, for a server to set. A `CookieError` where
   * the name is no token, or the value holds a control, a space, `"`, `,`, `;`, `\` or a character
   * past ASCII.
   */
  static new(name3, value) {
    check2(name3, value);
    return new _SetCookie(name3, value, NONE);
  }
  /**
   * One `Set-Cookie` value read as a user agent reads it (RFC 6265, section 5.2); nothing where it
   * is longer than {@link MOST_COOKIE_BYTES}, or has no `=` or an empty name before its first `;`.
   * An attribute that cannot be read is read past, and the last that can holds, but a `Path` that
   * does not start with `/` and a `SameSite` that is none of the three are the default, read as
   * none in the place of the one before; a `Max-Age` is 0 for none or less and at most
   * {@link MOST_MAX_AGE}.
   */
  static parse(text) {
    if (longerThan(text, MOST_COOKIE_BYTES)) {
      return void 0;
    }
    const [pair, ...parts2] = text.split(";");
    const named4 = cut(pair, "=");
    if (named4 === void 0 || blankless(named4[0]) === "") {
      return void 0;
    }
    let read5 = NONE;
    for (const part of parts2) {
      const [attribute, value] = cut(part, "=") ?? [part, ""];
      read5 = { ...read5, ...attributeOf(lower(blankless(attribute)), blankless(value), read5) };
    }
    return new _SetCookie(blankless(named4[0]), Secret.of(blankless(named4[1])), read5);
  }
  /**
   * The cookie, expiring at `at`, in whole seconds since 1970; a `RangeError` where it is no moment
   * the Rust crate holds, from {@link EARLIEST_TIMESTAMP} to {@link LATEST_TIMESTAMP}.
   */
  expires(at2) {
    if (!Number.isInteger(at2) || at2 < EARLIEST_TIMESTAMP || at2 > LATEST_TIMESTAMP) {
      throw new RangeError("a cookie expires at a whole second the Rust crate holds");
    }
    return this.#with({ expires: at2 });
  }
  /**
   * The cookie, living `seconds` from when it is set: 0 takes it away, as less does. A `RangeError`
   * where it is no whole number of seconds or more than 32 bits hold, as the Rust crate holds one.
   */
  maxAge(seconds3) {
    if (!Number.isInteger(seconds3) || seconds3 > MOST_SECONDS) {
      throw new RangeError("a cookie lives a whole number of seconds that 32 bits hold");
    }
    return this.#with({ maxAge: Math.max(0, seconds3) });
  }
  /**
   * The cookie, sent to `domain` and the hosts under it, kept without a `.` before it as
   * {@link SetCookie.parse} keeps one; a `CookieError` where it would not read back.
   */
  domain(domain) {
    const bare = domain.startsWith(".") ? domain.slice(1) : domain;
    if (!/^[A-Za-z0-9.-]+$/.test(bare)) {
      throw new CookieError("attribute");
    }
    return this.#with({ domain: lower(bare) });
  }
  /** The cookie, sent below `path`; a `CookieError` where it does not start with `/` or holds a `;` or a control. */
  path(path2) {
    if (!path2.startsWith("/") || path2.includes(";") || holdsControl(path2)) {
      throw new CookieError("attribute");
    }
    return this.#with({ path: path2 });
  }
  /** The cookie, sent over a secure connection alone. */
  secure() {
    return this.#with({ secure: true });
  }
  /** The cookie, kept from a page's scripts. */
  httpOnly() {
    return this.#with({ httpOnly: true });
  }
  /** The cookie, sent from another site as `sameSite` says. */
  sameSite(sameSite) {
    return this.#with({ sameSite });
  }
  /** Its name, as written. */
  name() {
    return this.#name;
  }
  /** Its value, as written. */
  value() {
    return this.#value;
  }
  /** When it expires, in seconds since 1970, where its `Expires` says. */
  expiresAt() {
    return this.#attributes.expires;
  }
  /** How many seconds it lives from when it is set, where its `Max-Age` says; 0 takes it away. */
  maxAgeSeconds() {
    return this.#attributes.maxAge;
  }
  /** The domain it is sent to, in lower case and without a `.` before it, where it names one. */
  domainNamed() {
    return this.#attributes.domain;
  }
  /** The path it is sent below, where its `Path` names one. */
  pathNamed() {
    return this.#attributes.path;
  }
  /** Whether it is sent over a secure connection alone. */
  isSecure() {
    return this.#attributes.secure;
  }
  /** Whether it is kept from a page's scripts. */
  isHttpOnly() {
    return this.#attributes.httpOnly;
  }
  /** Where it may be sent from another site, where its `SameSite` says. */
  sameSiteNamed() {
    return this.#attributes.sameSite;
  }
  /** The cookie as a `Set-Cookie` writes it, its value held as a secret. */
  header() {
    const { expires, maxAge, domain, path: path2, secure, httpOnly, sameSite } = this.#attributes;
    const attributes = [
      expires === void 0 ? "" : `; Expires=${new Date(expires * 1e3).toUTCString()}`,
      maxAge === void 0 ? "" : `; Max-Age=${maxAge}`,
      domain === void 0 ? "" : `; Domain=${domain}`,
      path2 === void 0 ? "" : `; Path=${path2}`,
      secure ? "; Secure" : "",
      httpOnly ? "; HttpOnly" : "",
      sameSite === void 0 ? "" : `; SameSite=${sameSite}`
    ].join("");
    return SecretText.of(`${this.#name}=`).andSecret(this.#value).and(attributes);
  }
  #with(changed2) {
    return new _SetCookie(this.#name, this.#value, { ...this.#attributes, ...changed2 });
  }
};
function cookiesOf(header3) {
  if (longerThan(header3, MOST_COOKIE_HEADER_BYTES)) {
    return [];
  }
  return header3.split(";").flatMap((pair) => {
    const named4 = cut(pair, "=");
    return named4 === void 0 || blankless(named4[0]) === "" ? [] : [[blankless(named4[0]), Secret.of(blankless(named4[1]))]];
  });
}
function cookieHeader(pairs) {
  return pairs.reduce((header3, [name3, value], at2) => {
    check2(name3, value);
    return header3.and(`${at2 === 0 ? "" : "; "}${name3}=`).andSecret(value);
  }, SecretText.empty());
}
function attributeOf(attribute, value, read5) {
  switch (attribute) {
    case "expires":
      return { expires: httpDate(value) ?? read5.expires };
    case "max-age":
      return { maxAge: seconds(value) ?? read5.maxAge };
    case "domain":
      return value === "" ? {} : { domain: lower(value.startsWith(".") ? value.slice(1) : value) };
    case "path":
      return { path: value.startsWith("/") ? value : void 0 };
    case "secure":
      return { secure: true };
    case "httponly":
      return { httpOnly: true };
    case "samesite":
      return { sameSite: SAME_SITE.find((kind) => lower(kind) === lower(value)) };
    default:
      return {};
  }
}
function seconds(value) {
  const digits2 = value.startsWith("-") ? value.slice(1) : value;
  if (!/^\d+$/.test(digits2)) {
    return void 0;
  }
  if (digits2 !== value) {
    return 0;
  }
  return Math.min(Number(digits2), MOST_MAX_AGE);
}
function check2(name3, value) {
  if (!isToken(name3)) {
    throw new CookieError("name");
  }
  if (/[^\x21\x23-\x2b\x2d-\x3a\x3c-\x5b\x5d-\x7e]/.test(value.expose())) {
    throw new CookieError("value");
  }
}
function blankless(text) {
  return trimmed(text, " 	");
}

// packages/ts/http/src/link.ts
var SHOWN = /* @__PURE__ */ new Set([
  "hreflang",
  "media",
  "rel",
  "rev",
  "title",
  "title*",
  "type"
]);
var SAYS10 = {
  too_long: "its links are longer than are read",
  too_many: "it has more links, or parameters on a link, than are read",
  malformed: "its links are not written as RFC 8288 says"
};
var LinkError = class extends Error {
  name = "LinkError";
  /** The fault's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(SAYS10[kind]);
    this.kind = kind;
  }
};
var Link = class {
  /**
   * The most bytes of `Link` read, all its fields together. A page of results links to a handful
   * of others; a field this long is not describing them.
   */
  static MOST_BYTES = 16 << 10;
  /** The most links read from one response. */
  static MOST_LINKS = 64;
  /** The most parameters read on one link. */
  static MOST_PARAMETERS = 16;
  #target;
  #relations;
  #parameters;
  /** @internal */
  constructor(target, relations, parameters) {
    this.#target = SecretText.of(Secret.of(target));
    this.#relations = relations;
    this.#parameters = parameters;
  }
  /**
   * Every link in `text`, one value of a `Link` field or all its values joined by commas, in the
   * order they were written.
   *
   * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, holds more than
   *   {@link Link.MOST_LINKS} links or a link with more than {@link Link.MOST_PARAMETERS}
   *   parameters, or is not written as RFC 8288 says
   */
  static parse(text) {
    return read2(text, "strict");
  }
  /**
   * Every link in `text` that can be read, in the order they were written, each link that cannot
   * passed over.
   *
   * Some services write a field with one link no reader takes, a target with a space in it or a
   * parameter with no name, beside the links a caller wants, such as the next page of a listing.
   * A link not written as RFC 8288 says, or with more than {@link Link.MOST_PARAMETERS}
   * parameters, is passed over to the next comma outside a target and a quoted string, and the
   * rest are read as {@link Link.parse} reads them. A target is one where a link starts, and a
   * quoted string one where a parameter's value starts: a `<` or a `"` anywhere else is a
   * character like any other. A target or a quoted string left open runs to the end of the text,
   * and so is passed over with all that follows it: where it would have ended cannot be told.
   *
   * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, or holds more than
   *   {@link Link.MOST_LINKS} links that can be read: the bounds are the same as for a strict
   *   reading, and a field past them is refused whole
   */
  static parseLenient(text) {
    return read2(text, "lenient");
  }
  /**
   * Every link in `text` as it is written, its target unchecked, in the order they were written:
   * for a caller that judges each target itself, so that a target no strict reading takes
   * reaches it to be refused in its own words, rather than passed over unsaid.
   *
   * The text is split into links as {@link Link.parseLenient} splits it, at each comma outside a
   * target and a quoted string, and a part written as `<target>` and the parameters each `;`
   * leads is a link: any other part is passed over, and so is one with more than
   * {@link Link.MOST_PARAMETERS} parameters. The target is whatever stands between the `<` and
   * the first `>`, a space, a control character or another `<` among it, so it is held apart from
   * a {@link Link}'s, as a {@link WrittenLink}'s {@link WrittenLink.targetUnchecked}. The
   * parameters are read as for any link: each named in any case, and the relations those of the
   * first `rel`, split at white space and matched in any case.
   *
   * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, or holds more than
   *   {@link Link.MOST_LINKS} links that can be read: the bounds are the same as for the other
   *   readings, and a field past them is refused whole
   */
  static parseAsWritten(text) {
    return read2(text, "as_written").map((link) => new WrittenLink(link));
  }
  /** Where the link leads, as it was written. */
  target() {
    return this.#target;
  }
  /**
   * What the link is to the response, each relation as it was written: the first `rel`
   * parameter, split where it holds more than one. A link may be several things at once, as
   * `rel="next last"` says.
   */
  relations() {
    return this.#relations;
  }
  /**
   * Whether the link is `relation` to the response, such as `next`, `deprecation` or `sunset`. A
   * relation is matched whatever its case of ASCII (RFC 8288, section 2.1), a registered name and
   * one written as a URI alike.
   */
  is(relation) {
    const wanted = lower(relation);
    return this.#relations.some((held3) => lower(held3) === wanted);
  }
  /**
   * The value of the parameter `name`, such as `type` or `title`, or nothing where it was not
   * written; the first where it was written more than once, as RFC 8288 has `rel` read.
   *
   * A parameter written without a value has an empty one. A value is held as a secret unless its
   * parameter cannot carry one, as `type` and `title` cannot.
   */
  parameter(name3) {
    return parameterIn(this.#parameters, name3);
  }
  /** Every parameter, in the order written, each name in lower case: names carry no case. */
  parameters() {
    return this.#parameters;
  }
};
var WrittenLink = class {
  #link;
  /** @internal */
  constructor(link) {
    this.#link = link;
  }
  /**
   * Where the link leads, as it was written and unchecked: whatever stands between its `<` and
   * its first `>`.
   */
  targetUnchecked() {
    return this.#link.target();
  }
  /** What the link is to the response, as {@link Link.relations} says. */
  relations() {
    return this.#link.relations();
  }
  /** Whether the link is `relation` to the response, whatever its case, as {@link Link.is} says. */
  is(relation) {
    return this.#link.is(relation);
  }
  /** The value of the parameter `name`, as {@link Link.parameter} says. */
  parameter(name3) {
    return this.#link.parameter(name3);
  }
  /** Every parameter, as {@link Link.parameters} says. */
  parameters() {
    return this.#link.parameters();
  }
};
function isReference(target) {
  return !/[<\p{White_Space}]/u.test(target) && !holdsControl(target);
}
function linksIn(headers) {
  return linksRead(headers, (text) => read2(text, "strict"));
}
function linksLenientIn(headers) {
  return linksRead(headers, (text) => read2(text, "lenient"));
}
function linksAsWrittenIn(headers) {
  return linksRead(headers, (text) => Link.parseAsWritten(text));
}
function linksRead(headers, read5) {
  const links = [];
  let length = 0;
  for (const [name3, value] of headers) {
    if (lower(name3) !== "link") {
      continue;
    }
    length += utf8(value).length;
    if (length > Link.MOST_BYTES) {
      throw new LinkError("too_long");
    }
    links.push(...read5(value));
    if (links.length > Link.MOST_LINKS) {
      throw new LinkError("too_many");
    }
  }
  return links;
}
function read2(text, rule) {
  if (longerThan(text, Link.MOST_BYTES)) {
    throw new LinkError("too_long");
  }
  const links = [];
  for (const element2 of elements(text)) {
    if (/^[ \t]*$/.test(element2)) {
      continue;
    }
    if (rule === "strict" && links.length === Link.MOST_LINKS) {
      throw new LinkError("too_many");
    }
    let link;
    try {
      link = new Reader3(element2).link(rule !== "as_written");
    } catch (error) {
      if (rule === "strict" || !(error instanceof LinkError)) {
        throw error;
      }
      continue;
    }
    if (links.length === Link.MOST_LINKS) {
      throw new LinkError("too_many");
    }
    links.push(link);
  }
  return links;
}
function elements(text) {
  const found = [];
  let start = 0;
  for (; ; ) {
    const end2 = elementEnd(text, start);
    found.push(text.slice(start, end2));
    if (end2 === text.length) {
      return found;
    }
    start = end2 + 1;
  }
}
function elementEnd(text, at2) {
  at2 = pastSpace(text, at2);
  if (text[at2] === "<") {
    const close = text.indexOf(">", at2);
    if (close === -1) {
      return text.length;
    }
    at2 = close + 1;
  }
  for (let c = text[at2]; c !== void 0; c = text[at2]) {
    at2++;
    if (c === ",") {
      return at2 - 1;
    }
    if (c === ";") {
      at2 = pastValue(text, at2);
    }
  }
  return text.length;
}
function pastValue(text, at2) {
  const name3 = tokenAt(text, pastSpace(text, at2));
  if (name3 === void 0) {
    return at2;
  }
  at2 = pastSpace(text, name3[1]);
  if (text[at2] !== "=") {
    return at2;
  }
  at2 = pastSpace(text, at2 + 1);
  if (text[at2] !== '"') {
    return at2;
  }
  at2++;
  for (let c = text[at2]; c !== void 0; c = text[at2]) {
    at2++;
    if (c === '"') {
      return at2;
    }
    if (c === "\\") {
      at2++;
    }
  }
  return text.length;
}
function pastSpace(text, at2) {
  while (text[at2] === " " || text[at2] === "	") {
    at2++;
  }
  return at2;
}
var Reader3 = class {
  #text;
  #at = 0;
  constructor(text) {
    this.#text = text;
  }
  /**
   * The element read whole as a link: `<target>` and its parameters, and nothing after them but
   * white space. Where `checked`, the target is held to the grammar of a URI reference: no white
   * space, control character or `<` in it.
   */
  link(checked) {
    this.#space();
    const link = this.#link(checked);
    if (this.#at < this.#text.length) {
      throw new LinkError("malformed");
    }
    return link;
  }
  #space() {
    this.#at = pastSpace(this.#text, this.#at);
  }
  /** `<target>` and its parameters. */
  #link(checked) {
    const found = /^<([^>]*)>/.exec(this.#text.slice(this.#at)) ?? fault();
    const [whole5, target] = [...found];
    if (checked && !isReference(target)) {
      throw new LinkError("malformed");
    }
    this.#at += whole5.length;
    const parameters = [];
    for (; ; ) {
      this.#space();
      if (this.#text[this.#at] !== ";") {
        break;
      }
      this.#at++;
      if (parameters.length === Link.MOST_PARAMETERS) {
        throw new LinkError("too_many");
      }
      parameters.push(this.#parameter());
    }
    const rel = parameters.find(([name3]) => name3 === "rel")?.[1].expose() ?? "";
    return new Link(target, rel.match(/[^ \t\n\f\r]+/g) ?? [], parameters);
  }
  /** The token at where it is, which it is moved past. */
  #token() {
    const [found, end2] = tokenAt(this.#text, this.#at) ?? fault();
    this.#at = end2;
    return found;
  }
  /** `name`, `name=token` or `name="quoted"`, after its `;`, its name in lower case. */
  #parameter() {
    this.#space();
    const name3 = lower(this.#token());
    this.#space();
    let value = "";
    if (this.#text[this.#at] === "=") {
      this.#at++;
      this.#space();
      if (this.#text[this.#at] === '"') {
        this.#at++;
        value = this.#quoted();
      } else {
        value = this.#token();
      }
    }
    return [name3, SHOWN.has(name3) ? SecretText.of(value) : SecretText.of(Secret.of(value))];
  }
  /** The rest of a quoted string, after its opening quote, which it is moved past. */
  #quoted() {
    const [value, end2] = quotedAt(this.#text, this.#at) ?? fault();
    this.#at = end2;
    return value;
  }
};
function fault() {
  throw new LinkError("malformed");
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
var SAYS11 = {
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
var TIME_KINDS = Object.entries(SAYS11);

// packages/ts/units/src/decimal.ts
var PLACES_BELOW_A_MILLISECOND = 6;
var NUMBER = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/u;
var LONGEST = (1n << 64n) * 1000000000n - 1n;
var PLACES_OF_LONGEST = 28;
function readDecimalDuration(number2, unit) {
  const parts2 = NUMBER.exec(number2);
  if (parts2 === null) {
    return void 0;
  }
  const whole5 = String(parts2[2]);
  const written5 = whole5 + (parts2[3] ?? "");
  const first2 = written5.search(/[^0]/u);
  if (first2 < 0) {
    return 0n;
  }
  if (parts2[1] === "-") {
    return void 0;
  }
  const lead2 = Number(parts2[4] ?? "") + whole5.length - first2 - 1 + PLACES_BELOW_A_MILLISECOND;
  if (lead2 > PLACES_OF_LONGEST) {
    return void 0;
  }
  const digits2 = written5.slice(first2);
  const nanos = times(digits2, lead2 - digits2.length + 1, millisecondsOf(unit));
  return nanos <= LONGEST ? nanos : void 0;
}
function times(digits2, shift, factor) {
  const above = [];
  let below = false;
  let carry = 0;
  for (let at2 = digits2.length - 1, place2 = shift; at2 >= 0 || carry > 0; at2 -= 1, place2 += 1) {
    const value = (at2 >= 0 ? Number(digits2[at2]) * factor : 0) + carry;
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

// packages/ts/http/src/retry.ts
var MOST2 = 64;
var NANOS = 1000000000n;
function header2(headers, name3) {
  const wanted = lower(name3);
  return headers.find(([named4]) => lower(named4) === wanted)?.[1];
}
function headerValues(headers, name3) {
  const wanted = lower(name3);
  return headers.filter(([named4]) => lower(named4) === wanted).map(([, value]) => value);
}
function retryAfter(headers) {
  const value = header2(headers, "retry-after");
  if (value === void 0) {
    return void 0;
  }
  const after2 = trimmedWhite(value);
  if (utf8(after2).length <= MOST2 && /^\d+(?:\.\d+)?$/.test(after2)) {
    return readDecimalDuration(after2, "s");
  }
  const at2 = httpDate(after2);
  const written5 = header2(headers, "date");
  const date = written5 === void 0 ? void 0 : httpDate(written5);
  return at2 === void 0 || date === void 0 || at2 < date ? void 0 : BigInt(at2 - date) * NANOS;
}

// packages/ts/http/src/ratelimit.ts
var MOST3 = 64;
var MOMENT_FROM = 1000000000n * NANOS;
var SPACE3 = " 	";
function rateLimitReset(headers) {
  return resetOf(headers, "ratelimit-reset") ?? seconds2(header2(headers, "x-ratelimit-reset-after")) ?? resetOf(headers, "x-ratelimit-reset");
}
function remaining(headers) {
  for (const name3 of ["ratelimit-remaining", "x-ratelimit-remaining"]) {
    const left = count(header2(headers, name3));
    if (left !== void 0) {
      return left;
    }
  }
  return void 0;
}
function noneLeft(headers) {
  return remaining(headers) === 0n;
}
function resetOf(headers, name3) {
  const value = header2(headers, name3);
  if (value === void 0) {
    return void 0;
  }
  const text = trimmed(value, SPACE3);
  if (longerThan(text, MOST3)) {
    return void 0;
  }
  const number2 = decimal2(text);
  if (number2 === void 0) {
    const date = httpDate(text);
    const moment3 = timestamp(text) ?? (date === void 0 ? void 0 : nanosAt(date));
    return moment3 === void 0 ? void 0 : until(headers, moment3);
  }
  const length = readDecimalDuration(number2, "s");
  if (length === void 0 || length < MOMENT_FROM) {
    return length;
  }
  return length > LATEST_INSTANT ? void 0 : until(headers, length);
}
function until(headers, moment3) {
  const written5 = header2(headers, "date");
  const date = written5 === void 0 ? void 0 : httpDate(written5);
  if (date === void 0) {
    return void 0;
  }
  const wait = moment3 - nanosAt(date);
  return wait < 0n ? void 0 : wait;
}
function seconds2(text) {
  const number2 = text === void 0 ? void 0 : decimal2(text);
  return number2 === void 0 ? void 0 : readDecimalDuration(number2, "s");
}
function decimal2(text) {
  const digits2 = trimmed(text, SPACE3);
  return digits2.length <= MOST3 && /^\d+(?:\.\d+)?$/.test(digits2) ? digits2 : void 0;
}
function count(text) {
  if (text === void 0) {
    return void 0;
  }
  const digits2 = trimmed(text, SPACE3);
  if (!/^\d+$/.test(digits2)) {
    return void 0;
  }
  const counted2 = BigInt(digits2);
  return counted2 <= MOST_U64 ? counted2 : void 0;
}

// packages/ts/http/src/response.ts
function tooLongClause(mostBytes) {
  if (mostBytes === void 0) {
    return "";
  }
  return `, which is ${numbered(mostBytes, "byte", "bytes")}`;
}
function succeeded(response) {
  return response.status >= 200 && response.status < 300;
}
function announcedLengthOf(response) {
  const { status, headers } = response;
  const content2 = !(status >= 100 && status <= 199) && status !== 204 && status !== 304;
  const coded2 = ["content-encoding", "transfer-encoding"].some(
    (name3) => header2(headers, name3) !== void 0
  );
  if (!content2 || coded2) {
    return void 0;
  }
  let announced;
  for (const [name3, field2] of headers) {
    if (lower(name3) !== "content-length") {
      continue;
    }
    for (const value of field2.split(",")) {
      const length = count(value);
      if (length === void 0 || announced !== void 0 && announced !== length) {
        return void 0;
      }
      announced = length;
    }
  }
  return announced;
}
function headerOf(response, name3) {
  return header2(response.headers, name3);
}
function cookiesSetBy(response) {
  return response.headers.flatMap(([name3, value]) => {
    const cookie = lower(name3) === "set-cookie" ? SetCookie.parse(value) : void 0;
    return cookie === void 0 ? [] : [cookie];
  });
}
function mediaTypeOf(response, reading = "strict") {
  const type = header2(response.headers, "content-type");
  return type === void 0 ? void 0 : MediaType.read(type, reading);
}
function retryAfterOf(response) {
  return retryAfter(response.headers);
}
function rateLimited(response) {
  switch (response.status) {
    case 429:
      return true;
    case 403:
      return retryAfterOf(response) !== void 0 || noneLeft(response.headers);
    default:
      return false;
  }
}
function rateLimitRemainingOf(response) {
  return remaining(response.headers);
}
function rateLimitWait(response) {
  return retryAfterOf(response) ?? rateLimitReset(response.headers);
}
function linksOf(response) {
  return linksIn(response.headers);
}
function linksLenientOf(response) {
  return linksLenientIn(response.headers);
}
var NextPageError = class extends Error {
  name = "NextPageError";
  /** The fault's name, the same in every language. */
  kind = "elsewhere";
  /** The origin the next page is at, where it has one. */
  origin;
  /** @internal */
  constructor(origin) {
    super(
      origin === void 0 ? "the next page is at no origin that is the page's" : `the next page is at ${origin}, not at the page's origin`
    );
    this.origin = origin;
  }
};
function nextPageOf(response, page) {
  const next = linksOf(response).find((link) => link.is("next"));
  if (next === void 0) {
    return void 0;
  }
  const followed = follow(page, next.target().expose());
  if (followed.url === void 0) {
    throw new NextPageError(followed.origin);
  }
  return followed.url;
}
function nextPageAsWrittenOf(response, page) {
  const link = linksAsWrittenOf(response).find((written5) => written5.is("next"));
  if (link === void 0) {
    return void 0;
  }
  const target = link.targetUnchecked().expose();
  if (!isReference(target)) {
    return Object.freeze({ next: "untaken", link, why: Object.freeze({ kind: "unreadable" }) });
  }
  const { url, origin } = follow(page, target);
  return url === void 0 ? Object.freeze({
    next: "untaken",
    link,
    why: Object.freeze({ kind: "elsewhere", origin })
  }) : Object.freeze({ next: "at", url });
}
function follow(page, target) {
  const url = resolve(page, target);
  const origin = url === void 0 || hasLogin(url) ? void 0 : originOf(url);
  if (url === void 0 || origin === void 0 || origin !== originOf(page)) {
    return { origin };
  }
  return { url: led(url, LED), origin };
}
function linksAsWrittenOf(response) {
  return linksAsWrittenIn(response.headers);
}

// packages/ts/http/src/call.ts
var MOST_SAID = 300;
var MOST_READ = 4096;
var CALL_SAYS = {
  too_long: "the answer is longer than is read",
  not_json: "the answer is not JSON"
};
var CallError = class extends Error {
  name = "CallError";
  /** The kind's name, the same in every language. */
  kind;
  /** The status the answer came with. */
  status;
  /** What a refusal's body says, withheld and cut short; nothing for another kind or a body not read. */
  said;
  /**
   * The most bytes of the body that were read, as the answer's `mostBytes` names them, for
   * `too_long`: the limit that held, which may be less than the request asked for. Nothing for
   * another kind, or where the answer names none.
   */
  mostBytes;
  /** @internal */
  constructor(kind, status, body, mostBytes) {
    const said = body === void 0 || body === null ? void 0 : excerptOf(body);
    const detail = said === void 0 ? "" : `: ${said}`;
    const most = kind === "too_long" ? mostBytes : void 0;
    super(
      kind === "status" ? `the service answered ${status}${detail}` : `${CALL_SAYS[kind]}${tooLongClause(most)}`
    );
    this.kind = kind;
    this.status = status;
    this.said = said;
    this.mostBytes = most;
  }
};
function withJson(request, body) {
  const typed = replacing(request, "Content-Type", SecretText.of(JSON_TYPE));
  return { ...replacing(typed, "Accept", SecretText.of(JSON_TYPE)), body };
}
function jsonBodyOf(response, reading = "strict") {
  if (!succeeded(response)) {
    throw new CallError("status", response.status, response.body);
  }
  const named4 = headerOf(response, "content-type");
  if (named4 !== void 0 && MediaType.read(named4, reading)?.isJson() !== true) {
    throw new CallError("not_json", response.status);
  }
  if (response.body === null) {
    throw new CallError("too_long", response.status, void 0, response.mostBytes);
  }
  return response.body;
}
function excerptOf(body) {
  const bytes4 = typeof body === "string" ? utf8(body) : body;
  return excerpt(lossy(bytes4.subarray(0, MOST_READ)), MOST_SAID);
}

// packages/ts/http/src/credential.ts
var SAYS12 = {
  empty: "a credential is not empty",
  character: "a credential is printable ASCII and spaces, with no space at an end"
};
var CredentialError = class extends RefusedAt {
  name = "CredentialError";
  /** @internal */
  constructor(kind, at2) {
    super(kind, SAYS12[kind], at2);
  }
};
var Credential = class _Credential {
  /**
   * What a component's own error says where a credential it was given is no `Credential`. Each
   * component names such a refusal by a kind of its own, and every one of them says it in this one
   * sentence, which names nothing of the credential, as the Rust crate's `Credential::REFUSED`.
   */
  static REFUSED = "the credential is empty, or holds a character its header cannot carry as it is written";
  /**
   * What happened, what it means and what to do, where a credential is no `Credential`: the
   * problem a component's own kind of that refusal explains itself with, so that each says it
   * alike, as the Rust crate's `Credential::EXPLAINED`.
   */
  static EXPLAINED = [
    "A credential could not be carried in a header as it is.",
    "No request carries it, so it is sent nowhere.",
    "Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says."
  ];
  #secret;
  constructor(secret) {
    this.#secret = secret;
  }
  /**
   * `credential`, checked, keeping its name: a {@link CredentialError} where it is empty or holds
   * a byte a header cannot carry as it is, naming the byte it is at.
   */
  static of(credential) {
    const refused5 = _Credential.refusal(credential.expose());
    if (refused5 !== void 0) {
      throw refused5;
    }
    return new _Credential(credential);
  }
  /**
   * Why `text` is no credential a header carries as it is, or nothing where it is one: what
   * {@link Credential.of} throws, for a caller that asks only whether a text would do, as
   * `unwritable` answers for a header.
   */
  static refusal(text) {
    if (text === "") {
      return new CredentialError("empty", 0);
    }
    const at2 = unwrittenAt(text);
    return at2 === void 0 ? void 0 : new CredentialError("character", at2);
  }
  /** The header value that is the credential alone, such as an API key's. */
  value() {
    return SecretText.of(this.#secret);
  }
  /** The header value of the credential under `scheme`, such as `Bearer`, and a space. */
  under(scheme2) {
    return SecretText.of(`${scheme2} `).andSecret(this.#secret);
  }
  /** The credential, for the caller that sends it otherwise than in a header. */
  secret() {
    return this.#secret;
  }
  /** The redaction, by the credential's name where it has one. */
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
inspectedAsRedacted(Credential);

// packages/ts/http/src/percent.ts
var UNRESERVED = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
var FORM_KEPT = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789*-._";
var SAYS13 = {
  escape: "a `%` is not followed by two hexadecimal digits",
  text: "what the text decodes to is not UTF-8"
};
var PercentError = class extends RefusedAt {
  name = "PercentError";
  /** @internal */
  constructor(kind, at2) {
    super(kind, SAYS13[kind], at2);
  }
};
function percentEncode(bytes4, kept2 = "", base = UNRESERVED) {
  const held3 = new Set(`${base}${kept2}`.replace(/[^\0-\x7f]/gu, ""));
  const escapes = held3.has("%");
  const written5 = typeof bytes4 === "string" ? utf8(bytes4) : bytes4;
  let encoded2 = "";
  for (let at2 = 0, byte = written5[at2]; byte !== void 0; at2 += 1, byte = written5[at2]) {
    const character = String.fromCodePoint(byte);
    if (character === "%") {
      if (escapes && digit(written5[at2 + 1]) !== void 0 && digit(written5[at2 + 2]) !== void 0) {
        encoded2 += String.fromCodePoint(...written5.subarray(at2, at2 + 3));
        at2 += 2;
        continue;
      }
    } else if (held3.has(character)) {
      encoded2 += character;
      continue;
    }
    encoded2 += `%${upperHex(byte, 2)}`;
  }
  return encoded2;
}
function isSegmentValue(value) {
  return value !== "" && value !== "." && value !== "..";
}
function percentForm(bytes4) {
  return percentEncode(bytes4, "", FORM_KEPT).replaceAll("%20", "+");
}
function formFields(written5) {
  const bytes4 = typeof written5 === "string" ? utf8(written5) : written5;
  const fields2 = [];
  for (let at2 = 0; ; ) {
    const ampersand = bytes4.indexOf(38, at2);
    const end2 = ampersand === -1 ? bytes4.length : ampersand;
    const field2 = bytes4.subarray(at2, end2);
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
    at2 = end2 + 1;
  }
}
function formDecoded(part) {
  return lossy(decoded2(part, true).bytes);
}
function percentDecode(text) {
  return decoded2(typeof text === "string" ? utf8(text) : text, false).bytes;
}
function percentDecodeText(text) {
  const written5 = utf8(text);
  const { bytes: bytes4, broken } = decoded2(written5, false);
  if (broken !== void 0) {
    throw new PercentError("escape", broken);
  }
  const valid2 = validUpTo(bytes4);
  if (valid2 < bytes4.length) {
    throw new PercentError("text", writtenAt(written5, valid2));
  }
  return lossy(bytes4);
}
function writtenAt(written5, index) {
  let at2 = 0;
  for (let left = index; left > 0; left -= 1) {
    at2 += written5[at2] === 37 ? 3 : 1;
  }
  return at2;
}
function decoded2(written5, plus) {
  const bytes4 = new Uint8Array(written5.length);
  let length = 0;
  let broken;
  for (let at2 = 0; at2 < written5.length; at2 += 1) {
    const byte = Number(written5[at2]);
    const high2 = digit(written5[at2 + 1]);
    const low2 = digit(written5[at2 + 2]);
    if (byte === 37 && high2 !== void 0 && low2 !== void 0) {
      bytes4[length] = high2 * 16 + low2;
      at2 += 2;
    } else {
      if (byte === 37) {
        broken ??= at2;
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

// packages/ts/http/src/form.ts
var FORM_BYTES = 1024 * 1024;
var FORM_FIELDS = 1e3;
var FormLimits = class _FormLimits {
  #bytes;
  #fields;
  /**
   * At most `bytes` bytes of a form as it is written, and at most `fields` fields.
   *
   * @throws {RangeError} where a bound is not a whole number, or is negative
   */
  constructor(bytes4 = FORM_BYTES, fields2 = FORM_FIELDS) {
    [this.#bytes, this.#fields] = counts(bytes4, fields2);
  }
  /**
   * The same limits, reading at most `bytes` bytes of a form as it is written.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  bytes(bytes4) {
    return new _FormLimits(bytes4, this.#fields);
  }
  /**
   * The same limits, reading at most `fields` fields.
   *
   * @throws {RangeError} where it is not a whole number, or is negative
   */
  fields(fields2) {
    return new _FormLimits(this.#bytes, fields2);
  }
  /** The most bytes of a form that are read, as it is written. */
  mostBytes() {
    return this.#bytes;
  }
  /** The most fields of a form that are read. */
  mostFields() {
    return this.#fields;
  }
};
var SAYS14 = {
  too_long: "the form is longer than is read",
  too_many: "the form holds more fields than are read",
  repeated: "more than one field has the name asked for, so which is meant cannot be told"
};
var FormError = class extends Error {
  name = "FormError";
  /** The kind's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(SAYS14[kind]);
    this.kind = kind;
  }
};
var Form = class _Form {
  #held;
  /** @internal */
  constructor(held3 = []) {
    this.#held = held3;
  }
  /**
   * The fields `written` holds, a form's body or a query, read as the WHATWG URL standard reads
   * `application/x-www-form-urlencoded` within `limits`.
   *
   * @throws {FormError} `too_long` where it is longer than {@link FormLimits.mostBytes}, before
   *   anything is read, and `too_many` where it holds more fields than
   *   {@link FormLimits.mostFields}, before any is decoded
   */
  static read(written5, limits = new FormLimits()) {
    const bytes4 = typeof written5 === "string" ? utf8(written5) : written5;
    if (bytes4.length > limits.mostBytes()) {
      throw new FormError("too_long");
    }
    let fields2 = 0;
    let start = 0;
    for (let at2 = 0; at2 <= bytes4.length; at2 += 1) {
      if (at2 === bytes4.length || bytes4[at2] === 38) {
        if (at2 > start) {
          fields2 += 1;
          if (fields2 > limits.mostFields()) {
            throw new FormError("too_many");
          }
        }
        start = at2 + 1;
      }
    }
    return new _Form(
      formFields(bytes4).map(([name3, value]) => [name3, Secret.of(value)])
    );
  }
  /** Each field, its name and its value, in the order they were written. */
  fields() {
    return [...this.#held];
  }
  /** The value of each field named `name`, as it is written, in the order they were written. */
  all(name3) {
    return this.#held.filter(([given]) => given === name3).map(([, value]) => value);
  }
  /**
   * The value of the field named `name`, or nothing where no field is.
   *
   * @throws {FormError} `repeated` where more than one field is named `name`: which is meant
   *   cannot be told
   */
  get(name3) {
    const values = this.all(name3);
    if (values.length > 1) {
      throw new FormError("repeated");
    }
    return values[0];
  }
  /**
   * The first name, in the order written, that more than one field is named, or nothing where
   * each is named once: for a caller that refuses a form any field of which is given twice.
   */
  repeated() {
    return this.#held.find(
      ([name3], at2) => this.#held.slice(at2 + 1).some(([other]) => other === name3)
    )?.[0];
  }
};

// packages/ts/http/src/special.ts
var SPECIAL_USE = "special-use-domain-names 2026-12-10\nregistry 10.in-addr.arpa 16.172.in-addr.arpa 168.192.in-addr.arpa 17.172.in-addr.arpa 170.0.0.192.in-addr.arpa 171.0.0.192.in-addr.arpa 18.172.in-addr.arpa 19.172.in-addr.arpa 20.172.in-addr.arpa 21.172.in-addr.arpa 22.172.in-addr.arpa 23.172.in-addr.arpa 24.172.in-addr.arpa 25.172.in-addr.arpa 254.169.in-addr.arpa 26.172.in-addr.arpa 27.172.in-addr.arpa 28.172.in-addr.arpa 29.172.in-addr.arpa 30.172.in-addr.arpa 31.172.in-addr.arpa 6tisch.arpa 8.e.f.ip6.arpa 9.3.3.3.3.eth-addr.arpa 9.e.f.ip6.arpa a.e.f.ip6.arpa alt b.e.f.ip6.arpa eap-noob.arpa eap.arpa example example.com example.net example.org home.arpa invalid ipv4only.arpa local localhost onion resolver.arpa service.arpa test\nprivate internal\ncustomary lan localdomain\n";
var SPECIAL3 = ["registry", "private"];
var CUSTOMARY = ["customary"];
function specialUse(name3) {
  return listed2(name3, SPECIAL3);
}
function customary(name3) {
  return listed2(name3, CUSTOMARY);
}
function listed2(name3, sets, registry = SPECIAL_USE) {
  const unrooted2 = lower(trimmedEnd(name3, "."));
  const [longest] = registry.split("\n").map((line2) => line2.split(" ")).filter(([set]) => sets.includes(set)).flatMap(([, ...names2]) => names2).filter((one2) => unrooted2 === one2 || unrooted2.endsWith(`.${one2}`)).sort((one2, other) => other.length - one2.length);
  return longest;
}

// packages/ts/http/src/host.ts
var MOST_BYTES2 = MOST_HOST_BYTES;
var MOST_LABEL_BYTES = MOST_HOST_LABEL_BYTES;
var SAYS15 = {
  empty: "is empty",
  too_long: "is longer than a name is",
  empty_label: "has an empty label",
  label_too_long: "has a label longer than a label is",
  character: "holds a character other than a letter, digit, hyphen or dot",
  hyphen: "has a label that begins or ends with a hyphen",
  numeric: "ends in a number, which is read as an address"
};
var HostNameError = class extends Error {
  name = "HostNameError";
  /** The fault's name, the same in every language. */
  kind;
  /** The byte the fault is at, counted from 0 in the text's UTF-8. */
  at;
  /** @internal */
  constructor(kind, at2) {
    super(`the host name ${SAYS15[kind]}, at byte ${at2}`);
    this.kind = kind;
    this.at = at2;
  }
};
var HostName = class _HostName {
  #written;
  constructor(written5) {
    this.#written = written5;
  }
  /**
   * `text`, where it is a host name.
   *
   * @throws {HostNameError} naming the first fault from the left and the byte it is at; a text
   * longer than any name is refused by its length before it is read
   */
  static of(text) {
    const fault2 = hostNameFault(text, { rooted: true });
    if (fault2 !== void 0) {
      throw new HostNameError(fault2[0], fault2[1]);
    }
    return new _HostName(text);
  }
  /** Whether `text` is a host name. */
  static is(text) {
    try {
      _HostName.of(text);
      return true;
    } catch {
      return false;
    }
  }
  /** The name as it was written, with its root's dot where it has one. */
  toString() {
    return this.#written;
  }
  /** Whether the name is written with the dot of the root after its last label. */
  rooted() {
    return this.#written.endsWith(".");
  }
  /** The name's labels as written, from the first to the last, the root left out. */
  labels() {
    return unrooted(this.#written).split(".");
  }
  /** The form the name is compared in: in lower case, without the root's dot. */
  folded() {
    return lower(unrooted(this.#written));
  }
  /** Whether `other` names the same host: their folded forms are the same. */
  same(other) {
    return this.folded() === other.folded();
  }
  /** The special-use name this name is or is under, as `specialUse` answers it. */
  specialUse() {
    return specialUse(this.#written);
  }
  /** The customary name of a local network this name is or is under, as `customary` answers it. */
  customary() {
    return customary(this.#written);
  }
};
var numeric = isNumberLabel;
function unrooted(text) {
  return text.endsWith(".") ? text.slice(0, -1) : text;
}

// packages/ts/http/src/idempotency.ts
var IDEMPOTENCY_HEADER = "Idempotency-Key";
var MOST_KEY_BYTES2 = 255;
var SAYS16 = {
  empty: "an idempotency key is not empty",
  too_long: "an idempotency key is at most 255 bytes",
  character: 'an idempotency key is printable ASCII and spaces, with no space at an end and no `"` first'
};
var IdempotencyKeyError = class extends RefusedAt {
  name = "IdempotencyKeyError";
  /** @internal */
  constructor(kind, at2) {
    super(kind, SAYS16[kind], at2);
  }
};
var IdempotencyKey = class _IdempotencyKey {
  #key;
  constructor(key) {
    this.#key = key;
  }
  /** `key`, checked: an {@link IdempotencyKeyError} that names the byte where it goes wrong. */
  static new(key) {
    if (key === "") {
      throw new IdempotencyKeyError("empty", 0);
    }
    if (longerThan(key, MOST_KEY_BYTES2)) {
      throw new IdempotencyKeyError("too_long", MOST_KEY_BYTES2);
    }
    const refused5 = key.startsWith('"') ? 0 : unwrittenAt(key);
    if (refused5 !== void 0) {
      throw new IdempotencyKeyError("character", refused5);
    }
    return new _IdempotencyKey(key);
  }
  /**
   * A key made of sixteen `bytes` drawn at random, written as a version 4 UUID.
   *
   * @throws {RangeError} where there are not sixteen of them
   */
  static fromRandom(bytes4) {
    const drawn3 = Uint8Array.from(bytes4);
    drawn3[6] = (drawn3[6] ?? 0) & 15 | 64;
    drawn3[8] = (drawn3[8] ?? 0) & 63 | 128;
    return new _IdempotencyKey(uuidText(drawn3));
  }
  /**
   * The key `headers` carry, as a service reads it: the one `Idempotency-Key` field, bare or a
   * structured-field string; nothing where there is none, where there are two, or where it is no key.
   */
  static read(headers) {
    const sent = headers.filter(([name3]) => lower(name3) === "idempotency-key");
    const [one2] = sent;
    if (one2 === void 0 || sent.length > 1) {
      return void 0;
    }
    const value = trimmed(one2[1], " 	");
    const key = value.startsWith('"') ? unquoted(value.slice(1)) : value;
    try {
      return key === void 0 ? void 0 : _IdempotencyKey.new(key);
    } catch {
      return void 0;
    }
  }
  /** The key, as written. */
  asStr() {
    return this.#key;
  }
  /** The key as its header writes it: bare, as every service reads it. */
  toString() {
    return this.#key;
  }
  /** The key, which is no credential. */
  toJSON() {
    return this.#key;
  }
};
function unquoted(quoted2) {
  const end2 = quoted2.length - 1;
  if (quoted2.charAt(end2) !== '"') {
    return void 0;
  }
  let text = "";
  for (let at2 = 0; at2 < end2; at2++) {
    let character = quoted2.charAt(at2);
    if (character === "\\") {
      at2++;
      character = quoted2.charAt(at2);
      if (at2 === end2 || character !== '"' && character !== "\\") {
        return void 0;
      }
    } else if (character === '"') {
      return void 0;
    }
    text += character;
  }
  return text;
}
function idempotent(request, key) {
  return {
    ...replacing(request, IDEMPOTENCY_HEADER, SecretText.of(key.asStr())),
    repeatable: true
  };
}

// packages/ts/http/src/jar.ts
var SAYS17 = {
  url: "a cookie is kept for an `http` or `https` URL with a host",
  character: "a cookie holds no control character",
  too_long: "a cookie's name and value are 4096 bytes at most together",
  domain: "a cookie's domain is one the host that set it is within",
  public_suffix: "a cookie's domain is no public suffix",
  secure: "a secure cookie is set over `https`",
  overwrite: "plain `http` sets no cookie beside a secure one of its name",
  same_site: "a cookie sent from every site is secure",
  prefix: "a `__Secure-` cookie is secure, and a `__Host-` one secure, with no domain and the path `/`"
};
var CONTROL = /[^\t -~\u0080-\uffff]/;
function checkedText(name3, value, rest) {
  if ([name3, value, ...rest].some((text) => text.search(CONTROL) !== -1)) {
    throw new JarError("character");
  }
  if (utf8(name3).length + utf8(value).length > MOST_COOKIE_BYTES) {
    throw new JarError("too_long");
  }
}
function prefixHolds(lowered, secure, asHost) {
  if (lowered.startsWith("__secure-")) {
    return secure;
  }
  return asHost || !lowered.startsWith("__host-");
}
var JarError = class extends Error {
  name = "JarError";
  /** The kind's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(SAYS17[kind]);
    this.kind = kind;
  }
};
var JAR_PER_KEY = 50;
var JAR_TOTAL = 3e3;
function isSame(kept2, key, name3, hostOnly, path2) {
  return kept2.key === key && kept2.name === name3 && kept2.hostOnly === hostOnly && kept2.path === path2;
}
var Jar = class {
  #clock;
  #scope = "origin";
  #perKey = JAR_PER_KEY;
  #total = JAR_TOTAL;
  #suffixes = /* @__PURE__ */ new Set();
  #cookies = [];
  /** Counts each cookie set and each header written, which orders what happens to them. */
  #tick = 0;
  /** An empty jar that keeps cookies by origin and reads the time from `clock`. */
  constructor(clock) {
    this.#clock = clock;
  }
  /** The same, keeping cookies as `scope` says. */
  scope(scope) {
    this.#scope = scope;
    return this;
  }
  /**
   * The same, holding at most `perKey` cookies for one origin, or one domain by host, and `total` in
   * all; a `RangeError` unless both are whole numbers above 0, as the Rust crate's are.
   */
  limits(perKey, total) {
    if (![perKey, total].every((most) => Number.isSafeInteger(most) && most > 0)) {
      throw new RangeError("a jar holds a whole number of cookies above 0");
    }
    this.#perKey = perKey;
    this.#total = total;
    return this;
  }
  /**
   * The same, refusing a `Domain` that is one of `suffixes`, such as `co.uk`, unless it is the host
   * itself, beside a domain of one label, which always is one.
   */
  publicSuffixes(suffixes) {
    this.#suffixes = new Set(suffixes.map((suffix) => lower(suffix.replace(/^\./, ""))));
    return this;
  }
  /** How it keeps cookies. */
  keptBy() {
    return this.#scope;
  }
  /**
   * Every cookie `response` sets kept for `url`, the URL the request it answered was sent to; each
   * refused, with why, in the order they were sent.
   */
  store(url, response) {
    return cookiesSetBy(response).flatMap((cookie) => {
      try {
        this.set(url, cookie);
        return [];
      } catch (error) {
        return [error];
      }
    });
  }
  /**
   * `cookie` kept, as the answer to a request sent to `url` set it, in the place of one of the same
   * name, domain and path, keeping when that one was made; one that has expired takes the one it
   * names away. A `JarError` where RFC 6265bis would not keep it, and nothing held changes then.
   */
  set(url, cookie) {
    const place2 = placeOf(url);
    if (place2 === void 0) {
      throw new JarError("url");
    }
    const now = this.#clock.now().getTime();
    const name3 = cookie.name();
    const value = cookie.value().expose();
    const path2 = cookie.pathNamed() ?? defaultPath(place2.path);
    const written5 = cookie.domainNamed();
    checkedText(name3, value, written5 === void 0 ? [path2] : [path2, written5]);
    const named4 = written5 === "" ? void 0 : written5;
    const { key, domain, hostOnly } = this.#heldUnder(place2, written5);
    const byHost = this.#scope === "host";
    const secure = cookie.isSecure();
    if (secure && !place2.secure) {
      throw new JarError("secure");
    }
    this.#prune(now);
    const shadows = byHost && !place2.secure && this.#cookies.some(
      (old) => old.secure && old.name === name3 && (domainsMatch(old.domain, domain) || domainsMatch(domain, old.domain)) && pathsMatch(path2, old.path)
    );
    if (shadows) {
      throw new JarError("overwrite");
    }
    if (cookie.sameSiteNamed() === "None" && !secure) {
      throw new JarError("same_site");
    }
    const asHost = secure && named4 === void 0 && cookie.pathNamed() === "/";
    if (!prefixHolds(lower(name3), secure, asHost)) {
      throw new JarError("prefix");
    }
    const expires = expiry(cookie, now);
    const same4 = this.#cookies.find((old) => isSame(old, key, name3, hostOnly, path2));
    const tick = ++this.#tick;
    const created = same4?.created ?? tick;
    this.#cookies = this.#cookies.filter((kept2) => kept2 !== same4);
    if (expires !== void 0 && expires <= now) {
      return;
    }
    this.#cookies.push({
      key,
      name: name3,
      value: cookie.value(),
      domain,
      hostOnly,
      path: path2,
      secure,
      expires,
      created,
      used: tick
    });
    this.#bounded(key);
  }
  /**
   * The cookie of `cookie`'s name, domain and path that an answer to a request sent to `url` set,
   * let go, where the jar holds it: a session's id, which a session signed in to again lets go of.
   *
   * None of the rules `set` keeps a cookie by is asked, as a `Max-Age` of 0 would ask them: they
   * guard what is kept, and one would keep a plain cookie set over `http` beside a `Secure` one of
   * its name, which is a session's id all the same.
   *
   * @internal
   */
  letGo(url, cookie) {
    const place2 = placeOf(url);
    if (place2 === void 0) {
      return;
    }
    let held3;
    try {
      held3 = this.#heldUnder(place2, cookie.domainNamed());
    } catch {
      return;
    }
    const { key, hostOnly } = held3;
    const path2 = cookie.pathNamed() ?? defaultPath(place2.path);
    const name3 = cookie.name();
    this.#cookies = this.#cookies.filter((old) => !isSame(old, key, name3, hostOnly, path2));
  }
  /**
   * What a cookie set from `place` with the domain `written`, where it names one that is not empty,
   * is held under: what its limit is counted by, its domain, and whether it goes to that domain
   * alone. A `JarError` of the kind `public_suffix` or `domain` where the domain is not one the
   * host may set a cookie for.
   */
  #heldUnder(place2, written5) {
    const widened = this.#widened(place2.host, written5 === "" ? void 0 : written5);
    const byHost = this.#scope === "host";
    const wide = byHost ? widened : void 0;
    const domain = wide ?? place2.host;
    return { key: byHost ? domain : place2.origin, domain, hostOnly: wide === void 0 };
  }
  /**
   * The domain `named` widens a cookie set by `host` to, past the host alone: nothing for a cookie
   * that names none, or names a public suffix that is the host itself.
   */
  #widened(host2, named4) {
    if (named4 === void 0) {
      return void 0;
    }
    if (this.#public(named4)) {
      if (named4 !== host2) {
        throw new JarError("public_suffix");
      }
      return void 0;
    }
    if (!domainsMatch(host2, named4)) {
      throw new JarError("domain");
    }
    return named4;
  }
  /** Drops the cookies set or sent longest ago past what `key` and the jar may hold. */
  #bounded(key) {
    while (this.#cookies.filter((kept2) => kept2.key === key).length > this.#perKey) {
      this.#dropOldest((kept2) => kept2.key === key);
    }
    while (this.#cookies.length > this.#total) {
      this.#dropOldest(() => true);
    }
  }
  /**
   * The `Cookie` header a request to `url` carries: every cookie held for it, those of the longest
   * path first and of a path as long the one made first first, each value held as a secret.
   * Nothing where it holds none, or `url` is no `http` or `https` URL with a host. A client's every
   * request is its own, so `SameSite` and `HttpOnly` hold nothing back.
   */
  header(url) {
    const place2 = placeOf(url);
    if (place2 === void 0) {
      return void 0;
    }
    this.#prune(this.#clock.now().getTime());
    const tick = ++this.#tick;
    const sent = this.#cookies.filter((kept2) => this.#goes(kept2, place2)).sort(
      (one2, other) => utf8(other.path).length - utf8(one2.path).length || one2.created - other.created
    );
    if (sent.length === 0) {
      return void 0;
    }
    return sent.reduce((header3, kept2, at2) => {
      kept2.used = tick;
      return header3.and(`${at2 === 0 ? "" : "; "}${kept2.name}=`).andSecret(kept2.value);
    }, SecretText.empty());
  }
  /** How many cookies it holds that have not expired. */
  len() {
    this.#prune(this.#clock.now().getTime());
    return this.#cookies.length;
  }
  /** Whether it holds no cookie that has not expired. */
  isEmpty() {
    return this.len() === 0;
  }
  /** Every cookie let go, as at the end of a session. */
  clear() {
    this.#cookies = [];
  }
  /** Whether `domain` is a public suffix: one label, or one the caller named. */
  #public(domain) {
    const bare = domain.endsWith(".") ? domain.slice(0, -1) : domain;
    return !bare.includes(".") || this.#suffixes.has(bare);
  }
  /** Whether `kept` goes with a request to `place`. */
  #goes(kept2, place2) {
    return this.#reaches(kept2, place2) && pathsMatch(place2.path, kept2.path) && (place2.secure || !kept2.secure);
  }
  /** Whether `kept` is for `place`'s host, or in origin scope its origin. */
  #reaches(kept2, place2) {
    if (this.#scope === "origin") {
      return kept2.key === place2.origin;
    }
    return kept2.hostOnly ? kept2.domain === place2.host : domainsMatch(place2.host, kept2.domain);
  }
  /** Every cookie that has expired by `now` let go. */
  #prune(now) {
    this.#cookies = this.#cookies.filter(
      (kept2) => kept2.expires === void 0 || kept2.expires > now
    );
  }
  /** The cookie used longest ago of those `among` takes, and of two used at once the one made first, let go. */
  #dropOldest(among) {
    const [oldest] = this.#cookies.filter(among).sort((one2, other) => one2.used - other.used || one2.created - other.created);
    this.#cookies = this.#cookies.filter((kept2) => kept2 !== oldest);
  }
};
function placeOf(url) {
  const origin = originOf(url);
  const found = agreed(url);
  const { path: path2 } = split(url);
  return origin === void 0 || found === void 0 ? void 0 : {
    origin,
    host: lower(found[1]),
    path: path2 === "" ? "/" : path2,
    secure: found[0] === "https"
  };
}
function expiry(cookie, now) {
  const after2 = (seconds3) => Math.min(now + seconds3 * 1e3, LATEST_TIMESTAMP_MILLIS);
  const maxAge = cookie.maxAgeSeconds();
  const expires = cookie.expiresAt();
  if (maxAge !== void 0) {
    return after2(Math.min(maxAge, MOST_MAX_AGE));
  }
  return expires === void 0 ? void 0 : Math.min(expires * 1e3, after2(MOST_MAX_AGE));
}
function defaultPath(path2) {
  const at2 = path2.lastIndexOf("/");
  return at2 <= 0 ? "/" : path2.slice(0, at2);
}
function pathsMatch(path2, below) {
  if (!path2.startsWith(below)) {
    return false;
  }
  const rest = path2.slice(below.length);
  return rest === "" || below.endsWith("/") || rest.startsWith("/");
}
function domainsMatch(host2, domain) {
  return host2 === domain || !isAddress(host2) && host2.endsWith(`.${domain}`);
}
function isAddress(host2) {
  const bare = host2.endsWith(".") ? host2.slice(0, -1) : host2;
  return host2.startsWith("[") || numeric(bare.slice(bare.lastIndexOf(".") + 1));
}

// packages/ts/http/src/poll.ts
function conditions(etag, lastModified) {
  const carried3 = (name3, validator) => [
    name3,
    validator === void 0 || unwritable(name3, validator) !== void 0 ? void 0 : validator
  ];
  return [carried3("If-None-Match", etag), carried3("If-Modified-Since", lastModified)];
}
var Validators = class _Validators {
  /** The `ETag`, where there is one. */
  etag;
  /** The `Last-Modified`, where there is one. */
  lastModified;
  /**
   * `etag` and `lastModified`, each where an earlier answer gave it, as the caller kept them, and
   * where a request can carry it back, as {@link Validators.of} keeps them: a cursor made again
   * from what a caller stored asks as the one it was stored from did.
   */
  constructor(etag, lastModified) {
    const [[, kept2], [, modified]] = conditions(etag, lastModified);
    this.etag = kept2;
    this.lastModified = modified;
  }
  /**
   * The validators `response` carries, each where a request can carry it back: a server that
   * answers an `ETag` past ASCII, as RFC 9110's grammar of one lets it, would otherwise make every
   * request asked with it one that no client sends, where without it the request asks for the
   * answer whatever it is.
   */
  static of(response) {
    return new _Validators(headerOf(response, "etag"), headerOf(response, "last-modified"));
  }
  /**
   * `request`, asking only for what changed since these, as the Rust crate's `conditional` asks:
   * each a header can carry, and nothing else.
   */
  asked(request) {
    let asked2 = request;
    for (const [name3, value] of conditions(this.etag, this.lastModified)) {
      if (value !== void 0) {
        asked2 = withHeader(asked2, name3, SecretText.of(value));
      }
    }
    return asked2;
  }
};
var Stamped = class _Stamped {
  /** Its id. */
  id;
  /** When it was made or last changed, in nanoseconds since 1970, where the page says. */
  at;
  /** The item `id`, made or last changed `at`, in nanoseconds since 1970, where the page says. */
  constructor(id, at2) {
    this.id = id;
    this.at = at2;
  }
  /**
   * The item `id`, made or last changed when `at` says, read as an RFC 3339 timestamp, as an API
   * writes one: no time where it names none, so an item whose time cannot be read is weighed by
   * its id.
   */
  static written(id, at2) {
    return new _Stamped(id, timestamp(at2));
  }
};
inspectedAs(Stamped, "Stamped", (stamped2) => ({ at: stamped2.at }));
var Cursor = class {
  /** The validators the server last answered with. */
  validators;
  /** When the newest item the poll read was made or last changed, in nanoseconds since 1970. */
  mark;
  /** The ids seen, the newest first. */
  seen;
  constructor(validators = new Validators(), mark, seen = []) {
    this.validators = validators;
    this.mark = mark;
    this.seen = seen;
  }
  /** `request` for the first page, asking only for what changed since the poll before. */
  asked(request) {
    return this.validators.asked(request);
  }
  /**
   * Whether the poll before had read `item`: it was made or last changed before the mark, or at
   * the mark with an id seen, as an item made in the second of the last one read is stamped alike
   * where a service writes whole seconds; or, where the item or the cursor has no time to compare,
   * its id is one seen.
   *
   * An item changed after the mark is new whatever its id, as a poll answers what changed: a caller
   * that announces an item once for each of its states keeps its own record of what it announced.
   */
  knows(item) {
    if (item.at !== void 0 && this.mark !== void 0) {
      if (item.at < this.mark) {
        return true;
      }
      if (item.at > this.mark) {
        return false;
      }
    }
    return this.seen.includes(item.id);
  }
  /** Whether a poll reads past the first page: not where the cursor has read nothing to reach. */
  readsBack() {
    return this.mark !== void 0 || this.seen.length > 0;
  }
};
inspectedAs(Cursor, "Cursor", (cursor) => ({
  validators: cursor.validators,
  mark: cursor.mark,
  seen: cursor.seen.length
}));
var Polled = class {
  #items;
  #cursor;
  #cut;
  #changed;
  /** @internal */
  constructor(items, cursor, cut2, changed2) {
    this.#items = items;
    this.#cursor = cursor;
    this.#cut = cut2;
    this.#changed = changed2;
  }
  /**
   * The items, as the flow that made it chose them: those the poll before had not read, each
   * once, or every item the pages listed, as that flow says.
   */
  items() {
    return this.#items;
  }
  /** The cursor the next poll reads with, which the caller keeps by its parts. */
  cursor() {
    return this.#cursor;
  }
  /**
   * Whether the read stopped before it reached what the poll before had read, as
   * {@link ReadBack.cut} says: items made or changed between the two were not read, and the next
   * poll does not read them either, unless a later page was no success, which keeps the cursor.
   */
  cut() {
    return this.#cut;
  }
  /** Whether the listing changed since the poll before: not where its first page answered that nothing did. */
  changed() {
    return this.#changed;
  }
};
var ReadBack = class _ReadBack {
  #before;
  #most;
  #pages = 0;
  #first = "unread";
  #validators = new Validators();
  #newest;
  /** The ids of the items stamped with the newest time, which the next cursor keeps whatever it remembers. */
  #atNewest = [];
  /** The ids listed, in the order the pages listed them, each once. */
  #ids = /* @__PURE__ */ new Set();
  /** The ids of the items found fresh to this poll. */
  #found = /* @__PURE__ */ new Set();
  #onward = false;
  /** Where it stops reading on. */
  #until = "reached";
  #cut = false;
  /** Whether a later page was no success, which leaves what lies past it unread. */
  #failed = false;
  /**
   * The read of a listing after the poll that left `before`, reading at most `mostPages`: one
   * where it is none.
   *
   * @throws {RangeError} where `mostPages` is no count
   */
  constructor(before, mostPages) {
    this.#before = before;
    this.#most = Math.max(counted(mostPages, "the most pages"), 1);
  }
  /**
   * The read of a listing in whatever order it is listed, after the poll that left `before`: every
   * page, up to `mostPages`, the first among them and one where it is none, whatever a page holds.
   *
   * Where a listing is not ordered by time, newest first, an item the poll before had read says
   * nothing of those listed after it, and a first page that nothing changed on says nothing of the
   * pages after it. So the read goes on to the listing's end, and is cut where the most pages stop
   * it before, and {@link asked} writes the first request with no validators. A listing held to
   * what changed since the mark that is ordered by time after all costs at most a page more so, and
   * an item at the mark's time listed past one at it that was read is found. A first poll reads
   * every page it may as well: the next poll finds what is fresh on each by the ids this one read
   * there, and would otherwise find every item past the first page fresh.
   *
   * The next cursor keeps the first page's validators all the same, as they are harmless to a read
   * that never asks with them. A caller whose listing's first page does say whether anything
   * changed, as a listing held to what changed since the mark says where it is ordered by time,
   * asks for it with the cursor's own {@link Cursor.asked}, and an answer that nothing changed ends
   * the read, as it ends any.
   *
   * @throws {RangeError} where `mostPages` is no count
   */
  static whole(before, mostPages) {
    const read5 = new _ReadBack(before, mostPages);
    read5.#until = "end";
    return read5;
  }
  /**
   * `request` for the first page, asking only for what changed since the poll before, or as it is
   * where the read is whole.
   */
  asked(request) {
    return this.#until === "end" ? request : this.#before.asked(request);
  }
  /**
   * Weighs the page `response` answered, which lists `items`, and says whether to read the page
   * after it: where the poll before read something, while no item the page lists is one it had
   * read, or, where the read is whole, whatever the page lists. A first page that answers that
   * nothing changed ends the read, the cursor kept as it was. A page that is no success ends it
   * too, its items passed over; a later one cuts it, as what lies past it is left unread.
   */
  page(response, items) {
    const first2 = this.#first === "unread";
    this.#pages += 1;
    this.#onward = false;
    if (first2 && response.status === 304) {
      this.#first = "unchanged";
      return false;
    }
    if (!succeeded(response)) {
      if (first2) {
        this.#first = "refused";
      } else {
        this.#failed = true;
        this.#cut = true;
      }
      return false;
    }
    if (first2) {
      this.#first = "listed";
      this.#validators = Validators.of(response);
    }
    for (const { id, at: at2 } of items) {
      this.#date(id, at2);
      this.#ids.add(id);
    }
    this.#onward = this.#until === "end" || this.#before.readsBack() && !items.some((item) => this.#before.knows(item));
    return this.#onward;
  }
  /**
   * Whether `item`, which a page this read weighed lists, is fresh to this poll: one the poll
   * before had not read, and the first time this read is asked of it. An item that moved from one
   * page to the next while they were read is listed twice, and is fresh once.
   */
  fresh(item) {
    if (this.#before.knows(item) || this.#found.has(item.id)) {
      return false;
    }
    this.#found.add(item.id);
    return true;
  }
  /** Whether a page this read weighed listed an item of the id `id`. */
  listed(id) {
    return this.#ids.has(id);
  }
  /**
   * Cuts the read, where the caller finds that nothing proves it reached what the poll before had
   * read, though a page held an item it had: a commit found that names a parent the read neither
   * listed nor had read before, as a merge of commits dated before the head read names one, where a
   * forge lists commits by their dates.
   */
  cutShort() {
    this.#cut = true;
  }
  /** Keeps `at` where it is the newest time read, and `id` where it is stamped with the newest time. */
  #date(id, at2) {
    if (at2 === void 0) {
      return;
    }
    if (this.#newest === void 0 || at2 > this.#newest) {
      this.#newest = at2;
      this.#atNewest = [];
    }
    if (at2 === this.#newest) {
      this.#atNewest.push(id);
    }
  }
  /**
   * What to ask for after the page last weighed, where the read goes on: `after`'s page while fewer
   * than the most pages are read. Nothing where the last page said not to read on, where the
   * listing ends, or where the read is cut, at the most pages or at a page the caller does not
   * follow.
   */
  onward(after2) {
    if (!this.#onward) {
      return void 0;
    }
    this.#onward = false;
    if (after2 === "end") {
      return void 0;
    }
    if (after2 !== "unfollowed" && this.#pages < this.#most) {
      return after2.page;
    }
    this.#cut = true;
    return void 0;
  }
  /** How many pages were weighed. */
  get pages() {
    return this.#pages;
  }
  /** Whether the listing changed since the poll before: its first page is no answer that nothing did. */
  get changed() {
    return this.#first !== "unchanged";
  }
  /**
   * Whether it stopped before it reached what the poll before had read: at the most pages it
   * reads, or at a next page the caller does not follow, while the last page it read held nothing
   * the poll before had read, or before the listing's end where it is whole; at a later page that
   * was no success; or where the caller cut it short.
   */
  get cut() {
    return this.#cut;
  }
  /** When the newest item the pages read list was made or last changed, where one says. */
  get newest() {
    return this.#newest;
  }
  /**
   * The cursor the next poll reads with, remembering the newest `remembered` ids, enough to cover
   * any one poll: the validators of the first page, the newest item's time, or the mark before
   * where no item said one, and the ids of the items at that time, then each id listed, in the
   * order the pages listed them, then those seen before, each once. The ids at the newest time are
   * kept even past `remembered`, since an item made later in that time is told from them by its id
   * alone. A read whole of a listing whose items have no time tells what is fresh by the ids alone,
   * so there `remembered` must cover the most pages times the items a page lists: an id dropped
   * past it is found again.
   *
   * Where the listing did not change, or its first page was no listing, the cursor as it was. So
   * too where a later page was no success: the items on it and past it are unread, and the next
   * poll reaches them only by a cursor that does not pass them. The first page's validators would
   * answer that nothing changed, the newest time would say they were read, and the ids read would
   * stop the next read at the pages this one read, before the one that failed. The next poll reads
   * those pages again, and gets on as far as the service lets it.
   *
   * @throws {RangeError} where `remembered` is no count
   */
  cursor(remembered) {
    counted(remembered, "the number of ids remembered");
    if (this.#first !== "listed" || this.#failed) {
      return this.#before;
    }
    const atNewest = new Set(this.#atNewest);
    const seen = /* @__PURE__ */ new Set([...atNewest, ...this.#ids, ...this.#before.seen]);
    return new Cursor(
      this.#validators,
      this.#newest ?? this.#before.mark,
      [...seen].slice(0, Math.max(remembered, atNewest.size))
    );
  }
  /**
   * What the poll found: `items`, the next cursor, remembering the newest `remembered` ids as
   * {@link cursor} does, and how the read went.
   *
   * @throws {RangeError} where `remembered` is no count
   */
  polled(items, remembered) {
    return new Polled(items, this.cursor(remembered), this.#cut, this.changed);
  }
};

// packages/ts/http/src/local.ts
var HTTP_PORT = 80;
var HTTPS_PORT = 443;
var SCHEME_PORTS = /* @__PURE__ */ new Map([
  ["http", HTTP_PORT],
  ["https", HTTPS_PORT]
]);
var SAYS18 = {
  host: "the request's Host names no host this listens as, at its port",
  origin: "the request's Origin names no origin this listens at"
};
var NotHere = class extends Error {
  name = "NotHere";
  /** The kind's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(SAYS18[kind]);
    this.kind = kind;
  }
};
var Listening = class _Listening {
  #port;
  #encrypted;
  #beyond;
  #names;
  constructor(port, encrypted, beyond, names2) {
    this.#port = port;
    this.#encrypted = encrypted;
    this.#beyond = beyond;
    this.#names = names2;
  }
  /**
   * Listening on this machine and nowhere else, at `port`, over plain HTTP.
   *
   * @throws {RangeError} where `port` is no port of 16 bits
   */
  static here(port) {
    if (!Number.isInteger(port) || port < 0 || port > 65535) {
      throw new RangeError(`${port} is no port`);
    }
    return new _Listening(port, false, false, []);
  }
  /** Served over TLS, so that a `Host` naming no port names 443. */
  encrypted() {
    return new _Listening(this.#port, true, this.#beyond, this.#names);
  }
  /** Offered past this machine, so that a host written as an address answers too. */
  beyond() {
    return new _Listening(this.#port, this.#encrypted, true, this.#names);
  }
  /** Answering to `name` too, compared without regard to case or the dot of the root. */
  named(name3) {
    return new _Listening(this.#port, this.#encrypted, this.#beyond, [...this.#names, name3]);
  }
  /** The port it listens on. */
  port() {
    return this.#port;
  }
  /**
   * Whether a request with `headers` says it came to where this listens, as the Rust crate's
   * `Listening::admits` holds it: one `Host`, naming a name it answers to at its port, and at
   * most one `Origin`, `http` or `https` and nothing but the scheme and the authority, naming the
   * same. A `Host` with no port names the port of the scheme this is served over, and an
   * `Origin` with none the port of its own scheme. `Origin: null` names nowhere.
   *
   * @throws {NotHere} `host` where the `Host` is missing, sent twice or names elsewhere, and
   *   `origin` where the `Origin` is sent twice, cannot be read or names elsewhere; the `Host` is
   *   read first
   */
  admits(headers) {
    const hosts = headerValues(headers, "host");
    const [host2] = hosts;
    const fallback = this.#encrypted ? HTTPS_PORT : HTTP_PORT;
    if (host2 === void 0 || hosts.length > 1 || !this.#answers(host2, fallback)) {
      throw new NotHere("host");
    }
    const origins = headerValues(headers, "origin");
    const [origin] = origins;
    if (origin !== void 0 && (origins.length > 1 || !this.#answersOrigin(origin))) {
      throw new NotHere("origin");
    }
  }
  /** Whether `origin` is `http://` or `https://`, in any case, and an authority this answers at. */
  #answersOrigin(origin) {
    const parts2 = cut(origin, "://");
    if (parts2 === void 0) {
      return false;
    }
    const [scheme2, authority2] = parts2;
    const fallback = SCHEME_PORTS.get(lower(scheme2));
    return fallback !== void 0 && !/[/?#@]/.test(authority2) && this.#answers(authority2, fallback);
  }
  /** Whether `authority` names a host this answers to, at its port, a missing one `fallback`. */
  #answers(authority2, fallback) {
    let host2;
    let port;
    try {
      [host2, port] = hostAndPort(authority2);
    } catch {
      return false;
    }
    if ((port ?? fallback) !== this.#port) {
      return false;
    }
    const bracketed2 = host2.startsWith("[");
    const address = addressOf(bracketed2 ? host2.slice(1, -1) : host2);
    if (bracketed2 && address?.version() !== 6) {
      return false;
    }
    if (address !== void 0) {
      return this.#beyond || isLoopback(address);
    }
    const name3 = nameOf2(host2);
    return name3 !== void 0 && this.#answersTo(name3);
  }
  /** Whether `name` is loopback's or one this was given. */
  #answersTo(name3) {
    const folded2 = name3.folded();
    return folded2 === "localhost" || folded2.endsWith(".localhost") || this.#names.some((named4) => named4.same(name3));
  }
};
function addressOf(text) {
  try {
    return Address.read(text);
  } catch {
    return void 0;
  }
}
function nameOf2(text) {
  try {
    return HostName.of(text);
  } catch {
    return void 0;
  }
}
function isLoopback(address) {
  const unmapped = address.unmapped();
  const bytes4 = unmapped.bytes();
  return unmapped.version() === 4 ? bytes4[0] === 127 : bytes4.every((byte, at2) => byte === (at2 === 15 ? 1 : 0));
}

// packages/ts/http/src/session.ts
var SIGNED_OUT = 401;
var HANDED = 409;
var SAYS19 = {
  refused: "the service refused to sign in",
  unopened: "the service opened no session"
};
var SessionError = class extends Error {
  name = "SessionError";
  /** The kind's name, the same in every language. */
  kind;
  /** The status of the answer that opened no session. */
  status;
  /** @internal */
  constructor(kind, status) {
    super(`${SAYS19[kind]}: it answered ${String(status)}`);
    this.kind = kind;
    this.status = status;
  }
};
var Session = class _Session {
  #jar;
  /** The request that signs in, or nothing where the answer that refuses a request hands it. */
  #signIn;
  #carrying;
  #refused;
  /** The header the session is carried in and its value, where it is carried in one. */
  #token;
  /**
   * Whether it was opened and not refused since: a session signed in to is opened before a
   * request is sent where it is not.
   */
  #open = false;
  /**
   * Which opening it is at, a new one each time it is opened, so a flow refused for a session that
   * another flow opened again in the meantime sends its request again carrying that one, and does
   * not open it once more.
   */
  #opened = {};
  /**
   * The cookies the sign-in that opened it set, which the jar kept: the session's id, let go when
   * it is signed in to again.
   */
  #signed = [];
  constructor(jar, signIn, refused5, carrying2) {
    this.#jar = jar;
    this.#signIn = signIn;
    this.#refused = refused5;
    this.#carrying = carrying2;
  }
  /**
   * A session signed in to by `signIn`, a request sent before the first request and again once
   * one is refused with `SIGNED_OUT`, carried in the cookies its answer sets, which `jar` keeps.
   * The request is the caller's, and carries whatever signs in: a form's body sealed with the
   * password, or an `Authorization` header.
   */
  static signingIn(jar, signIn) {
    return new _Session(jar, signIn, SIGNED_OUT, { by: "cookies" });
  }
  /**
   * A session the service hands in the header `header` of an answer that refuses a request with
   * `HANDED`, carried in the same header; the first request is sent with none, as no session is
   * known before the service names one. Every cookie the service sets is kept in `jar` and
   * carried as well.
   */
  static handed(jar, header3) {
    return new _Session(jar, void 0, HANDED, { by: "header", header: header3, read: void 0 });
  }
  /**
   * The session carried in the header `header`, read from the same header of the answer that
   * opens it, and no longer in cookies alone.
   */
  carriedIn(header3) {
    this.#carrying = { by: "header", header: header3, read: void 0 };
    return this;
  }
  /**
   * The session carried in the header `header`, read from the answer that opens it by `read`: a
   * token a sign-in answers with in its body, written as the header is sent, such as `Bearer` and
   * the token.
   */
  readBy(header3, read5) {
    this.#carrying = { by: "header", header: header3, read: read5 };
    return this;
  }
  /**
   * The session taken for refused where a request is answered with `status`, in place of
   * `SIGNED_OUT` for a sign-in or `HANDED` for a session handed in a header: a service that
   * refuses an expired session with `403`, or `419`.
   */
  refusedWith(status) {
    this.#refused = status;
    return this;
  }
  /**
   * The jar that keeps the cookies the service sets: a client that reads one, or signs out by
   * clearing it, reaches it here.
   */
  jar() {
    return this.#jar;
  }
  /** Whether the session is open: signed in to, or handed, and not refused since. */
  isOpen() {
    return this.#open;
  }
  /**
   * The session forgotten, so the next request opens it again: a client that signs out, or holds
   * a session it knows to be spent.
   *
   * Its token goes, and the cookies its sign-in set are let go from the jar, whatever value a later
   * answer gave them: neither the next sign-in nor any request after it carries the session it
   * replaces. Every other cookie is the jar's to clear.
   */
  forget() {
    this.#token = void 0;
    this.#open = false;
    const signed4 = this.#signed;
    this.#signed = [];
    const url = this.#signIn?.url.expose();
    if (url !== void 0) {
      for (const cookie of signed4) {
        this.#jar.letGo(url, cookie);
      }
    }
  }
  /**
   * How it is opened, what carries it, the status taken for refused and whether it is open, and
   * not its token or its cookies: what a log of it shows.
   */
  toJSON() {
    return {
      opening: this.#signIn === void 0 ? "handed" : "sign in",
      carried: this.#carrying.by === "cookies" ? "cookies" : this.#carrying.header,
      refused: this.#refused,
      open: this.#open
    };
  }
  /**
   * `flow`, each request it asks for carrying the session, and sent once more where it is refused
   * for it after the session is opened again.
   *
   * A request is sent again once at most: the answer to the second sending is the flow's,
   * whatever it is, so a session that cannot be opened again is read by the flow as the service's
   * refusal. Where a sign-in is refused, or the answer that opens a session holds none, the
   * flow's `answer` throws a `SessionError`.
   */
  signed(flow) {
    let state = { at: "idle" };
    const sending = (request, again) => {
      state = { at: "sending", request, opened: this.#opened, again };
      return this.#carry(request);
    };
    const begin = (request, again) => {
      const signIn = this.#signIn;
      if (signIn !== void 0 && !this.#open) {
        state = { at: "signing in", signIn, pending: request, again };
        return this.#carry(signIn);
      }
      return sending(request, again);
    };
    const passed = (response) => {
      const step2 = flow.answer(response);
      return step2.act === "send" ? { act: "send", request: begin(step2.request, false) } : step2;
    };
    return {
      start: () => begin(flow.start(), false),
      answer: (response) => {
        const was = state;
        state = { at: "idle" };
        switch (was.at) {
          case "signing in": {
            const kept2 = this.#keep(was.signIn, response);
            if (!succeeded(response)) {
              throw new SessionError("refused", response.status);
            }
            this.#openedBy(response, kept2);
            return { act: "send", request: sending(was.pending, was.again) };
          }
          case "sending": {
            this.#keep(was.request, response);
            if (response.status !== this.#refused || was.again) {
              return passed(response);
            }
            if (this.#opened !== was.opened) {
              return { act: "send", request: sending(was.request, true) };
            }
            if (this.#signIn !== void 0) {
              this.forget();
              return { act: "send", request: begin(was.request, true) };
            }
            this.#openedBy(response, []);
            return { act: "send", request: sending(was.request, true) };
          }
          case "idle":
            return passed(response);
        }
      }
    };
  }
  /**
   * `request` carrying the session: the jar's cookies for its URL, in the place of any `Cookie`
   * it carried, and the token in its header.
   */
  #carry(request) {
    const cookies = this.#jar.header(request.url.expose());
    let carried3 = cookies === void 0 ? request : replacing(request, "Cookie", cookies);
    const token2 = this.#token;
    if (token2 !== void 0) {
      carried3 = replacing(carried3, ...token2);
    }
    return carried3;
  }
  /** Every cookie `response` sets kept for the URL `request` was sent to, and those the jar kept. */
  #keep(request, response) {
    const url = request.url.expose();
    return cookiesSetBy(response).filter((cookie) => {
      try {
        this.#jar.set(url, cookie);
        return true;
      } catch {
        return false;
      }
    });
  }
  /**
   * The session `response` opens, kept: the token it holds, read as the session is carried, or a
   * cookie the jar kept where it rides in cookies. `kept` are the cookies of it the jar kept: those
   * a sign-in set, and none where a refusal hands the session.
   *
   * @throws {SessionError} of kind `unopened` where it holds none
   */
  #openedBy(response, kept2) {
    const carrying2 = this.#carrying;
    if (carrying2.by === "cookies") {
      if (kept2.length === 0) {
        throw new SessionError("unopened", response.status);
      }
      this.#token = void 0;
    } else {
      const { header: header3, read: read5 } = carrying2;
      const token2 = read5 === void 0 ? secretHeader(response, header3) : read5(response);
      if (token2 === void 0) {
        throw new SessionError("unopened", response.status);
      }
      this.#token = [header3, token2];
    }
    this.#open = true;
    this.#opened = {};
    this.#signed = kept2;
  }
};
inspectedAs(Session, "Session", (session) => session.toJSON());
function secretHeader(response, name3) {
  const value = headerOf(response, name3);
  return value === void 0 ? void 0 : SecretText.of(Secret.of(value));
}

// packages/ts/http/src/proxy.ts
var HOP_BY_HOP = [
  "connection",
  "keep-alive",
  "proxy-authenticate",
  "proxy-authorization",
  "proxy-connection",
  "te",
  "trailer",
  "transfer-encoding",
  "upgrade"
];
function clientAt(address) {
  return { address, proto: void 0, host: void 0 };
}
function forwardedClient(peer, headers, forwarding, trusted) {
  const isTrusted = (address) => trusted.some((range) => range.contains(address));
  const client = clientAt(peer.unmapped());
  if (!isTrusted(client.address)) {
    return client;
  }
  return walked(client, hopsIn(headers, forwarding).reverse(), isTrusted);
}
function hopsIn(headers, forwarding) {
  const wanted = lower(forwarding);
  const hops = [];
  for (const [name3, value] of headers) {
    if (lower(name3) !== wanted) {
      continue;
    }
    if (forwarding === "Forwarded") {
      forwarded(value, hops);
    } else {
      forwardedFor(value, hops);
    }
  }
  return hops;
}
function walked(client, hops, isTrusted) {
  let told2 = client;
  for (const hop of hops) {
    if (hop === void 0) {
      break;
    }
    told2 = hop;
    if (!isTrusted(hop.address)) {
      break;
    }
  }
  return told2;
}
function forwardedFor(field2, hops) {
  for (const entry of field2.split(",")) {
    const kept2 = trimmed(entry, " 	");
    if (kept2 !== "") {
      const address = listed3(kept2);
      hops.push(address === void 0 ? void 0 : clientAt(address));
    }
  }
}
function endToEnd(headers) {
  const dropped = new Set(HOP_BY_HOP);
  for (const [name3, value] of headers) {
    if (lower(name3) === "connection") {
      for (const listed5 of value.split(",")) {
        const token2 = lower(trimmed(listed5, " 	"));
        if (isToken(token2)) {
          dropped.add(token2);
        }
      }
    }
  }
  return headers.filter(([name3]) => !dropped.has(lower(name3)));
}
function forwarded(field2, hops) {
  let at2 = 0;
  for (; ; ) {
    at2 = past(field2, at2);
    if (at2 >= field2.length) {
      return;
    }
    if (field2[at2] === ",") {
      at2 += 1;
      continue;
    }
    const read5 = element(field2, at2);
    const end2 = read5 === void 0 ? at2 : past(field2, read5[1]);
    if (read5 !== void 0 && (end2 >= field2.length || field2[end2] === ",")) {
      hops.push(read5[0]);
      at2 = end2;
    } else {
      hops.push(void 0);
      at2 = pastElement(field2, at2);
    }
  }
}
function past(field2, at2) {
  let end2 = at2;
  while (field2[end2] === " " || field2[end2] === "	") {
    end2 += 1;
  }
  return end2;
}
function element(field2, start) {
  const named4 = /* @__PURE__ */ new Set();
  const said = { node: void 0, proto: void 0, host: void 0 };
  let at2 = start;
  for (; ; ) {
    if (!endsPair(field2[at2])) {
      const pair = pairAt(field2, at2);
      if (pair === void 0 || named4.has(pair[0]) || !heard(said, pair[0], pair[1])) {
        return void 0;
      }
      named4.add(pair[0]);
      at2 = pair[2];
    }
    if (field2[at2] !== ";") {
      break;
    }
    at2 += 1;
  }
  const address = said.node === void 0 ? void 0 : nodeAddress(said.node, true);
  return address === void 0 ? void 0 : [{ address, proto: said.proto, host: said.host }, at2];
}
function endsPair(next) {
  return next === void 0 || next === ";" || next === "," || next === " " || next === "	";
}
function pairAt(field2, at2) {
  const token2 = tokenAt(field2, at2);
  if (token2 === void 0 || field2[token2[1]] !== "=") {
    return void 0;
  }
  const value = field2[token2[1] + 1] === '"' ? quotedAt(field2, token2[1] + 2) : tokenAt(field2, token2[1] + 1);
  return value === void 0 ? void 0 : [lower(token2[0]), value[0], value[1]];
}
function heard(said, name3, value) {
  switch (name3) {
    case "for":
      said.node = value;
      return true;
    case "proto":
      said.proto = scheme(value);
      return said.proto !== void 0;
    case "host":
      said.host = authority(value);
      return said.host !== void 0;
    default:
      return true;
  }
}
function pastElement(field2, start) {
  let quoted2 = false;
  for (let at2 = start; ; at2 += 1) {
    const character = field2[at2];
    if (character === void 0) {
      return field2.length;
    }
    if (character === "\\" && quoted2) {
      at2 += 1;
    } else if (character === '"') {
      quoted2 = !quoted2;
    } else if (character === "," && !quoted2) {
      return at2;
    }
  }
}
function listed3(entry) {
  return addressOf(entry)?.unmapped() ?? nodeAddress(entry, false);
}
function nodeAddress(text, obfuscated) {
  let inner;
  let after2;
  let family;
  if (text.startsWith("[")) {
    const parts2 = cut(text.slice(1), "]");
    if (parts2 === void 0) {
      return void 0;
    }
    [inner, after2] = parts2;
    family = 6;
  } else {
    [inner] = text.split(":");
    after2 = text.slice(inner.length);
    family = 4;
  }
  const address = addressOf(inner);
  if (address?.version() !== family || !ported(after2, obfuscated)) {
    return void 0;
  }
  return address.unmapped();
}
function ported(after2, obfuscated) {
  if (!after2.startsWith(":")) {
    return after2 === "";
  }
  const port = after2.slice(1);
  return port.startsWith("_") ? obfuscated && /^_[A-Za-z0-9._-]+$/.test(port) : /^\d{1,5}$/.test(port);
}
function scheme(text) {
  return /^[A-Za-z][A-Za-z0-9+.-]*$/.test(text) ? lower(text) : void 0;
}
function authority(text) {
  let host2;
  try {
    [host2] = hostAndPort(text);
  } catch {
    return void 0;
  }
  const read5 = host2.startsWith("[") ? addressOf(host2.slice(1, -1))?.version() === 6 : addressOf(host2) !== void 0 || HostName.is(host2);
  return read5 ? text : void 0;
}

// packages/ts/http/src/range.ts
var MOST_RANGES = 100;
var BYTES2 = "bytes";
var SAYS20 = {
  unit: "a range is counted in bytes, and no other unit is read",
  malformed: "the range is not written as RFC 9110 writes one",
  number: "a byte of a range is past what 64 bits count",
  backwards: "a range's last byte comes before its first",
  beyond: "the whole ends before the part it is said to hold",
  too_many: "a Range names more ranges than are read"
};
var ByteRangeError = class extends RefusedAt {
  name = "ByteRangeError";
  /** @internal */
  constructor(kind, at2) {
    super(kind, SAYS20[kind], at2);
  }
};
var PART_SAYS = {
  partial: "a part came back where the whole was asked for",
  whole: "the whole came back where a part was asked for",
  unsatisfiable: "no part asked for is in the whole",
  status: "the status answers no request for bytes",
  content_range: "a partial answer has no one Content-Range that names a part",
  other_part: "the part that came back is not the part asked for"
};
function unpartial(status) {
  if (status === 200) {
    return "whole";
  }
  return status === 416 ? "unsatisfiable" : "status";
}
var PartError = class extends Error {
  name = "PartError";
  /** The kind's name, the same in every language. */
  kind;
  /** @internal */
  constructor(kind) {
    super(PART_SAYS[kind]);
    this.kind = kind;
  }
};
function position(value) {
  if (value < 0n || value > MOST_U64) {
    throw new RangeError(`${value} is no position 64 bits count`);
  }
  return value;
}
var Part = class _Part {
  #first;
  #last;
  constructor(first2, last) {
    this.#first = first2;
    this.#last = last;
  }
  /** The part from `first` to `last`; nothing where `last` comes before `first`. */
  static of(first2, last) {
    return position(last) < position(first2) ? void 0 : new _Part(first2, last);
  }
  /** Its first byte. */
  first() {
    return this.#first;
  }
  /** Its last byte. */
  last() {
    return this.#last;
  }
  /** How many bytes it is, up to what 64 bits count, as the Rust crate counts them. */
  length() {
    const span = this.#last - this.#first;
    return span === MOST_U64 ? MOST_U64 : span + 1n;
  }
};
var ByteRange = class _ByteRange {
  #first;
  #last;
  /** How many of the last bytes it asks for, where it has no first byte; 0 where it has one. */
  #suffix;
  constructor(first2, last, suffix) {
    this.#first = first2;
    this.#last = last;
    this.#suffix = suffix;
  }
  /**
   * Every byte from `first` to the end. From byte 0 it asks for the whole, which a request asks
   * for with no `Range` at all, and is answered `200`.
   */
  static startingAt(first2) {
    return new _ByteRange(position(first2), void 0, 0n);
  }
  /** The bytes from `first` to `last`, both in it; nothing where `last` comes before `first`. */
  static span(first2, last) {
    return position(last) < position(first2) ? void 0 : new _ByteRange(first2, last, 0n);
  }
  /**
   * `length` bytes from `first`, as a reader that knows how much it wants asks; nothing where
   * `length` is 0, which asks for no byte, or the last byte is past what 64 bits count.
   */
  static reading(first2, length) {
    const last = position(first2) + position(length) - 1n;
    return length === 0n || last > MOST_U64 ? void 0 : new _ByteRange(first2, last, 0n);
  }
  /** The last `length` bytes of the whole; nothing where `length` is 0, which no whole answers. */
  static suffix(length) {
    return position(length) === 0n ? void 0 : new _ByteRange(void 0, void 0, length);
  }
  /** @internal A suffix of `length` bytes, 0 among them, as a `Range` may write one. */
  static readSuffix(length) {
    return new _ByteRange(void 0, void 0, length);
  }
  /** The first byte it asks for, where it names one: none for a suffix. */
  first() {
    return this.#first;
  }
  /** The last byte it asks for, where it names one. */
  last() {
    return this.#last;
  }
  /** How many of the last bytes it asks for, where it is a suffix. */
  suffixLength() {
    return this.#first === void 0 ? this.#suffix : void 0;
  }
  /**
   * The part of a whole of `length` bytes it asks for, where any byte it asks for is there (RFC
   * 9110 §14.1.2): from its first byte to its last or the whole's, whichever comes first, or the
   * last bytes of the whole, as many as there are.
   */
  within(length) {
    if (length === 0n) {
      return void 0;
    }
    const end2 = length - 1n;
    if (this.#first === void 0) {
      const suffix = this.#suffix;
      return Part.of(length - least(suffix, length), end2);
    }
    return Part.of(this.#first, least(this.#last ?? end2, end2));
  }
  /** The range as a `Range` writes it: `0-99`, `100-` or `-500`. */
  toString() {
    return this.#first === void 0 ? `-${this.#suffix}` : `${this.#first}-${this.#last ?? ""}`;
  }
};
var ByteRanges = class _ByteRanges {
  #ranges;
  constructor(ranges) {
    this.#ranges = ranges;
  }
  /** The one range `range`. */
  static one(range) {
    return new _ByteRanges([range]);
  }
  /** `ranges`, in order; nothing where there are none, or more than {@link MOST_RANGES}. */
  static of(ranges) {
    return ranges.length === 0 || ranges.length > MOST_RANGES ? void 0 : new _ByteRanges([...ranges]);
  }
  /**
   * `field` read as a `Range`, as the Rust crate's `ByteRanges::read` reads it: `bytes=` and a list
   * of ranges, the unit in any case, each `first-last`, `first-` or `-length`, the list's commas
   * between spaces or tabs, and an empty element passed over. A {@link ByteRangeError} is at the
   * first byte of the fault; every character before it is ASCII, so its place is its byte.
   */
  static read(field2) {
    const reading = new Reader4(field2);
    reading.unit();
    reading.expect("=");
    const ranges = [];
    for (; ; ) {
      reading.space();
      if (reading.eat(",")) {
        continue;
      }
      if (reading.done()) {
        break;
      }
      if (ranges.length === MOST_RANGES) {
        throw new ByteRangeError("too_many", reading.at);
      }
      ranges.push(reading.range());
      reading.space();
      if (!reading.done()) {
        reading.expect(",");
      }
    }
    if (ranges.length === 0) {
      throw new ByteRangeError("malformed", reading.at);
    }
    return new _ByteRanges(ranges);
  }
  /** Each range, in the order it was written. */
  ranges() {
    return this.#ranges;
  }
  /**
   * How a whole of `length` bytes answers these ranges: one range of them that is there as that
   * part, `206`; the whole, `200`, where several are there, as RFC 9110 lets a server pass over a
   * `Range`; and `416` with the whole's length where none is. A whole of no bytes has no part a
   * `Content-Range` can name, so where a suffix asks for some of it the whole, empty, is answered.
   */
  answer(length) {
    const parts2 = this.#ranges.flatMap((range) => range.within(position(length)) ?? []);
    const [part] = parts2;
    if (part !== void 0) {
      return parts2.length === 1 ? { status: 206, contentRange: ContentRange.of(part, length) } : WHOLE;
    }
    const someOfNothing = this.#ranges.some((range) => (range.suffixLength() ?? 0n) > 0n);
    return someOfNothing ? WHOLE : { status: 416, contentRange: ContentRange.unsatisfied(length) };
  }
  /** The ranges as a `Range` writes them: `bytes=0-99, 200-`. */
  toString() {
    return `${BYTES2}=${this.#ranges.join(", ")}`;
  }
};
var WHOLE = { status: 200, contentRange: void 0 };
var ContentRange = class _ContentRange {
  #part;
  #complete;
  constructor(part, complete) {
    this.#part = part;
    this.#complete = complete;
  }
  /**
   * `part` of a whole of `complete` bytes, or of a whole whose length is not known; nothing where
   * the whole ends before the part does.
   */
  static of(part, complete) {
    return complete !== void 0 && position(complete) <= part.last() ? void 0 : new _ContentRange(part, complete);
  }
  /** The `Content-Range` of a `416`: a whole of `complete` bytes, which holds no part asked for. */
  static unsatisfied(complete) {
    return new _ContentRange(void 0, position(complete));
  }
  /**
   * `field` read as a `Content-Range`, as the Rust crate's `ContentRange::read` reads it: `bytes`,
   * in any case, a space, the part as `first-last` or `*`, a `/`, and the whole's length or `*`,
   * not both `*`. A {@link ByteRangeError} is at the first byte of the fault.
   */
  static read(field2) {
    const reading = new Reader4(field2);
    reading.unit();
    reading.expect(" ");
    let part;
    if (!reading.eat("*")) {
      const firstAt = reading.at;
      const first2 = reading.number();
      reading.expect("-");
      const last = reading.number();
      part = Part.of(first2, last);
      if (part === void 0) {
        throw new ByteRangeError("backwards", firstAt);
      }
    }
    reading.expect("/");
    const completeAt = reading.at;
    let range;
    if (part === void 0) {
      range = _ContentRange.unsatisfied(reading.number());
    } else {
      range = _ContentRange.of(part, reading.eat("*") ? void 0 : reading.number());
      if (range === void 0) {
        throw new ByteRangeError("beyond", completeAt);
      }
    }
    if (!reading.done()) {
      throw new ByteRangeError("malformed", reading.at);
    }
    return range;
  }
  /** The part it holds, or nothing in a `416`. */
  part() {
    return this.#part;
  }
  /** The whole's length, where it says. */
  complete() {
    return this.#complete;
  }
  /**
   * The range as a `Content-Range` writes it: `bytes 0-99/1000`, its part of a whole whose length
   * is not known with `*` for the length, or a `416`'s with `*` for the part.
   */
  toString() {
    const part = this.#part === void 0 ? "*" : `${this.#part.first()}-${this.#part.last()}`;
    return `${BYTES2} ${part}/${this.#complete ?? "*"}`;
  }
};
function rangeAnswer(method, headers, length) {
  const [field2, more] = headerValues(headers, "range");
  if (method !== "GET" || field2 === void 0 || more !== void 0) {
    return WHOLE;
  }
  let ranges;
  try {
    ranges = ByteRanges.read(field2);
  } catch {
    return WHOLE;
  }
  return ranges.answer(length);
}
function rangeReceived(asked2, response) {
  const { status } = response;
  if (asked2 === void 0) {
    if (status === 200) {
      return "whole";
    }
    throw new PartError(status === 206 ? "partial" : "status");
  }
  if (status !== 206) {
    throw new PartError(unpartial(status));
  }
  const [field2, more] = headerValues(response.headers, "content-range");
  let range;
  try {
    range = field2 === void 0 || more !== void 0 ? void 0 : ContentRange.read(field2);
  } catch {
  }
  const part = range?.part();
  if (range === void 0 || part === void 0) {
    throw new PartError("content_range");
  }
  if (!answers(asked2, part, range.complete())) {
    throw new PartError("other_part");
  }
  return range;
}
function answers(asked2, part, complete) {
  const endsTheWhole = complete === void 0 || part.last() + 1n === complete;
  const suffix = asked2.suffixLength();
  if (suffix !== void 0) {
    if (complete === void 0) {
      return false;
    }
    return endsTheWhole && part.length() === least(suffix, complete);
  }
  const first2 = asked2.first();
  const last = asked2.last();
  if (last === void 0) {
    return part.first() === first2 && endsTheWhole;
  }
  return part.first() === first2 && part.last() <= last && (part.last() === last || endsTheWhole);
}
var Reader4 = class {
  #field;
  at;
  constructor(field2) {
    this.#field = trimmedEnd(field2, " 	");
    let at2 = 0;
    while (field2[at2] === " " || field2[at2] === "	") {
      at2 += 1;
    }
    this.at = at2;
  }
  /** Whether every byte has been read. */
  done() {
    return this.at >= this.#field.length;
  }
  /** Past `char`, where it is next. */
  eat(char) {
    const next = this.#field[this.at] === char;
    if (next) {
      this.at += 1;
    }
    return next;
  }
  /** Past `char`, which must be next. */
  expect(char) {
    if (!this.eat(char)) {
      throw new ByteRangeError("malformed", this.at);
    }
  }
  /** Past any spaces and tabs. */
  space() {
    while (this.eat(" ") || this.eat("	")) {
    }
  }
  /** Past the unit, which is `bytes` in any case: another token is another unit. */
  unit() {
    const start = this.at;
    const token2 = tokenAt(this.#field, start);
    if (token2 === void 0) {
      throw new ByteRangeError("malformed", start);
    }
    this.at = token2[1];
    if (lower(token2[0]) !== BYTES2) {
      throw new ByteRangeError("unit", start);
    }
  }
  /** The decimal number next. */
  number() {
    const start = this.at;
    let end2 = start;
    while (isDigit(this.#field.charCodeAt(end2))) {
      end2 += 1;
    }
    const read5 = this.#field.slice(start, end2);
    if (read5 === "") {
      throw new ByteRangeError("malformed", start);
    }
    this.at = start + read5.length;
    const number2 = BigInt(read5);
    if (number2 > MOST_U64) {
      throw new ByteRangeError("number", start);
    }
    return number2;
  }
  /** The range of a `Range` next: `first-last`, `first-` or `-length`. */
  range() {
    const start = this.at;
    if (this.eat("-")) {
      return ByteRange.readSuffix(this.number());
    }
    const first2 = this.number();
    this.expect("-");
    if (!/\d/.test(this.#field.charAt(this.at))) {
      return ByteRange.startingAt(first2);
    }
    const range = ByteRange.span(first2, this.number());
    if (range === void 0) {
      throw new ByteRangeError("backwards", start);
    }
    return range;
  }
};

// packages/ts/http/src/target.ts
var SAYS21 = {
  too_long: "the target is longer than is read",
  not_origin: "a target is a path from the root, without a fragment",
  segment: "a target's path holds no dot segment, empty segment, `;` or encoded backslash, encoded slashes included",
  character: "a target holds only what a URL's path and query are made of",
  escape: "a `%` is not followed by two hexadecimal digits",
  control: "a target's path escapes no control character",
  needless_escape: "a target's path escapes no unreserved character and no `%`",
  text: "a segment of the target's path decodes to no UTF-8",
  trimmed: "a segment of the target's path ends in a dot or a space, encoded slashes included",
  encoded_name: "a query parameter's name holds no escape"
};
var PATH = new Set(`${UNRESERVED}!$&'()*+,;=:@/%`);
var TargetError = class extends RefusedAt {
  name = "TargetError";
  /** @internal */
  constructor(kind, at2) {
    super(kind, SAYS21[kind], at2);
  }
};
var Target = class _Target {
  /** The most bytes of a target read where the caller sets no other bound, as RFC 9112 asks. */
  static MOST_BYTES = 8e3;
  #written;
  #pathEnd;
  constructor(written5, pathEnd) {
    this.#written = written5;
    this.#pathEnd = pathEnd;
  }
  /**
   * `raw` read as a request's target, within `most` bytes: a {@link TargetError} naming the first
   * rule of the normal form it breaks, in the order {@link TargetKind} lists them, and the first
   * byte that breaks it. Every byte before that byte is ASCII, so its place is its byte.
   */
  static read(raw, most = _Target.MOST_BYTES) {
    if (longerThan(raw, most)) {
      throw new TargetError("too_long", most);
    }
    if (!raw.startsWith("/")) {
      throw new TargetError("not_origin", 0);
    }
    const hash = raw.indexOf("#");
    if (hash !== -1) {
      throw new TargetError("not_origin", utf8(raw.slice(0, hash)).length);
    }
    const ask = raw.indexOf("?");
    const target = new _Target(raw, ask === -1 ? raw.length : ask);
    target.#check();
    return target;
  }
  /** The target, as its bytes arrived. */
  asStr() {
    return this.#written;
  }
  /** The path, everything before the first `?`, as it arrived. */
  path() {
    return this.#written.slice(0, this.#pathEnd);
  }
  /** The query, everything after the first `?`, as it arrived; nothing where there is no `?`. */
  query() {
    return this.#pathEnd === this.#written.length ? void 0 : this.#written.slice(this.#pathEnd + 1);
  }
  /** Each segment of the path after its leading `/`, decoded once: a `%2F` stays inside its segment. */
  segments() {
    return this.#rawSegments().map(([, segment]) => lossy(percentDecode(segment)));
  }
  /**
   * The query's parameters in the order they came, each its name and its value where it carries
   * an `=`, as they arrived; an empty one is left out.
   */
  pairs() {
    return (this.query() ?? "").split("&").filter((pair) => pair !== "").map((pair) => {
      const equals = pair.indexOf("=");
      return equals < 0 ? [pair, void 0] : [pair.slice(0, equals), pair.slice(equals + 1)];
    });
  }
  /** The rules of the normal form after the first two, each asked in turn. */
  #check() {
    const raw = this.#written;
    const segment = segmentFault(this.path());
    if (segment !== void 0) {
      throw new TargetError("segment", segment);
    }
    for (let at2 = 0; at2 < raw.length; at2++) {
      const character = raw.charAt(at2);
      if (!PATH.has(character) && character !== "?") {
        throw new TargetError("character", at2);
      }
    }
    escapeFault(raw, this.#pathEnd);
    for (const [start, piece] of this.#rawSegments()) {
      try {
        percentDecodeText(piece);
      } catch (error) {
        throw new TargetError("text", start + error.at);
      }
    }
    for (const [start, segment2] of this.#rawSegments()) {
      if (pieces(segment2).some((piece) => /[. ]$/.test(piece))) {
        throw new TargetError("trimmed", start);
      }
    }
    const query = this.query();
    const encoded2 = query === void 0 ? void 0 : encodedName(query, this.#pathEnd + 1);
    if (encoded2 !== void 0) {
      throw new TargetError("encoded_name", encoded2);
    }
  }
  /** Each segment of the path and the byte it starts at. */
  #rawSegments() {
    let at2 = 1;
    return this.path().slice(1).split("/").map((segment) => {
      const start = at2;
      at2 += segment.length + 1;
      return [start, segment];
    });
  }
};
function pieces(segment) {
  return lossy(percentDecode(segment)).split(/[/\\]/);
}
function encodedName(query, from) {
  let at2 = from;
  for (const pair of query.split("&")) {
    if (pair.split("=")[0]?.includes("%") === true) {
      return at2;
    }
    at2 += pair.length + 1;
  }
  return void 0;
}
function segmentFault(path2) {
  let at2 = 1;
  const length = utf8(path2).length;
  for (const segment of path2.slice(1).split("/")) {
    const bytes4 = utf8(segment).length;
    const parts2 = pieces(segment);
    const parted2 = parts2.length > 1 && parts2.some((piece) => ["", ".", ".."].includes(piece));
    if (segment === "." || segment === ".." || segment === "" && at2 !== length || parted2) {
      return at2;
    }
    const semicolon = segment.indexOf(";");
    if (semicolon >= 0) {
      return at2 + utf8(segment.slice(0, semicolon)).length;
    }
    at2 += bytes4 + 1;
  }
  return void 0;
}
function escapeFault(raw, pathEnd) {
  for (const { index: at2 } of raw.slice(0, pathEnd).matchAll(/%/g)) {
    const code = escaped(raw, at2);
    const named4 = String.fromCodePoint(code);
    if (named4 === "\\") {
      throw new TargetError("segment", at2);
    }
    if (code < 32 || code === 127) {
      throw new TargetError("control", at2);
    }
    if (`${UNRESERVED}%`.includes(named4)) {
      throw new TargetError("needless_escape", at2);
    }
  }
  for (const { index: at2 } of raw.slice(pathEnd).matchAll(/%/g)) {
    escaped(raw, pathEnd + at2);
  }
}
function escaped(raw, at2) {
  const digits2 = raw.slice(at2 + 1, at2 + 3);
  if (!/[0-9A-Fa-f]{2}/.test(digits2)) {
    throw new TargetError("escape", at2);
  }
  return Number.parseInt(digits2, 16);
}

// packages/ts/http/src/refusal.ts
var NAMED2 = /* @__PURE__ */ new Map([
  [401, "unauthorized"],
  [403, "unauthorized"],
  [402, "quota"],
  [503, "overloaded"],
  [413, "too_large"],
  [404, "gone"],
  [410, "gone"],
  [408, "server_error"],
  [501, "rejected"]
]);
function refusalOf(response) {
  if (succeeded(response)) {
    return void 0;
  }
  if (rateLimited(response)) {
    return "rate_limited";
  }
  return NAMED2.get(response.status) ?? (response.status >= 500 ? "server_error" : "rejected");
}
function passes(refusal2) {
  return refusal2 === "rate_limited" || refusal2 === "overloaded" || refusal2 === "server_error";
}

// packages/ts/http/src/structured.ts
var StructuredError = class extends Error {
  name = "StructuredError";
  /** The reason's name, the same in every language. */
  kind = "malformed";
  at;
  /** @internal */
  constructor(at2) {
    super(`the field is not written as RFC 9651 writes one, at byte ${at2}`);
    this.at = at2;
  }
};
var INTEGER_DIGITS = 15;
var WHOLE_DIGITS = 12;
var FRACTION_DIGITS = 3;
var isDigit2 = (byte) => byte >= 48 && byte <= 57;
var isLower = (byte) => byte >= 97 && byte <= 122;
var isAlpha = (byte) => isLower(byte | 32);
var keyStart = (byte) => isLower(byte) || byte === 42;
var keyByte = (byte) => keyStart(byte) || isDigit2(byte) || byte === 95 || byte === 45 || byte === 46;
var tokenByte = (byte) => isAlpha(byte) || isDigit2(byte) || "!#$%&'*+-.^_`|~:/".includes(String.fromCodePoint(byte));
var base64Byte = (byte) => isAlpha(byte) || isDigit2(byte) || byte === 43 || byte === 47 || byte === 61;
function dictionary(text) {
  const reader = new Reader5(utf8(text));
  const members = /* @__PURE__ */ new Map();
  while (!reader.done()) {
    const key = reader.key();
    const member3 = reader.eat(61) ? reader.member() : { bare: { kind: "boolean", value: true }, parameters: reader.parameters() };
    members.set(key, member3);
    reader.pastComma();
  }
  return members;
}
var Reader5 = class {
  #bytes;
  #at;
  #end;
  /** A field's bytes without the spaces around it, which RFC 9651 reads past; tabs are not passed over. */
  constructor(bytes4) {
    let start = 0;
    let end2 = bytes4.length;
    while (bytes4[start] === 32) {
      start++;
    }
    while (bytes4[end2 - 1] === 32) {
      end2--;
    }
    this.#bytes = bytes4;
    this.#at = start;
    this.#end = end2;
  }
  #malformed() {
    return new StructuredError(this.#at);
  }
  done() {
    return this.#at >= this.#end;
  }
  #peek() {
    return this.done() ? void 0 : this.#bytes[this.#at];
  }
  eat(byte) {
    const found = this.#peek() === byte;
    if (found) {
      this.#at++;
    }
    return found;
  }
  /** The next byte, taken. */
  #take() {
    const byte = this.#peek();
    if (byte === void 0) {
      throw this.#malformed();
    }
    this.#at++;
    return byte;
  }
  #takeWhile(keep) {
    const start = this.#at;
    for (let byte = this.#peek(); byte !== void 0 && keep(byte); byte = this.#peek()) {
      this.#at++;
    }
    return this.#bytes.subarray(start, this.#at);
  }
  /**
   * Past the comma between two members, with the space around it, where the text does not end
   * instead; a comma with nothing after it is refused.
   */
  pastComma() {
    const space2 = (byte) => byte === 32 || byte === 9;
    this.#takeWhile(space2);
    if (this.done()) {
      return;
    }
    if (!this.eat(44)) {
      throw this.#malformed();
    }
    this.#takeWhile(space2);
    if (this.done()) {
      throw this.#malformed();
    }
  }
  /** An item or an inner list. */
  member() {
    return this.eat(40) ? this.#innerList() : this.#item();
  }
  /** An inner list, after its `(`. */
  #innerList() {
    const items = [];
    for (; ; ) {
      this.#takeWhile((byte) => byte === 32);
      if (this.eat(41)) {
        return { items, parameters: this.parameters() };
      }
      items.push(this.#item());
      const next = this.#peek();
      if (next !== 32 && next !== 41) {
        throw this.#malformed();
      }
    }
  }
  #item() {
    return { bare: this.#bare(), parameters: this.parameters() };
  }
  /** Parameters, each after a `;`. A key written again replaces the value it had where it first stood. */
  parameters() {
    const parameters = /* @__PURE__ */ new Map();
    while (this.eat(59)) {
      this.#takeWhile((byte) => byte === 32);
      const key = this.key();
      parameters.set(key, this.eat(61) ? this.#bare() : { kind: "boolean", value: true });
    }
    return parameters;
  }
  key() {
    const first2 = this.#peek();
    if (first2 === void 0 || !keyStart(first2)) {
      throw this.#malformed();
    }
    return lossy(this.#takeWhile(keyByte));
  }
  #bare() {
    const byte = this.#peek();
    if (byte === 45 || byte !== void 0 && isDigit2(byte)) {
      return this.#number();
    }
    if (byte === 34) {
      return { kind: "string", value: this.#string() };
    }
    if (byte === 42 || byte !== void 0 && isAlpha(byte)) {
      this.#at++;
      const rest = lossy(this.#takeWhile(tokenByte));
      return { kind: "token", value: String.fromCodePoint(byte) + rest };
    }
    switch (byte) {
      case 58:
        return this.#byteSequence();
      case 63:
        return this.#boolean();
      case 64:
        return this.#date();
      case 37:
        return this.#display();
      default:
        throw this.#malformed();
    }
  }
  /** An integer or a decimal. */
  #number() {
    const negative = this.eat(45);
    const first2 = this.#peek();
    if (first2 === void 0 || !isDigit2(first2)) {
      throw this.#malformed();
    }
    const whole5 = this.#takeWhile(isDigit2);
    const sign5 = negative ? -1 : 1;
    if (!this.eat(46)) {
      if (whole5.length > INTEGER_DIGITS) {
        throw this.#malformed();
      }
      return { kind: "integer", value: sign5 * digits(whole5) + 0 };
    }
    if (whole5.length > WHOLE_DIGITS) {
      throw this.#malformed();
    }
    const fraction = this.#takeWhile(isDigit2);
    if (fraction.length === 0 || fraction.length > FRACTION_DIGITS) {
      throw this.#malformed();
    }
    const thousandths = digits(whole5) * 1e3 + digits(fraction) * 10 ** (FRACTION_DIGITS - fraction.length);
    return { kind: "decimal", thousandths: sign5 * thousandths + 0 };
  }
  /** A string, from its opening quote. */
  #string() {
    this.#at++;
    let text = "";
    for (; ; ) {
      const byte = this.#take();
      if (byte === 34) {
        return text;
      }
      if (byte === 92) {
        const escaped2 = this.#take();
        if (escaped2 !== 34 && escaped2 !== 92) {
          throw this.#malformed();
        }
        text += String.fromCodePoint(escaped2);
      } else if (byte >= 32 && byte <= 126) {
        text += String.fromCodePoint(byte);
      } else {
        throw this.#malformed();
      }
    }
  }
  /** A byte sequence, from its opening colon. */
  #byteSequence() {
    this.#at++;
    const written5 = this.#takeWhile(base64Byte);
    if (!this.eat(58)) {
      throw this.#malformed();
    }
    const value = lenient(lossy(written5));
    if (value === void 0) {
      throw this.#malformed();
    }
    return { kind: "bytes", value };
  }
  #boolean() {
    this.#at++;
    const byte = this.#take();
    if (byte !== 48 && byte !== 49) {
      throw this.#malformed();
    }
    return { kind: "boolean", value: byte === 49 };
  }
  /** A date, from its `@`: an integer, and never a decimal. */
  #date() {
    this.#at++;
    const number2 = this.#number();
    if (number2.kind !== "integer") {
      throw this.#malformed();
    }
    return { kind: "date", value: number2.value };
  }
  /**
   * A display string, from its `%`: printable ASCII, and each other byte of its UTF-8 as `%` and
   * two lower-case hex digits. RFC 9651 refuses upper case, so a display string has one spelling.
   */
  #display() {
    this.#at++;
    if (!this.eat(34)) {
      throw this.#malformed();
    }
    const bytes4 = [];
    for (; ; ) {
      const byte = this.#take();
      if (byte === 34) {
        const value = textOf(Uint8Array.from(bytes4));
        if (value === void 0) {
          throw this.#malformed();
        }
        return { kind: "display", value };
      }
      if (byte === 37) {
        const high2 = lowerHex(this.#peek());
        this.#at = Math.min(this.#at + 1, this.#end);
        const low2 = lowerHex(this.#peek());
        this.#at = Math.min(this.#at + 1, this.#end);
        if (high2 === void 0 || low2 === void 0) {
          throw this.#malformed();
        }
        bytes4.push(high2 << 4 | low2);
      } else if (byte >= 32 && byte <= 126) {
        bytes4.push(byte);
      } else {
        throw this.#malformed();
      }
    }
  }
};
function digits(bytes4) {
  let sum = 0;
  for (const byte of bytes4) {
    sum = sum * 10 + (byte - 48);
  }
  return sum;
}
function lowerHex(byte) {
  if (byte === void 0) {
    return void 0;
  }
  if (isDigit2(byte)) {
    return byte - 48;
  }
  return byte >= 97 && byte <= 102 ? byte - 87 : void 0;
}
function lenient(written5) {
  const remainder = written5.length % 4;
  const cut2 = remainder === 0 ? Math.max(written5.length - 4, 0) : written5.length - remainder;
  const last = trimmedEnd(written5.slice(cut2), "=");
  const sound = !written5.slice(0, cut2).includes("=") && !last.includes("=") && (written5 === "" || last.length >= 2);
  return sound ? fromLenientBase64(written5.slice(0, cut2) + last) : void 0;
}

// packages/ts/http/src/unanswered.ts
var SAYS22 = {
  unsendable: "cannot be sent as it is written",
  refused: "may not be reached",
  unconnected: "could not be reached",
  broken: "broke off before it answered",
  timed_out: "did not answer in time"
};
var UNANSWERED = Object.freeze(Object.keys(SAYS22));
function unansweredSays(unanswered) {
  return SAYS22[unanswered];
}
function unsent(unanswered) {
  return unanswered === "unsendable" || unanswered === "refused" || unanswered === "unconnected";
}
function refusedBeforeSending(unanswered) {
  return unanswered === "unsendable" || unanswered === "refused";
}
function connected(unanswered) {
  return unanswered === "broken" || unanswered === "timed_out";
}
var HttpError = class _HttpError extends Error {
  name = "HttpError";
  /** How far the request got, which is the error's kind in every language. */
  kind;
  /** The URL that was tried, without its credentials. */
  url;
  /** The client's own account of why, without any credential it quoted. */
  reason;
  /** How many times it was tried, the first included. */
  attempts;
  /**
   * The request to `url` went `unanswered`, for the `reason` the client gives, after `attempts`.
   * Each secret of a `SecretText` URL is taken out of the URL, and out of the reason as the URL
   * spells it, as a client's account quotes the URL it failed on; a plain one is held to the
   * withholder alone, which catches a credential only where it stands where one does.
   */
  constructor(unanswered, url, reason, attempts = 1) {
    const held3 = typeof url === "string" ? SecretText.of(url) : url;
    const shown = withoutCredentials(held3.redactedWith(() => REDACTED));
    const said = withheldText(withoutSecrets(reason, held3.secrets(), () => REDACTED));
    super(`${shown} ${unansweredSays(unanswered)}: ${said}`);
    this.kind = unanswered;
    this.url = shown;
    this.reason = said;
    this.attempts = attempts;
  }
  /** The same failure, after `attempts` in all: for what asks again before it gives up. */
  after(attempts) {
    return new _HttpError(this.kind, this.url, this.reason, attempts);
  }
  /** Whether a connection was made before it failed, as {@link connected} says. */
  connected() {
    return connected(this.kind);
  }
};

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
  const refusal2 = (given) => {
    if (typeof given !== "object" && typeof given !== "function" || given === null) {
      return "what was given is no module";
    }
    const candidate = given;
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
  const taking = async (given) => {
    const call = {};
    last = call;
    let module;
    let refused5;
    try {
      module = await given;
      refused5 = refusal2(module);
    } catch {
      refused5 = "the module could not be loaded, or could not say its versions";
    }
    if (call !== last) {
      return void 0;
    }
    state = refused5 === void 0 ? { held: module } : { why: refused5 };
    return refused5 === void 0;
  };
  return {
    use: async (given) => await taking(given) ?? false,
    async require(given) {
      required2 = true;
      const used = await taking(given);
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
function translated2(error, own) {
  if (trapped(error)) {
    const fault2 = new Fault();
    return own(FAULT, fault2.message, {}) ?? fault2;
  }
  const { kind, message, detail } = Object(error);
  if (typeof kind !== "string") {
    return error;
  }
  const said = String(message);
  return kind === "request" ? new TypeError(said) : own(kind, said, { ...detail }) ?? error;
}
function through(call, own) {
  try {
    return call();
  } catch (error) {
    throw translated2(error, own);
  }
}

// packages/ts/webhook/src/index.ts
var src_exports6 = {};
__export(src_exports6, {
  BOT_FRAMEWORK_CLOUDS: () => BOT_FRAMEWORK_CLOUDS,
  BOT_FRAMEWORK_LEEWAY: () => BOT_FRAMEWORK_LEEWAY,
  BotFrameworkEndorsement: () => BotFrameworkEndorsement,
  IdToken: () => IdToken,
  MOST_SIGNATURES: () => MOST_SIGNATURES,
  MOST_TOLERANCE: () => MOST_TOLERANCE,
  ModuleRequired: () => ModuleRequired,
  PrivateKey: () => PrivateKey2,
  Refused: () => Refused2,
  SERVICE_URL: () => SERVICE_URL,
  TOKEN_ALGORITHMS: () => TOKEN_ALGORITHMS,
  Unsigned: () => Unsigned,
  botFrameworkEndorsement: () => botFrameworkEndorsement,
  checkIdToken: () => checkIdToken2,
  once: () => once2,
  release: () => release2,
  requireWasm: () => requireWasm,
  screenIdToken: () => screenIdToken2,
  sign: () => sign4,
  useWasm: () => useWasm,
  vendors: () => vendors,
  verify: () => verify3,
  verifyBotFramework: () => verifyBotFramework,
  verifyToken: () => verifyToken2,
  whyNot: () => whyNot,
  whyNotCheckingIdTokens: () => whyNotCheckingIdTokens,
  whyNotSigning: () => whyNotSigning
});

// packages/ts/crypto-rustcrypto/src/curves.ts
var ORDERS = {
  "P-256": 0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551n,
  "P-384": 0xffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973n
};
var UNPAIRED = {
  "P-256": P256_UNPAIRED_PKCS8_PREFIX,
  "P-384": fromLenientBase64("ME4CAQAwEAYHKoZIzj0CAQYFK4EEACIENzA1AgEBBDA=")
};
function isScalar(curve, scalar3) {
  const value = BigInt(`0x0${hex(scalar3)}`);
  return scalar3.length === curveLength(curve) && value > 0n && value < ORDERS[curve];
}
function unpaired2(curve, scalar3) {
  return joined([UNPAIRED[curve], scalar3]);
}
function coordinate(written5) {
  return fromLenientBase64(String(written5).replaceAll("-", "+").replaceAll("_", "/"));
}
async function pointOf(key) {
  const written5 = await crypto.subtle.exportKey("jwk", key);
  return joined([Uint8Array.of(4), coordinate(written5.x), coordinate(written5.y)]);
}

// packages/ts/crypto-rustcrypto/src/agreement.ts
var ECDH = { name: "ECDH", namedCurve: "P-256" };
function takes(scalar3) {
  return isScalar("P-256", scalar3);
}
async function imported(scalar3) {
  return crypto.subtle.importKey("pkcs8", unpaired2("P-256", scalar3), ECDH, true, ["deriveBits"]);
}
async function publicKey(point) {
  try {
    return await crypto.subtle.importKey("raw", point, ECDH, false, []);
  } catch {
    return void 0;
  }
}
async function half(key) {
  return AgreementPublicKey.of(await pointOf(key));
}
async function agree(key, other) {
  return new Uint8Array(
    await crypto.subtle.deriveBits({ name: "ECDH", public: other }, key, 256)
  );
}
function throwing2(error) {
  throw error;
}

// packages/ts/crypto-rustcrypto/src/wiping.ts
async function withBytes(bytes4, use) {
  try {
    return await use(bytes4);
  } finally {
    bytes4.fill(0);
  }
}

// packages/ts/crypto-rustcrypto/src/drawing.ts
var MOST_SCALAR_DRAWS = 4;
var DRAW_SAYS = {
  unsupported: "no key of the kind is drawn here",
  unavailable: "no key was drawn: the host gave no random bytes",
  out_of_range: `no key was drawn: none of ${MOST_SCALAR_DRAWS} draws was a scalar of the curve`,
  unsupported_bits: "an RSA key of that size is not drawn: one of 2048, 3072, 4096 or 8192 bits is"
};
var DrawError = class extends Error {
  name = "DrawError";
  /** Why, by the name a vector expects. */
  kind;
  constructor(kind) {
    super(DRAW_SAYS[kind]);
    this.kind = kind;
  }
};
function drawnUntil(random, length, takes2) {
  for (let draw2 = 0; draw2 < MOST_SCALAR_DRAWS; draw2 += 1) {
    const bytes4 = new Uint8Array(length);
    try {
      random(bytes4);
    } catch {
      throw new DrawError("unavailable");
    }
    if (takes2(bytes4)) {
      return bytes4;
    }
    bytes4.fill(0);
  }
  throw new DrawError("out_of_range");
}
async function drawn(kind, random = HOST_RANDOM) {
  if (kind === "ed25519") {
    const seed = drawnUntil(random, ED25519_SEED_LENGTH, () => true);
    return withBytes(seed, (bytes4) => PrivateKey.ed25519(bytes4, void 0));
  }
  const curve = curveOf(kind);
  if (curve === void 0) {
    throw new DrawError("unsupported");
  }
  const scalar3 = drawnUntil(random, curveLength(curve), (bytes4) => isScalar(curve, bytes4));
  return withBytes(scalar3, async (bytes4) => {
    const key = await withBytes(
      unpaired2(curve, bytes4),
      (pkcs8) => crypto.subtle.importKey("pkcs8", pkcs8, { name: "ECDSA", namedCurve: curve }, true, [
        "sign"
      ])
    );
    return PrivateKey.ec(curve, bytes4, await pointOf(key), void 0);
  });
}

// packages/ts/crypto-rustcrypto/src/ed25519.ts
var SIGNATURE_LENGTH = 64;
async function ed25519Verifies(key, message, signature) {
  const material = key.material();
  if (material.kind !== "ed25519" || signature.length !== SIGNATURE_LENGTH || ed25519Weak(material.key) || ed25519Weak(signature.subarray(0, 32))) {
    return false;
  }
  try {
    const imported2 = await crypto.subtle.importKey("raw", material.key, "Ed25519", false, [
      "verify"
    ]);
    return await crypto.subtle.verify("Ed25519", imported2, signature, message);
  } catch {
    return false;
  }
}
function ed25519Imported(key) {
  const der = key.exposePkcs8();
  let read5;
  try {
    read5 = Ed25519Pkcs8.read(der);
  } catch {
    return void 0;
  } finally {
    der.fill(0);
  }
  const seed = read5.exposeSeed();
  const pkcs8 = joined([ED25519_PKCS8_PREFIX, seed]);
  seed.fill(0);
  return { pkcs8, carried: read5.public() };
}
async function ed25519Signed(key, message) {
  const imported2 = ed25519Imported(key);
  if (imported2 === void 0) {
    return void 0;
  }
  const { pkcs8, carried: carried3 } = imported2;
  let signature;
  try {
    const made = await crypto.subtle.importKey("pkcs8", pkcs8, "Ed25519", false, ["sign"]);
    signature = new Uint8Array(await crypto.subtle.sign("Ed25519", made, message));
  } finally {
    pkcs8.fill(0);
  }
  const holds3 = carried3 === void 0 || await ed25519Verifies(PublicKey.ed25519(carried3), message, signature);
  return holds3 ? signature : void 0;
}

// packages/ts/crypto-rustcrypto/src/push.ts
var SALT = SALT_LENGTH;
var TAG = 16;
function drawn2(random, count3) {
  const bytes4 = new Uint8Array(count3);
  try {
    random(bytes4);
  } catch {
    return void 0;
  }
  return bytes4;
}
function scalar(random) {
  try {
    return drawnUntil(random, 32, takes);
  } catch {
    return void 0;
  }
}
async function hkdf(keying2, salt, info, length) {
  const key = await crypto.subtle.importKey("raw", keying2, "HKDF", false, ["deriveBits"]);
  return new Uint8Array(
    await crypto.subtle.deriveBits(
      { name: "HKDF", hash: "SHA-256", salt, info },
      key,
      length * 8
    )
  );
}
async function keys(keying2, salt) {
  const key = await hkdf(keying2, salt, utf8("Content-Encoding: aes128gcm\0"), 16);
  const nonce2 = await hkdf(keying2, salt, utf8("Content-Encoding: nonce\0"), 12);
  return [
    await crypto.subtle.importKey("raw", key, "AES-GCM", false, ["encrypt", "decrypt"]),
    nonce2
  ];
}
function nonce(first2, number2) {
  const made = first2.slice();
  const view = new DataView(made.buffer);
  view.setUint32(8, view.getUint32(8) ^ number2);
  return made;
}
function keying(auth, secret, browser, message) {
  return hkdf(
    secret,
    auth.exposeBytes(),
    joined([utf8("WebPush: info\0"), browser.bytes(), message.bytes()]),
    32
  );
}
async function coded(keying2, salt, recordSize, keyId, plain, padding) {
  const [key, first2] = await keys(keying2, salt);
  const room = recordSize - TAG - 1;
  const parts2 = [];
  for (let at2 = 0; at2 < plain.length; at2 += room) {
    parts2.push(plain.subarray(at2, at2 + room));
  }
  if (parts2.length === 0) {
    parts2.push(new Uint8Array());
  }
  const size = new Uint8Array(4);
  new DataView(size.buffer).setUint32(0, recordSize);
  const records = await Promise.all(
    parts2.map(async (part, number2) => {
      const end2 = number2 === parts2.length - 1 ? joined([Uint8Array.of(2), new Uint8Array(padding)]) : Uint8Array.of(1);
      return new Uint8Array(
        await crypto.subtle.encrypt(
          { name: "AES-GCM", iv: nonce(first2, number2), tagLength: 128 },
          key,
          joined([part, end2])
        )
      );
    })
  );
  return joined([salt, size, Uint8Array.of(keyId.length), keyId, ...records]);
}
async function sealPush(to, plain, padding = 0, random = HOST_RANDOM) {
  if (!Number.isSafeInteger(padding) || padding < 0 || plain.length > MOST_PUSH_BYTES - padding) {
    throw new CryptoError("too_long");
  }
  const browser = await publicKey(to.public.bytes()) ?? throwing2(new CryptoError("refused"));
  const unsealable = new CryptoError("unsealable", to.auth.name());
  const drawnScalar = scalar(random) ?? throwing2(unsealable);
  const salt = drawn2(random, SALT) ?? throwing2(unsealable);
  const ours = await imported(drawnScalar);
  const message = await half(ours);
  const secret = await agree(ours, browser);
  return coded(
    await keying(to.auth, secret, to.public, message),
    salt,
    PUSH_RECORD_SIZE,
    message.bytes(),
    plain,
    padding
  );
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
  let register = 1;
  const rounds = Array.from({ length: ROUNDS }, () => {
    const constant = new Uint32Array(2);
    for (let j = 0; j < 7; j++) {
      if ((register & 1) === 1) {
        const bit = (1 << j) - 1;
        const word = bit >>> 5;
        constant[word] = word32(constant, word) ^ 1 << (bit & 31);
      }
      register = (register << 1 ^ (register >>> 7) * 113) & 255;
    }
    return [...constant];
  });
  return Uint32Array.from(rounds.flat());
})();
var ROWS = [0, 5, 10, 15, 20];
function word32(words2, at2) {
  return Number(words2[at2]);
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
  for (const at2 of columns.keys()) {
    columns[at2] = word32(state, at2) ^ word32(state, at2 + 10) ^ word32(state, at2 + 20) ^ word32(state, at2 + 30) ^ word32(state, at2 + 40);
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
    for (let at2 = 0; at2 < length; at2++) {
      if (this.#at === this.#rate) {
        permute(this.#state);
        this.#at = 0;
      }
      output[at2] = word32(this.#state, this.#at >>> 2) >>> 8 * (this.#at & 3);
      this.#at += 1;
    }
    return output;
  }
  /** `byte` added to the byte of the state at `at`, a lane's bytes running from its lowest. */
  #add(at2, byte) {
    const word = at2 >>> 2;
    this.#state[word] = word32(this.#state, word) ^ byte << 8 * (at2 & 3);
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
function mlDsaHolds(kind, key, message, signature) {
  return mlDsaHoldsIn(kind, key, new Uint8Array(), message, signature);
}
function mlDsaHoldsIn(kind, key, context, message, signature) {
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
    const written5 = unpacked(signature, set.commitment + column * 32 * zBits, zBits);
    const z = responseOf(written5, set.gamma1Bits, set.beta);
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
  const mu = shake256(64, tr, prefix, context, message);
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
function unpacked(bytes4, from, bits3) {
  const mask2 = (1 << bits3) - 1;
  return Int32Array.from({ length: N }, (_, i) => {
    const start = i * bits3;
    const first2 = from + (start >>> 3);
    const window = at(bytes4, first2) | at(bytes4, first2 + 1) << 8 | at(bytes4, first2 + 2) << 16;
    return window >>> (start & 7) & mask2;
  });
}
function packInto(bytes4, from, coefficients, bits3) {
  let [held3, count3, next] = [0, 0, from];
  for (const coefficient of coefficients) {
    held3 |= coefficient << count3;
    count3 += bits3;
    while (count3 >= 8) {
      bytes4[next] = held3;
      next += 1;
      held3 >>>= 8;
      count3 -= 8;
    }
  }
}
function responseOf(written5, gamma1Bits, beta) {
  const gamma1 = 1 << gamma1Bits;
  const z = written5.map((value) => gamma1 - value);
  if (z.some((coefficient) => Math.abs(coefficient) >= gamma1 - beta)) {
    return void 0;
  }
  return z.map((coefficient) => (coefficient + Q) % Q);
}
function hintsOf(written5, rows, most) {
  const read5 = [];
  let index = 0;
  for (let row2 = 0; row2 < rows; row2++) {
    const end2 = at(written5, most + row2);
    if (end2 < index || end2 > most) {
      return void 0;
    }
    const places = /* @__PURE__ */ new Set();
    for (const first2 = index; index < end2; index++) {
      if (index > first2 && at(written5, index - 1) >= at(written5, index)) {
        return void 0;
      }
      places.add(at(written5, index));
    }
    read5.push(places);
  }
  return written5.subarray(index, most).every((byte) => byte === 0) ? read5 : void 0;
}
function ball(commitment, ones) {
  const shake = new Shake(256).absorb(commitment);
  const signs2 = shake.squeeze(8);
  const challenge = new Int32Array(N);
  Array.from({ length: ones }, (_, sign5) => N - ones + sign5).forEach((i, sign5) => {
    let j = N;
    while (j > i) {
      j = at(shake.squeeze(1), 0);
    }
    challenge[i] = at(challenge, j);
    challenge[j] = (at(signs2, sign5 >>> 3) >>> (sign5 & 7) & 1) === 1 ? Q - 1 : 1;
  });
  return challenge;
}
function uniform(seed, column, row2) {
  const shake = new Shake(128).absorb(seed).absorb(Uint8Array.of(column, row2));
  return Int32Array.from({ length: N }, () => {
    for (; ; ) {
      const three = shake.squeeze(3);
      const drawn3 = fromThreeBytes(at(three, 0), at(three, 1), at(three, 2));
      if (drawn3 !== void 0) {
        return drawn3;
      }
    }
  });
}
function fromThreeBytes(first2, second, third) {
  const drawn3 = first2 | second << 8 | (third & 127) << 16;
  return drawn3 < Q ? drawn3 : void 0;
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
async function mac(hash, key, message) {
  return new Uint8Array(await crypto.subtle.sign("HMAC", await hmacKey(hash, key), message));
}
async function macHolds(hash, key, message, signature) {
  return crypto.subtle.verify("HMAC", await hmacKey(hash, key), signature, message);
}
async function sign2(algorithm, key, message) {
  const name3 = key.name();
  if (!fits(algorithm, kindOf2(key))) {
    throw new CryptoError("wrong_key", name3, algorithm);
  }
  if (!signs(algorithm)) {
    throw new CryptoError("unsupported", void 0, algorithm);
  }
  const signature = await signedWith(algorithm, key, message).catch(() => void 0);
  return signature ?? reject(new CryptoError("refused", name3));
}
async function signedWith(algorithm, key, message) {
  if (key instanceof SharedKey) {
    return withBytes(key.exposeBytes(), (secret) => mac(hashOf(algorithm), secret, message));
  }
  return algorithm === "Ed25519" ? ed25519Signed(key, message) : signedBy2(algorithm, key, message);
}
async function verify(algorithm, key, message, signature, fewestRsaBits = FEWEST_RSA_BITS) {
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
      (secret) => macHolds(hashOf(algorithm), secret, message, signature)
    );
  }
  if (algorithm === "Ed25519") {
    return ed25519Verifies(key, message, signature);
  }
  const material = key.material();
  if (material.kind === "ml_dsa") {
    return mlDsaHolds(material.parameters, material.key, message, signature);
  }
  if (!key.takesFrom(fewestRsaBits)) {
    throw new CryptoError("refused");
  }
  return holds(schemeOf(algorithm), key, message, signature);
}
async function publicOf(key) {
  const kind = key.kind();
  const refused5 = new CryptoError("refused", key.name());
  const ed255193 = kind === "ed25519" ? ed25519Imported(key) ?? reject(refused5) : void 0;
  let half2;
  try {
    const imported2 = await withBytes(
      ed255193?.pkcs8 ?? key.exposePkcs8(),
      (pkcs8) => crypto.subtle.importKey("pkcs8", pkcs8, importedAs(kind), true, ["sign"])
    );
    const jwk = await crypto.subtle.exportKey("jwk", imported2);
    const number2 = (member3) => fromLenientBase64(String(jwk[member3]).replaceAll("-", "+").replaceAll("_", "/"));
    const curve = curveOf(kind);
    if (kind === "rsa") {
      half2 = PublicKey.rsa(number2("n"), number2("e"));
    } else if (curve === void 0) {
      half2 = PublicKey.ed25519(number2("x"));
      const carried3 = ed255193?.carried;
      if (carried3 !== void 0 && !half2.equals(PublicKey.ed25519(carried3))) {
        return reject(refused5);
      }
    } else {
      half2 = PublicKey.ec(curve, Uint8Array.from([4, ...number2("x"), ...number2("y")]));
    }
  } catch (error) {
    const unsupported2 = error instanceof DOMException && error.name === "NotSupportedError";
    throw unsupported2 ? new CryptoError("unsupported_key", key.name(), void 0, kind) : refused5;
  }
  return half2.takes() ? half2 : reject(refused5);
}
async function signedBy2(algorithm, key, message) {
  const half2 = await publicOf(key);
  const scheme2 = schemeOf(algorithm);
  const made = await withBytes(
    key.exposePkcs8(),
    (pkcs8) => crypto.subtle.importKey("pkcs8", pkcs8, scheme2[0], false, ["sign"])
  );
  const signature = new Uint8Array(await crypto.subtle.sign(scheme2[1], made, message));
  return await holds(scheme2, half2, message, signature) ? signature : void 0;
}
async function holds(scheme2, key, message, signature) {
  const curve = curveOf(key.kind());
  if (curve !== void 0 && signature.length !== 2 * curveLength(curve)) {
    return false;
  }
  let imported2;
  try {
    imported2 = await crypto.subtle.importKey("spki", key.toSpki(), scheme2[0], false, [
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
    return await crypto.subtle.verify(scheme2[1], imported2, signature, message);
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

// packages/ts/webhook/src/clock.ts
function instant2(now) {
  const at2 = now.getTime();
  return at2 <= LATEST_TIMESTAMP_MILLIS ? Math.max(at2, EARLIEST_TIMESTAMP_MILLIS) : EARLIEST_TIMESTAMP_MILLIS;
}
function secondAt(now) {
  return secondInDate(new Date(instant2(now)));
}
function nearest2(at2) {
  return Math.min(Math.max(at2, EARLIEST_TIMESTAMP_MILLIS), LATEST_TIMESTAMP_MILLIS);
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
var KINDS4 = Object.keys(MESSAGES2);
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
var SAYS23 = {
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
  constructor(kind, text, at2, limit = 0) {
    super(kind, SAYS23[kind](limit), text, at2, "all");
  }
};

// packages/ts/json/src/write.ts
function quoted(text) {
  return JSON.stringify(text);
}
function number(value) {
  return Number.isFinite(value) ? String(value) : void 0;
}

// packages/ts/json/src/canonical.ts
function canonical(source, root, integers) {
  let out = "";
  const pending = [root];
  for (let next = pending.pop(); next !== void 0; next = pending.pop()) {
    if (typeof next === "string") {
      out += next;
      continue;
    }
    for (const part of written3(source, next, integers).reverse()) {
      pending.push(part);
    }
  }
  return out;
}
function written3(source, node, integers) {
  switch (node.kind) {
    case "array":
      return ["[", ...between(node.children.map((item) => [item])), "]"];
    case "object":
      return [
        "{",
        ...between(
          sorted(source, node).map((member3) => [`${quoted(member3.name())}:`, member3])
        ),
        "}"
      ];
    case "number":
      return [numberOf(source, node, integers)];
    default:
      return [JSON.stringify(node.said ?? null)];
  }
}
function between(groups) {
  return groups.flatMap((group, at2) => at2 === 0 ? group : [",", ...group]);
}
function sorted(source, node) {
  const groups = new Map(
    node.children.map((member3) => member3.name()).toSorted(byUnits).map((name3) => [name3, []])
  );
  for (const member3 of node.children) {
    groups.get(member3.name())?.push(member3);
  }
  const members = [...groups.values()].flat();
  const later = members.find((member3, at2) => members[at2 - 1]?.name() === member3.name());
  if (later !== void 0) {
    throw new JsonError("repeated", source.bytes, later.start());
  }
  return members;
}
function numberOf(source, node, integers) {
  const raw = String(node.said);
  const value = Number(raw);
  const text = number(value);
  if (text === void 0) {
    throw new JsonError("overflow", source.bytes, node.span[0]);
  }
  if (integers === "exact" && !/[.eE]/.test(raw) && !names(value, raw)) {
    throw new JsonError("inexact", source.bytes, node.span[0]);
  }
  return text;
}
function names(value, raw) {
  const exponential = Math.abs(value).toExponential();
  const at2 = exponential.indexOf("e");
  const digits2 = exponential.slice(0, at2).replace(".", "");
  const whole5 = digits2 + "0".repeat(Number(exponential.slice(at2 + 1)) + 1 - digits2.length);
  return raw === whole5 || raw === `-${whole5}`;
}

// packages/ts/json/src/edits.ts
var Replacement = class {
  range;
  text;
  /** @internal */
  constructor(range, text) {
    this.range = range;
    this.text = text;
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
  replace(start, end2, text) {
    const before = this.#replacements.findLastIndex(
      ({ range }) => range[0] < start || range[0] === start && range[1] <= end2
    );
    this.#replacements.splice(before + 1, 0, new Replacement([start, end2], text));
  }
  /** Adds every replacement of `other`, each where its range belongs. */
  extend(other) {
    for (const { range, text } of other.#replacements) {
      this.replace(range[0], range[1], text);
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
      (sum, { range, text }) => sum + utf8(text).length - (range[1] - range[0]),
      length
    );
  }
  /**
   * `text` with every replacement made.
   *
   * @throws {JsonError} `range` where a replacement is not within the text, does not start and
   * end where a character does, or overlaps the one before it
   */
  apply(text) {
    return lossy(this.applied(utf8(text)));
  }
  /**
   * The bytes `bytes` with every replacement made, as {@link apply} makes them.
   *
   * @internal
   */
  applied(bytes4) {
    const parts2 = [];
    let from = 0;
    for (const { range, text } of this.#replacements) {
      const [start, end2] = range;
      const fits2 = from <= start && start <= end2 && boundary(bytes4, start) && boundary(bytes4, end2);
      if (!fits2) {
        throw new JsonError("range", bytes4, start);
      }
      parts2.push(bytes4.subarray(from, start), utf8(text));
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
function boundary(bytes4, at2) {
  if (!Number.isInteger(at2) || at2 > bytes4.length) {
    return false;
  }
  return bytes4.subarray(at2, at2 + 1).every((byte) => (byte & 192) !== 128);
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
    for (let at2 = start; at2 < end2; at2 += 1) {
      const byte = source[at2];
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
var NONE2 = new Span(new Uint8Array());
var Three = class {
  parts;
  bytes;
  lines;
  newline;
  crlf;
  starts;
  returns;
  constructor(...parts2) {
    const all2 = parts2.reduce(after, NONE2);
    this.parts = parts2;
    this.bytes = all2.bytes;
    this.lines = all2.lines;
    this.newline = all2.newline;
    this.crlf = all2.crlf;
    this.starts = all2.starts;
    this.returns = all2.returns;
  }
};
function requoted(text, inside) {
  if (text instanceof Three) {
    const [open, , close] = text.parts;
    return new Three(open, inside, close);
  }
  const { source, start, end: end2 } = text;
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
    other.#counts.forEach((seen, at2) => {
      this.#add(at2, times2 * seen);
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
  #seen(at2) {
    return this.#counts[at2] !== 0;
  }
  #add(at2, times2) {
    this.#counts[at2] = Number(this.#counts[at2]) + times2;
  }
};

// packages/ts/json/src/parse.ts
var BYTES3 = 1024 * 1024;
var DEPTH = 128;
var Limits5 = class extends Limits {
  /**
   * At most `bytes` bytes of UTF-8, at most `depth` arrays and objects open at once.
   *
   * @throws {RangeError} where either is not a whole number, or is negative
   */
  constructor(bytes4 = BYTES3, depth = DEPTH) {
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
var WORDS4 = [
  [116, "true", "bool", true],
  [102, "false", "bool", false],
  [110, "null", "null", void 0]
];
function parse(text, limits = new Limits5(), layout = {}) {
  const most = limits.mostBytes();
  if (longerThan(text, most)) {
    throw new JsonError("too_large", utf8(first(text, most + 1)), most, most);
  }
  return new Reader6(utf8(text), limits, layout).document();
}
function parseUnique(text, limits = new Limits5(), layout = {}) {
  return unique(parse(text, limits, layout));
}
var Reader6 = class {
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
    const root = this.#tree();
    this.#space();
    if (this.#at < this.#bytes.length) {
      throw this.#wrong("trailing", this.#at);
    }
    for (const [earlier] of this.#repeats) {
      earlier.shadowed = true;
    }
    const values = [];
    const frozen = freeze(root, values);
    return new Document2(
      {
        bytes: this.#bytes,
        root: frozen,
        values,
        limits: this.#limits,
        layout: this.#layout,
        marks: this.#marks
      },
      this.#repeats.map(([, , earlier, later]) => [earlier, later])
    );
  }
  #wrong(reason, at2, limit = 0) {
    return new JsonError(reason, this.#bytes, at2, limit);
  }
  #byte(at2 = this.#at) {
    return this.#bytes[at2];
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
    const root = this.#begin({ step: void 0, key: void 0, gap: this.#at }, open);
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
    return root;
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
    const word = WORDS4.find(([first2]) => first2 === byte);
    if (word === void 0) {
      throw this.#unexpected();
    }
    const [, written5, kind, meant2] = word;
    for (let offset = 0; offset < written5.length; offset++) {
      if (this.#byte(this.#at + offset) !== written5.codePointAt(offset)) {
        throw this.#wrong("unexpected", this.#at);
      }
    }
    this.#at += written5.length;
    return [kind, meant2];
  }
  /** The number here, as it is written: each part with a digit at least, and no digit after it. */
  #number() {
    const start = this.#at;
    let at2 = start + (this.#byte(start) === 45 ? 1 : 0);
    const digits2 = this.#digits(at2);
    at2 += this.#byte(at2) === 48 ? 1 : digits2;
    let wrong = digits2 === 0;
    if (this.#byte(at2) === 46) {
      const fraction = this.#digits(at2 + 1);
      wrong ||= fraction === 0;
      at2 += 1 + fraction;
    }
    if (this.#byte(at2) === 101 || this.#byte(at2) === 69) {
      at2 += this.#byte(at2 + 1) === 43 || this.#byte(at2 + 1) === 45 ? 2 : 1;
      const exponent = this.#digits(at2);
      wrong ||= exponent === 0;
      at2 += exponent;
    }
    if (wrong || isDigit(this.#byte(at2))) {
      throw this.#wrong("number", start);
    }
    this.#at = at2;
    return lossy(this.#bytes.subarray(start, at2));
  }
  #digits(from) {
    let at2 = from;
    while (isDigit(this.#byte(at2))) {
      at2++;
    }
    return at2 - from;
  }
  /** What the string whose quote is here says. */
  #string() {
    this.#at++;
    let said = "";
    let run3 = this.#at;
    for (; ; ) {
      const byte = this.#byte();
      if (byte === void 0) {
        throw this.#wrong("end", this.#bytes.length);
      }
      if (byte === 34 || byte === 92) {
        said += lossy(this.#bytes.subarray(run3, this.#at));
        if (byte === 34) {
          this.#at++;
          return said;
        }
        said += this.#escape();
        run3 = this.#at;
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
  #hex(at2) {
    let code = 0;
    for (let offset = 2; offset < 6; offset++) {
      const byte = this.#byte(at2 + offset);
      if (byte === void 0) {
        throw this.#wrong("end", this.#bytes.length);
      }
      const digit2 = Number.parseInt(String.fromCodePoint(byte), 16);
      if (Number.isNaN(digit2)) {
        throw this.#wrong("escape", at2);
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
  const [root, children2] = made(slot, void 0);
  const left = [[slot, root, children2]];
  for (let next = left.pop(); next !== void 0; next = left.pop()) {
    const [one2, node, into] = next;
    for (const child2 of one2.children) {
      const [frozen, within2] = made(child2, node);
      into.push(frozen);
      left.push([child2, frozen, within2]);
    }
  }
  return root;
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
  static number(written5) {
    return new _NewValue({ kind: "number", text: written5 });
  }
  /** A string, as it reads. */
  static string(text) {
    return new _NewValue({ kind: "string", text });
  }
  /** An array of these. */
  static array(items) {
    return new _NewValue({ kind: "array", items: [...items] });
  }
  /** An array of the strings `texts`, in their order, as the Rust crate's `New::strings` is. */
  static strings(texts) {
    return _NewValue.array(texts.map((text) => _NewValue.string(text)));
  }
  /** An object of these, its members in this order; a key given twice is written twice. */
  static object(members) {
    return new _NewValue({ kind: "object", members: [...members] });
  }
  /** A value written as JSON already, put in as it is. */
  static raw(text) {
    return new _NewValue({ kind: "raw", text });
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
function line(space2) {
  const at2 = space2.lastIndexOf("\n");
  if (at2 === -1) {
    return space2;
  }
  return space2.slice(space2[at2 - 1] === "\r" ? at2 - 1 : at2);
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
      const space2 = line(shown.space);
      const at2 = space2.lastIndexOf("\n") + 1;
      lead2 = space2.slice(0, at2);
      indent = space2.slice(at2);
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
  quote(text) {
    return `"${this.escape(text)}"`;
  }
  /**
   * `text` as this document writes the inside of a string. Half of a pair of surrogates, which
   * Rust's text cannot hold, is written in a document as U+FFFD, as its UTF-8 holds it, so that
   * every edit gives a text that reads again; written on its own, compact or over lines, it is
   * its `\u` escape, as `JSON.stringify` writes it.
   */
  escape(text) {
    let out = "";
    for (const written5 of text) {
      const half2 = written5.length === 1 && written5 >= "\uD800" && written5 < "\uE000";
      const character = half2 && this.#whole ? "\uFFFD" : written5;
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
    for (let at2 = 0; at2 < character.length; at2 += 1) {
      const hex3 = character.charCodeAt(at2).toString(16).padStart(4, "0");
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
  chain(keys2, value, lead2) {
    const leads = [];
    let out = "";
    let current = lead2;
    for (const key of keys2) {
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
  trail = NONE2;
  comma = NONE2;
  /** The space before it, or before its key, after the bracket or comma before it. */
  gap = NONE2;
  /** What its key says. An element has none. */
  name = "";
  key = NONE2;
  /** What is between its key and it, the colon included. */
  colon = NONE2;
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
  total = NONE2;
  constructor(inner) {
    this.inner = inner;
  }
};
var GAP = 2;
var KEY = 3;
var INNER = 5;
var ROOM = 7;
var END = 9;
function pieces2(value) {
  const { trail, comma, gap, key, colon, inner } = value;
  const { text, top, room, close } = inner;
  return [trail, comma, gap, key, colon, text, top ?? NONE2, room, close];
}
function extent(parts2) {
  return parts2.reduce(
    (all2, part) => after(all2, part instanceof Value ? part.total : part),
    NONE2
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
      left.push(next.later ?? NONE2, ...pieces2(next).reverse(), next.earlier ?? NONE2);
    }
  }
  return found;
}
function bytesOf2(parts2) {
  return joined(spans(parts2).map((span) => span.slice()));
}
function count2(top) {
  return top?.count ?? 0;
}
function refresh(value) {
  const { earlier, later, name: name3, inner } = value;
  const itself = pieces2(value);
  value.count = count2(earlier) + 1 + count2(later);
  value.total = extent([earlier ?? NONE2, ...itself, later ?? NONE2]);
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
  for (let at2 = value; at2 !== void 0; at2 = at2.up ?? at2.holder) {
    refresh(at2);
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
  const ahead = count2(top.earlier);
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
  let ahead = count2(value.earlier);
  for (let at2 = value; at2.up !== void 0; at2 = at2.up) {
    if (at2.up.later === at2) {
      ahead += at2.up.count - at2.count;
    }
  }
  return ahead;
}
function named2(names2, value) {
  const all2 = [...names2.get(value.name) ?? [], value];
  names2.set(
    value.name,
    all2.toSorted((one2, other) => place(one2) - place(other))
  );
}
function listed4(names2, name3, value) {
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
    const { bytes: bytes4, root } = source;
    this.#source = source;
    this.root = this.#built(source);
    this.root.gap = new Span(bytes4, 0, root.span[0]);
    this.#rest = new Span(bytes4, root.span[1]);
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
    let ahead = extent([value.earlier ?? NONE2, ...pieces2(value).slice(0, parts2)]);
    let at2 = value;
    for (; ; ) {
      const { up, holder } = at2;
      if (up?.later === at2) {
        ahead = after(extent([up.earlier ?? NONE2, ...pieces2(up)]), ahead);
      } else if (up === void 0 && holder !== void 0) {
        const opening = pieces2(holder).slice(0, INNER + 1);
        ahead = after(extent([holder.earlier ?? NONE2, ...opening]), ahead);
      }
      const next = up ?? holder;
      if (next === void 0) {
        return ahead;
      }
      at2 = next;
    }
  }
  /** How many bytes `value` is. */
  width(value) {
    return extent(pieces2(value).slice(INNER)).bytes;
  }
  /** How many values `holder` has. */
  count(holder) {
    return count2(holder.inner.top);
  }
  /** The value at `index` of `holder`. */
  nth(holder, index) {
    let at2 = holder.inner.top;
    let left = index;
    while (at2 !== void 0) {
      const ahead = count2(at2.earlier);
      if (left < ahead) {
        at2 = at2.earlier;
      } else if (left > ahead) {
        left -= ahead + 1;
        at2 = at2.later;
      } else {
        return at2;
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
    if (count2(top) < 2 || top?.sorted === false) {
      return count2(top);
    }
    const written5 = lossy(utf8(key));
    let ahead = 0;
    for (let at2 = top; at2 !== void 0; ) {
      if (byBytes(at2.name, written5) < 0) {
        ahead += count2(at2.earlier) + 1;
        at2 = at2.later;
      } else {
        at2 = at2.earlier;
      }
    }
    return ahead;
  }
  /** What is wrong with an edit, `kind`, `skip` bytes after the text `ahead`. */
  refused(kind, ahead, limit = 0, skip2 = 0) {
    return new JsonError(kind, ahead.lines + 1, ahead.bytes + skip2, limit);
  }
  /** Writes `text` in place of `value`. */
  write(value, text) {
    this.#forget(pieces2(value).slice(INNER));
    value.inner = this.#read(text).inner;
    hold(value, value.inner.top);
    changed(value);
  }
  /** Writes `text` between the quotes of the string `value`. */
  fill(value, text) {
    const quotes = value.inner.text;
    this.write(value, `"${text}"`);
    value.inner.text = requoted(quotes, new Span(utf8(text)));
  }
  /** Writes `text` between the quotes of the key of `value`, a member of `object`. */
  rename(object2, value, text) {
    this.#forget([value.key]);
    object2.inner.names.delete(value.name);
    value.name = String(this.#read(`"${text}"`).inner.said);
    value.key = requoted(value.key, new Span(utf8(text)));
    named2(object2.inner.names, value);
    changed(value);
  }
  /** Adds a member to `object` before the one at `index`, or after the last. */
  insert(object2, index, { member: member3, space: space2, trail }) {
    const made = this.#read(member3.value);
    made.name = String(this.#read(member3.key).inner.said);
    made.key = new Span(utf8(member3.key));
    made.colon = new Span(utf8(member3.colon));
    made.gap = new Span(utf8(space2));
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
    named2(object2.inner.names, made);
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
    this.#forget(pieces2(value).slice(INNER));
    const [one2, rest] = split2(holder.inner.top, index);
    hold(holder, this.#merged(one2, split2(rest, 1)[1]));
    if (next === void 0) {
      holder.inner.room = new Three(NONE2, value.trail, holder.inner.room);
    } else {
      next.trail = value.trail;
      if (index === 0) {
        [next.gap, next.comma] = [value.gap, NONE2];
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
    let at2 = this.root.inner.top;
    while (at2 !== void 0) {
      if (at2.earlier?.[flag] === true) {
        at2 = at2.earlier;
      } else if (has(at2)) {
        return at2;
      } else {
        at2 = at2.inner.top?.[flag] === true ? at2.inner.top : at2.later;
      }
    }
    return void 0;
  }
  /** `text`, one value as an edit writes it, with what its strings show counted. */
  #read(text) {
    const source = unbounded(text);
    this.#source.marks.count(source.marks, 1);
    return this.#built(source);
  }
  /** Takes away what the strings of `parts`, a value or a key, show. */
  #forget(parts2) {
    this.#source.marks.count(unbounded(lossy(bytesOf2(parts2))).marks, -1);
  }
  /** The value `source` is, and everything in it. */
  #built({ bytes: bytes4, root }) {
    const whole5 = new Value(innerOf(bytes4, root));
    const made = [[whole5, root, []]];
    for (const [value, node, children2] of made) {
      let end2 = node.span[0] + 1;
      for (const child2 of node.children) {
        const one2 = childOf(bytes4, child2, children2.length > 0 ? end2 : void 0);
        if (child2.key !== void 0) {
          listed4(value.inner.names, child2.key.name, one2);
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
    return whole5;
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
function written4({ key, colon, value }) {
  return key + colon + value;
}
function unbounded(text) {
  return parse(text, new Limits5(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER)).source;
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
  const holds3 = kind === "array" || kind === "object";
  return {
    kind,
    said,
    text: new Span(bytes4, start, holds3 ? start + 1 : end2),
    top: void 0,
    names: /* @__PURE__ */ new Map(),
    room: NONE2,
    close: holds3 ? new Span(bytes4, end2 - 1, end2) : NONE2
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
    const at2 = this.#resolve(path2);
    this.#check(value, path2.length, at2);
    if (same3(at2, value)) {
      return nothing();
    }
    const held3 = NewValue.held(value);
    const style = live.style();
    const ahead = live.before(at2, INNER);
    const width = live.width(at2);
    if (at2.inner.kind === "string" && held3.kind === "string") {
      const text2 = style.escape(held3.text);
      return this.#planned({ ahead, skip: 1, width: width - 2, text: text2 }, () => {
        live.fill(at2, text2);
      });
    }
    const text = style.spell(value, lead(style, path2, at2));
    return this.#planned({ ahead, skip: 0, width, text }, () => {
      live.write(at2, text);
    });
  }
  /** As `Document.put`. */
  put(path2, value) {
    let at2 = this.#live.root;
    for (const [taken2, step2] of path2.entries()) {
      const [next, wrong] = this.#stepInto(at2, step2);
      if (next !== void 0) {
        at2 = next;
        continue;
      }
      const rest = path2.slice(taken2 + 1);
      const keys2 = rest.filter((key) => typeof key === "string");
      if (wrong !== "no_path" || typeof step2 !== "string" || keys2.length < rest.length) {
        throw this.#refused(wrong, at2);
      }
      this.#check(value, taken2 + 1 + keys2.length, at2);
      const index = this.#live.ordered(at2, step2);
      return this.#add(
        { path: path2.slice(0, taken2), object: at2, index },
        step2,
        (style, before) => style.chain(keys2, value, before)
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
    const at2 = this.#resolve(path2);
    const step2 = path2.at(-1);
    if (step2 === void 0) {
      throw this.#refused("no_path", at2);
    }
    const holder = this.#resolve(path2.slice(0, -1));
    const gone = [...holder.inner.names.get(at2.name) ?? [at2]];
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
    const at2 = this.#resolve(path2);
    const old = path2.at(-1);
    if (typeof old !== "string") {
      throw this.#refused(old === void 0 ? "no_path" : "mismatch", at2);
    }
    if (old === key) {
      return nothing();
    }
    const object2 = this.#resolve(path2.slice(0, -1));
    const { names: names2 } = object2.inner;
    const [wrong] = [old, key].flatMap((name3) => names2.get(name3) ?? []).filter((other) => other !== at2).sort((one2, other) => place(one2) - place(other));
    if (wrong !== void 0) {
      const kind = wrong.name === old ? "duplicate_key" : "key_exists";
      throw live.refused(kind, live.before(wrong, KEY));
    }
    const text = live.style().escape(key);
    const ahead = live.before(at2, KEY);
    return this.#planned({ ahead, skip: 1, width: at2.key.bytes - 2, text }, () => {
      live.rename(object2, at2, text);
    });
  }
  /** The value one `step` into `at`, or what is wrong with the step. */
  #stepInto(at2, step2) {
    const { kind, names: names2 } = at2.inner;
    if (kind !== (typeof step2 === "string" ? "object" : "array")) {
      return [void 0, "mismatch"];
    }
    const found = typeof step2 === "string" ? names2.get(step2)?.at(-1) : this.#live.nth(at2, step2);
    return found === void 0 ? [void 0, "no_path"] : [found, void 0];
  }
  /** The value `path` names. */
  #resolve(path2) {
    let at2 = this.#live.root;
    for (const step2 of path2) {
      const [next, wrong] = this.#stepInto(at2, step2);
      if (next === void 0) {
        throw this.#refused(wrong, at2);
      }
      at2 = next;
    }
    return at2;
  }
  /** The object `path` names, which has no member of `key`. */
  #object(path2, key) {
    const at2 = this.#resolve(path2);
    if (at2.inner.kind !== "object") {
      throw this.#refused("mismatch", at2);
    }
    const [member3] = this.#stepInto(at2, key);
    if (member3 !== void 0) {
      throw this.#live.refused("key_exists", this.#live.before(member3, KEY));
    }
    return at2;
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
  #insertInto(at2, key, value) {
    this.#check(value, at2.path.length + 1, at2.object);
    return this.#add(at2, key, (style, before) => style.spell(value, before));
  }
  /**
   * Adds a member of `key` at `at`, whose value `write` writes where the space before the member
   * is the text it is given.
   */
  #add({ path: path2, object: object2, index }, key, write2) {
    const live = this.#live;
    const style = live.style();
    const member3 = (before) => ({
      key: style.quote(key),
      colon: style.colon,
      value: write2(style, before)
    });
    const first2 = live.nth(object2, 0);
    if (first2 === void 0) {
      const outer = lead(style, path2, object2);
      const space3 = style.inside(outer);
      const added2 = { member: member3(space3), space: space3, trail: style.end(outer) };
      const text2 = space3 + written4(added2.member) + added2.trail;
      const width = live.width(object2) - 2;
      const ahead2 = live.before(object2, INNER);
      return this.#planned({ ahead: ahead2, skip: 1, width, text: text2 }, () => {
        live.insert(object2, index, added2);
      });
    }
    const [trail, space2] = this.#separator(style, object2, first2, index);
    const next = live.nth(object2, index);
    const added = {
      member: member3(index === 0 ? line(first2.gap.text()) : space2),
      space: space2,
      trail
    };
    const it = written4(added.member);
    const [ahead, text] = spot(live, object2, next, index, [trail, it, space2]);
    return this.#planned({ ahead, skip: 0, width: 0, text }, () => {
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
    const space2 = line(first2.gap.text());
    return ["", first2.gap.newline ? space2 : style.comma ?? space2];
  }
  /**
   * Refuses `value` where it is no JSON, or would nest deeper than the limits allow with
   * `around` arrays and objects around it.
   *
   * A raw value is read as a document of its own, with the room in depth its place leaves, and
   * must be one value with nothing around it, not even space: what is added is laid out by this
   * document, and a raw value's inside is the only layout it keeps.
   */
  #check(value, around2, at2) {
    const { depth, spelled, raw } = measure(value);
    if (!spelled) {
      throw this.#refused("spelling", at2);
    }
    const { limits } = this.#live;
    const limit = limits.mostDepth();
    if (around2 + depth > limit) {
      throw this.#refused("too_deep", at2, limit);
    }
    for (const [text, inner] of raw) {
      const room = new Limits5(limits.mostBytes(), limit - (around2 + inner));
      try {
        if (parse(text, room).root().span.join() === `0,${utf8(text).length}`) {
          continue;
        }
      } catch (error_) {
        if (error_ instanceof JsonError && error_.kind === "too_deep") {
          throw this.#refused("too_deep", at2, limit);
        }
        if (error_ instanceof JsonError && error_.kind === "too_large") {
          throw this.#refused("too_large", at2, limits.mostBytes());
        }
      }
      throw this.#refused("spelling", at2);
    }
  }
  /** The edit that makes `written`, unless it makes the text longer than the limits allow. */
  #planned({ ahead, skip: skip2, width, text }, make) {
    const limit = this.#live.limits.mostBytes();
    const start = ahead.bytes + skip2;
    const edits = new Edits();
    edits.replace(start, start + width, text);
    if (edits.lengthAfter(this.#live.size) > limit) {
      throw this.#live.refused("too_large", ahead, limit, skip2);
    }
    return { edits, make };
  }
  #refused(kind, at2, limit = 0) {
    return this.#live.refused(kind, this.#live.before(at2, INNER), limit);
  }
};
function spot(live, object2, next, index, [trail, it, space2]) {
  if (next === void 0) {
    return [live.before(object2, ROOM), `${trail},${space2}${it}`];
  }
  if (index === 0) {
    return [live.before(next, KEY), `${it}${trail},${space2}`];
  }
  return [live.before(next, GAP), `${space2}${it}${trail},`];
}
function nothing() {
  return { edits: new Edits(), make: () => void 0 };
}
function lead(style, path2, at2) {
  return path2.length === 0 ? style.lead : line(at2.gap.text());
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
  constructor(written5) {
    this.written = written5;
  }
  /** Nothing: what it is is its class, and what it says is not shown. */
  toJSON() {
    return {};
  }
};
inspectedAs(JsonNumber, "JsonNumber", (one2) => one2.toJSON());
var JsonObject = class {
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
inspectedAs(JsonObject, "JsonObject", (one2) => one2.toJSON());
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
  for (let at2 = node; at2 !== void 0; at2 = at2.parent) {
    if (at2.step !== void 0) {
      steps.push(at2.step);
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
  canonical(integers = "exact") {
    return canonical(this.source, this.source.root, integers);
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
  const make = (at2, said) => {
    made.push([at2.name(), said]);
    last = said;
  };
  for (let next = left.pop(); next !== void 0; next = left.pop()) {
    const [at2, read5] = next;
    const { children: children2 } = at2;
    if (at2.kind !== "array" && at2.kind !== "object") {
      make(at2, scalar2(at2));
    } else if (read5) {
      const values = made.splice(made.length - children2.length);
      make(
        at2,
        at2.kind === "array" ? values.map(([, value]) => value) : new JsonObject(new Map(values))
      );
    } else {
      left.push([at2, true]);
      for (const child2 of children2.toReversed()) {
        left.push([child2, false]);
      }
    }
  }
  return last;
}
function scalar2(node) {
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
  const text = textOf(bytes4);
  if (text === void 0) {
    return void 0;
  }
  try {
    parseUnique(text, new Limits5(bytes4.length));
  } catch (error) {
    return error instanceof JsonError && error.kind === "repeated" ? "repeated" : void 0;
  }
  return jsonTree(bytes4);
}
function uniqueValue(bytes4) {
  const read5 = uniqueTree(bytes4);
  return read5 === "repeated" ? void 0 : read5?.[0];
}

// packages/ts/webhook/src/delivery.ts
var MOST_SIGNATURES = 16;
var MOST_TOLERANCE = 1200;
var DECODED = /%(?:3A|2F|3F|40|21|24|27|28|29|2A|2C|3B)/g;
function all(headers, name3) {
  return Array.from(headers).filter(([held3]) => lower(held3) === lower(name3)).map(([, value]) => value);
}
function one(headers, name3) {
  const [value, second] = all(headers, name3);
  if (value === void 0) {
    throw new Refused2("missing", name3);
  }
  if (second !== void 0) {
    throw new Refused2("repeated", name3);
  }
  return value;
}
function bounded(row2, { tolerance, mostSignatures }) {
  const time2 = row2.time && tolerance !== void 0 ? { ...row2.time, tolerance: toleranceOf(tolerance) * 1e3 } : row2.time;
  const most = mostSignatures === void 0 ? row2.mostSignatures : mostOf(mostSignatures);
  return { ...row2, ...time2 && { time: time2 }, ...most !== void 0 && { mostSignatures: most } };
}
function toleranceOf(given) {
  if (typeof given !== "number" || !Number.isFinite(given)) {
    throw new TypeError("a tolerance is a number of seconds, and this is none");
  }
  return Math.min(Math.max(Math.trunc(given), 0), MOST_TOLERANCE);
}
function mostOf(given) {
  if (typeof given !== "number" || !Number.isFinite(given)) {
    throw new TypeError("the most signatures is a number, and this is none");
  }
  return Math.min(Math.max(Math.trunc(given), 1), MOST_SIGNATURES);
}
function claimed(row2, { headers, body }) {
  const [header3, text] = carried(row2.carried, headers, body);
  const { time: time2, written: written5 } = split3(row2.carried, text) ?? malformed4(header3);
  if (row2.mostSignatures !== void 0 && written5.length > row2.mostSignatures) {
    malformed4(header3);
  }
  const signatures = written5.slice(0, MOST_SIGNATURES).map((signature) => decoded3(row2.encoding, signature)).filter((signature) => signature !== void 0).filter((signature) => signature.length > 0);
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
  const read5 = uniqueTree(body);
  if (read5 === "repeated") {
    malformed4(header3);
  }
  return [header3, field(read5?.[0], header3) ?? one([], header3)];
}
function held2(value, name3) {
  return value?.[name3];
}
function field(value, name3) {
  const text = held2(value, name3);
  return typeof text === "string" ? text : void 0;
}
function split3(carried3, text) {
  const after2 = (prefix, entries) => entries.filter((entry) => entry.startsWith(prefix)).map((entry) => entry.slice(prefix.length));
  switch (carried3.as) {
    // The credentials were read where they were found.
    case "field":
    case "auth_scheme":
      return { written: [text] };
    case "whole":
    case "either":
      return { written: after2(carried3.prefix, [text]) };
    case "several":
      return { written: after2(carried3.prefix, trimmed2(text)) };
    case "labelled":
      return { written: after2(carried3.prefix, text.split(" ")) };
    case "paired": {
      const pair = cut(text, ";");
      return pair && { time: pair[0], written: [pair[1]] };
    }
    case "stamped": {
      const [time2, second] = after2("t=", trimmed2(text));
      return time2 === void 0 || second !== void 0 || !namesASignature(carried3.label) ? void 0 : { time: time2, written: after2(`${carried3.label}=`, trimmed2(text)) };
    }
  }
}
function namesASignature(label) {
  return label !== "" && label !== "t" && !/[,=]/.test(label);
}
function trimmed2(list) {
  return list.split(",").map(trimmedWhite);
}
function signedTime({ carried: carried3, time: time2 }, headers, stamp) {
  if (!time2) {
    return {};
  }
  const written5 = String(time2.header === void 0 ? stamp : one(headers, time2.header));
  const at2 = Number(written5) * (time2.unit === "seconds" ? 1e3 : 1);
  return /^\d+$/.test(written5) && at2 <= LATEST_TIMESTAMP_MILLIS ? { time: written5, at: at2 } : malformed4(time2.header ?? carried3.header);
}
function signedId({ id: header3 }, headers) {
  if (header3 === void 0) {
    return {};
  }
  const id = one(headers, header3);
  return id === "" || id.includes(".") ? malformed4(header3) : { id };
}
function decoded3(encoding2, written5) {
  switch (encoding2) {
    case "text":
      return utf8(written5);
    case "hex":
      return fromHex(written5);
    case "base64":
      return fromBase64(written5);
  }
}
function exposed(key) {
  const secret = key.secret;
  const value = typeof secret?.expose === "function" ? key.secret.expose() : "";
  return typeof value === "string" ? value : "";
}
function keyBytes(form, written5) {
  if (written5 === "") {
    return void 0;
  }
  if (form === "text") {
    return utf8(written5);
  }
  let key;
  if (form === "hex") {
    key = fromHex(written5);
  } else {
    const unprefixed = written5.startsWith(form.prefix) ? written5.slice(form.prefix.length) : written5;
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
var MOST4 = 16 * 1024;
var SKEW = 60;
var FEWEST_RSA_BITS2 = 8 * 255 + 1;
async function verifyToken(delivery) {
  const keys2 = setOf(delivery.jwks);
  const token2 = read4(bearerOf(delivery.headers).expose(), HEADER2);
  const claims = uniqueValue(token2.payload()) ?? refused3(new JwsError("malformed"), HEADER2);
  const algorithm = asked(() => token2.algorithm([ALGORITHM]), HEADER2);
  if (token2.keyId() === void 0) {
    throw new Refused2("unknown_key");
  }
  await signed(token2, keys2, algorithm, HEADER2);
  believe(claims, delivery);
  return { scheme: SCHEME, proof: "presented", id: null, until: null };
}
function bearerOf(headers) {
  const credentials = Authorization.parse(one(Array.from(headers), HEADER2));
  return credentials?.bearer() ?? refused3(new JwsError("malformed"), HEADER2);
}
function setOf(jwks) {
  try {
    return JwkSet.read(JSON.stringify(jwks ?? null));
  } catch {
    throw new Refused2("unusable_key");
  }
}
function read4(written5, what) {
  return asked(() => Compact.read(written5, MOST4), what);
}
function asked(ask, what) {
  try {
    return ask();
  } catch (error) {
    return refused3(error, what);
  }
}
function refused3(error, what) {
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
async function signed(token2, keys2, algorithm, what, fewest = FEWEST_RSA_BITS2) {
  const key = asked(() => token2.key(keys2, algorithm), what);
  if (key.public()?.takesFrom(FEWEST_RSA_BITS2) !== true) {
    throw new Refused2("unusable_key");
  }
  if (key.public()?.takesFrom(fewest) !== true) {
    throw new Refused2("unfit_key");
  }
  const checking2 = (named4, given, message, signature) => verify(named4, given, message, signature, FEWEST_RSA_BITS2);
  try {
    await token2.verify(checking2, algorithm, key);
  } catch (error) {
    refused3(error, what);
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
  const at2 = instant3(held2(claims, name3));
  if (at2 === void 0) {
    throw outside("not_whole");
  }
  return at2;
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
function cloudOf(given = "public") {
  if (!Object.hasOwn(BOT_FRAMEWORK_CLOUDS, given)) {
    throw new TypeError(`${JSON.stringify(given)} is no cloud of the Bot Framework`);
  }
  return given;
}
function endorsed(jwks, channel) {
  setOf(jwks);
  const listed5 = jwks.keys;
  return { keys: listed5.filter((key) => endorses(key, channel)) };
}
function endorses(key, channel) {
  const named4 = key?.endorsements;
  return Array.isArray(named4) && named4.includes(channel);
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
  passesOver(keyId) {
    return this.passedOver.includes(keyId);
  }
};
function endorsement(jwks, channel) {
  const kept2 = endorsed(jwks, channel);
  const listed5 = jwks.keys;
  const named4 = new Set(kept2.keys.map(idOf));
  const passedOver = [];
  for (const key of listed5) {
    const id = idOf(key);
    if (!endorses(key, channel) && id !== void 0 && !named4.has(id)) {
      named4.add(id);
      passedOver.push(id);
    }
  }
  const read5 = setOf(kept2).keys().map((key) => key.id() ?? null);
  return new BotFrameworkEndorsement(read5, passedOver);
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
var whole3 = (header3, prefix = "") => ({ as: "whole", header: header3, prefix });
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
var signed2 = (header3, prefix) => ({
  ...SIGNED2,
  carried: whole3(header3, prefix)
});
var inBase64 = (header3, prefix) => ({
  ...signed2(header3, prefix),
  encoding: "base64"
});
var STAMP_LABEL = "v1";
var stamped = (header3, label = STAMP_LABEL) => ({
  ...STAMPED,
  carried: { as: "stamped", header: header3, label }
});
var token = (header3) => ({ ...TOKEN2, carried: whole3(header3) });
var github = signed2("x-hub-signature-256", "sha256=");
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
  booking_experts: signed2("x-be-signature", "sha256="),
  /** Its documentation gives a delivery three minutes. */
  calendly: {
    ...stamped("calendly-webhook-signature"),
    time: { unit: "seconds", tolerance: 18e4 }
  },
  /** Interactions and webhook events. The key is the application's public key. */
  discord: {
    ...signed2("x-signature-ed25519"),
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
  leat: signed2("signature"),
  /** The key is the app's client secret. */
  linkedin: { ...signed2("x-li-signature"), content: [{ text: "hmacsha256=" }, "body"] },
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
  plug_and_pay: signed2("x-signature"),
  /**
   * As Stripe signs, with five minutes. Resos asks that a header with any entry beside `t` and
   * `v1` be refused; such an entry is passed over, as Stripe asks, since nobody signs it.
   */
  resos: stamped("resos-signature"),
  /** The key is the app's client secret. */
  shopify: inBase64("x-shopify-hmac-sha256"),
  slack: {
    ...signed2("x-slack-signature", "v0="),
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
  webinargeek: signed2("signature", "sha256="),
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
        ...signed2(scheme2.header, scheme2.prefix),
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
var LEEWAY = 60;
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
function rulesOf(check3) {
  const named4 = (given, what) => {
    if (!Array.isArray(given) || given.length === 0 || !given.every(isText)) {
      throw new TypeError(`an ID token is held to one ${what} at least, each a text`);
    }
    return given;
  };
  const seconds3 = (given) => {
    if (given !== void 0 && !(Number.isSafeInteger(given) && given >= 0)) {
      throw new TypeError("a duration is a whole number of seconds, from zero");
    }
    return given;
  };
  const algorithms = check3.algorithms ?? TOKEN_ALGORITHMS;
  if (!algorithms.every((one2) => TOKEN_ALGORITHMS.includes(one2))) {
    throw new TypeError(`a token is signed with ${TOKEN_ALGORITHMS.join(" or ")}`);
  }
  const claims = Object.entries(check3.claims ?? {});
  if (!claims.every(([, pattern]) => isText(pattern))) {
    throw new TypeError("a claim is held to a pattern that is a text");
  }
  const bits3 = (given) => {
    if (given !== void 0 && !(Number.isSafeInteger(given) && given >= 0)) {
      throw new TypeError("a number of bits is a whole number, from zero");
    }
    return given ?? 0;
  };
  const profile = check3.profile ?? "id_token";
  if (profile !== "id_token" && profile !== "jwt") {
    throw new TypeError("a token is held to the profile id_token or jwt");
  }
  const requireHashes = check3.requireHashes ?? false;
  if (typeof requireHashes !== "boolean") {
    throw new TypeError("whether a token carries its hashes is true or false");
  }
  return {
    profile,
    issuers: named4(check3.issuers, "issuer"),
    audiences: named4(check3.audiences, "audience"),
    party: check3.party,
    nonce: check3.nonce,
    accessToken: secretOf(check3.accessToken, "an access token"),
    code: secretOf(check3.code, "an authorization code"),
    requireHashes,
    algorithms,
    leeway: seconds3(check3.leeway) ?? LEEWAY,
    maxAge: seconds3(check3.maxAge),
    lifetime: seconds3(check3.lifetime),
    fewestRsaBits: Math.max(FEWEST_RSA_BITS2, bits3(check3.fewestRsaBits)),
    claims: claims.toSorted(([one2], [other]) => byBytes(one2, other))
  };
}
async function checkIdToken(check3) {
  const rules = rulesOf(check3);
  const keys2 = setOf(check3.jwks);
  const { token: token2, claims, algorithm } = readToken(check3, rules);
  await signed(token2, keys2, algorithm, WHAT, rules.fewestRsaBits);
  const input = utf8(token2.signingInput());
  const until2 = await believed(claims, rules, algorithm, secondAt(check3.clock.now()));
  const at2 = Math.min(until2 * 1e3, LATEST_TIMESTAMP_MILLIS);
  return new IdToken(
    String(field(claims, "iss")),
    field(claims, "sub"),
    (name3) => claimed2(claims, name3),
    {
      scheme: SCHEME,
      proof: "presented",
      id: `${SCHEME}:${hex(sha256(input))}`,
      until: new Date(at2)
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
function readToken(given, rules) {
  const token2 = read4(given.token.expose(), WHAT);
  const claims = jsonMembers(uniqueValue(token2.payload()));
  if (claims === void 0) {
    malformed5();
  }
  const algorithm = asked(() => token2.algorithm(rules.algorithms), WHAT);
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
  const until2 = timely(claims, rules, now);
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
  return until2;
}
function meant(claims, rules) {
  const audience = held2(claims, "aud");
  const named4 = typeof audience === "string" ? [audience] : audience;
  const accepted2 = (one2) => rules.audiences.includes(one2);
  if (!Array.isArray(named4) || named4.length === 0 || !named4.every(accepted2)) {
    throw new Refused2("wrong_audience");
  }
  const party = held2(claims, "azp");
  let issuedTo;
  if (party === void 0) {
    issuedTo = rules.party === void 0 && named4.length === 1;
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
  const until2 = expires + rules.leeway;
  const latest = now + rules.leeway;
  if (now >= until2) {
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
  return until2;
}
function whole4(value) {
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
  const number2 = whole4(value);
  return Number.isNaN(number2) ? void 0 : String(number2);
}
var MOST_PATTERN_BYTES = 4096;
function matches(pattern, claim) {
  if (utf8(pattern).length > MOST_PATTERN_BYTES) {
    return false;
  }
  const wanted = pattern.split("/");
  const parts2 = claim.split("/");
  return wanted.length === parts2.length && wanted.every((part, at2) => wildcards(part, String(parts2[at2])));
}
function wildcards(pattern, text) {
  const characters = Array.from(text);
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
          (character, at2) => matched[at2] === true && (wanted === "?" || wanted === character)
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
function secretOf(given, what) {
  const held3 = given;
  if (given !== void 0 && typeof held3?.expose !== "function") {
    throw new TypeError(`${what} is held as a Secret`);
  }
  return given;
}
function isText(value) {
  return typeof value === "string";
}

// packages/ts/webhook/src/sign.ts
var PrivateKey2 = class {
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
  const [signature, settings] = await signed3(vendor, key, { ...outgoing, body }, time2, id);
  const written5 = encoded(vendor.encoding, signature);
  const headers = carrying(vendor.carried, time2, written5);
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
function timeOf({ time: time2 }, at2) {
  const millis = instant2(at2);
  if (time2 !== void 0 && millis < 0) {
    throw new Unsigned("time");
  }
  return String(time2?.unit === "seconds" ? Math.floor(millis / 1e3) : millis);
}
function idOf2(id) {
  if (typeof id !== "string" || id === "" || id.includes(".")) {
    throw new Unsigned("no_id");
  }
  return id;
}
async function signed3(vendor, key, { body, sent }, time2, id) {
  const claim = { signatures: [], time: time2, ...id === void 0 ? {} : { id } };
  const hmac2 = vendor.algorithm === "SHA-1" || vendor.algorithm === "SHA-256";
  if (key instanceof PrivateKey2 === hmac2) {
    throw new Unsigned("wrong_key");
  }
  const named4 = key instanceof PrivateKey2 ? { secret: key.pem, id: key.id } : key;
  const covered = content(vendor, { body, sent }, claim, named4);
  if (covered === void 0) {
    throw new Unsigned("no_key_id");
  }
  if (key instanceof PrivateKey2) {
    const message = vendor.algorithm === "Ed25519" ? covered : sha256(covered);
    return [await ed25519(key.read(), message), void 0];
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
async function ed25519(key, message) {
  try {
    const signature = await ed25519Signed(key, message);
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
async function once(verified, seen, until2) {
  if (verified.id === null) {
    throw new Refused2("unidentified");
  }
  const last = Math.max(until2.getTime(), verified.until?.getTime() ?? 0);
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
async function insert(seen, id, until2) {
  try {
    return await seen.insert(id, until2);
  } catch (error) {
    throw unkept(error);
  }
}
function unkept(error) {
  return new Refused2("unkept", withheldText(String(error)));
}

// packages/ts/webhook/src/signature.ts
async function holds2(algorithm, key, content2, signature) {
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
  const [name3, listed5] = row(scheme2);
  const vendor = bounded(listed5, delivery);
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
  const [algorithm, keys2] = chosen(vendor, received);
  return proven(name3, { ...vendor, algorithm }, received, claim, keys2);
}
function bytes2(body) {
  if (!ArrayBuffer.isView(body)) {
    throw new TypeError("the body of a delivery is verified as the bytes that were received");
  }
  return new Uint8Array(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
}
function chosen({ algorithm, settings: header3 }, { headers, keys: keys2 }) {
  if (header3 === void 0) {
    return [algorithm, keys2];
  }
  const settings = all(headers, header3).length === 0 ? void 0 : trimmed2(one(headers, header3));
  const named4 = (wanted) => settings?.map((entry) => cut(entry, "=")).find((pair) => pair?.[0] === wanted)?.[1];
  const id = named4("key");
  const known = keys2.filter((key) => key.id === id);
  const hash = settings === void 0 ? algorithm : HASHES.get(named4("algorithm"));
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
async function proven(name3, vendor, delivery, claim, keys2) {
  let usable = true;
  for (const key of keys2) {
    const secret = keyBytes(vendor.key, exposed(key));
    const signed4 = content(vendor, delivery, claim, key);
    if (!secret || !signed4) {
      usable = false;
      continue;
    }
    const made = await Promise.all(
      claim.signatures.map((signature) => holds2(vendor.algorithm, secret, signed4, signature))
    );
    if (made.includes(true)) {
      const until2 = accepted(vendor, claim, delivery.clock);
      const proof = vendor.algorithm === "token" ? "presented" : "signed";
      const id = claim.id ?? (proof === "signed" ? hex(sha256(signed4)) : void 0);
      return { scheme: name3, proof, id: id === void 0 ? null : `${name3}:${id}`, until: until2 };
    }
  }
  throw new Refused2(usable ? "wrong_signature" : "unusable_key");
}
function accepted({ time: time2 }, { at: at2 }, clock) {
  if (!time2 || at2 === void 0) {
    return null;
  }
  const since = instant2(clock.now()) - at2;
  if (since > time2.tolerance) {
    throw outside("expired");
  }
  if (since < -time2.tolerance) {
    throw outside("issued_ahead");
  }
  return new Date(at2 + time2.tolerance);
}

// packages/ts/webhook/src/wasm.ts
var VERSION = "0.0.0";
var taken = handoff("webhook", VERSION, ["verify", "verifyToken", "once", "release"]);
var checking = handoff("webhook-id-token", VERSION, [
  "checkIdToken",
  "screenIdToken",
  "checkBotFramework",
  "botFrameworkEndorsement"
]);
var signing = handoff("webhook-sign", VERSION, ["sign"]);
var handles = /* @__PURE__ */ new WeakMap();
async function useWasm(given, options) {
  if (options?.required === true) {
    await requireWasm(given);
    return true;
  }
  const [verifies] = await Promise.all([
    taken.use(given),
    checking.use(given),
    signing.use(given)
  ]);
  return verifies;
}
async function requireWasm(given) {
  await Promise.all([
    taken.require(given),
    // What a build may leave out throws where it is called, and not here.
    checking.require(given).catch(() => void 0),
    signing.require(given).catch(() => void 0)
  ]);
}
function whyNot() {
  return taken.whyNot();
}
function whyNotCheckingIdTokens() {
  return checking.whyNot();
}
function whyNotSigning() {
  return signing.whyNot();
}
async function verify3(scheme2, delivery) {
  const asked2 = taken.module();
  if (asked2 === void 0) {
    return verify2(scheme2, delivery);
  }
  const [under] = row(scheme2);
  const body = bytes3(delivery.body);
  const secrets = [];
  const request = {
    ...typeof scheme2 === "string" ? { vendor: scheme2 } : { scheme: described2(scheme2) },
    headers: carried2(delivery.headers, secrets),
    // The keys, each handed to the module beside the request and to nothing else.
    keys: delivery.keys.map((key) => ({ secret: lent(exposed(key), secrets), id: key.id })),
    now: told(delivery.clock),
    // Each bound as the package's own code takes it, so the module is handed one it reads.
    tolerance: delivery.tolerance === void 0 ? void 0 : toleranceOf(delivery.tolerance),
    most_signatures: delivery.mostSignatures === void 0 ? void 0 : mostOf(delivery.mostSignatures),
    method: delivery.sent?.method,
    url: delivery.sent?.url
  };
  return kept(
    under,
    through2(() => asked2.verify(JSON.stringify(request), body, secrets))
  );
}
async function sign4(scheme2, key, outgoing) {
  const asked2 = signing.module();
  if (asked2 === void 0) {
    return sign3(scheme2, key, outgoing);
  }
  row(scheme2);
  const body = bodyOf(outgoing.body);
  const secrets = [];
  const request = {
    ...typeof scheme2 === "string" ? { vendor: scheme2 } : { scheme: described2(scheme2) },
    // The key to sign with, handed to the module beside the request and to nothing else.
    key: key instanceof PrivateKey2 ? { pem: lent(exposed({ secret: key.pem }), secrets), id: key.id } : { secret: lent(exposed(key), secrets), id: key.id },
    at: named3(outgoing.at),
    id: outgoing.id,
    method: outgoing.sent?.method,
    url: outgoing.sent?.url
  };
  const written5 = through(() => asked2.sign(JSON.stringify(request), body, secrets), unsigned2);
  return JSON.parse(written5);
}
function unsigned2(kind) {
  return UNSIGNED_KINDS.includes(kind) ? new Unsigned(kind) : void 0;
}
async function verifyToken2(delivery) {
  const asked2 = taken.module();
  if (asked2 === void 0) {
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
  return kept(
    SCHEME,
    through2(() => asked2.verifyToken(JSON.stringify(request), secrets))
  );
}
async function checkIdToken2(check3) {
  const asked2 = checking.module();
  if (asked2 === void 0) {
    return checkIdToken(check3);
  }
  const secrets = [];
  const request = {
    ...stated(check3, secrets),
    // Keys that are not there are none, which is what JSON says with `null`.
    jwks: check3.jwks ?? null
  };
  return tokenOf(through2(() => asked2.checkIdToken(JSON.stringify(request), secrets)));
}
async function verifyBotFramework(delivery) {
  const asked2 = checking.module();
  if (asked2 === void 0) {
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
  return tokenOf(through2(() => asked2.checkBotFramework(JSON.stringify(request), secrets)));
}
function botFrameworkEndorsement(jwks, channel) {
  const asked2 = checking.module();
  if (asked2 === void 0) {
    return endorsement(jwks, channel);
  }
  const written5 = JSON.stringify(jwks ?? null);
  const named4 = JSON.parse(through2(() => asked2.botFrameworkEndorsement(written5, channel)));
  return new BotFrameworkEndorsement(named4.endorsed, named4.passed_over);
}
function tokenOf(checked) {
  const said = JSON.parse(checked.said());
  const { issuer } = said;
  const subject = said.subject ?? void 0;
  const claim = (name3) => checked.claim(name3) ?? void 0;
  return new IdToken(issuer, subject, claim, kept(SCHEME, checked.verified()));
}
function screenIdToken2(screen) {
  const asked2 = checking.module();
  if (asked2 === void 0) {
    return screenIdToken(screen);
  }
  const secrets = [];
  const request = stated(screen, secrets);
  const written5 = through2(() => asked2.screenIdToken(JSON.stringify(request), secrets));
  const screened = JSON.parse(written5);
  return { issuer: screened.issuer, keyId: screened.key_id ?? void 0 };
}
function stated(given, secrets) {
  const rules = rulesOf(given);
  const maybe = (value) => value === void 0 ? void 0 : lent(value, secrets);
  return {
    token: lent(given.token.expose(), secrets),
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
    now: told(given.clock)
  };
}
async function once2(verified, seen, until2) {
  const last = until2.getTime();
  if (Number.isNaN(last)) {
    throw new TypeError("a delivery is remembered until a time, and this is none");
  }
  const module = taken.module();
  const handle = handles.get(verified);
  if (module === void 0 || handle === void 0) {
    return once(verified, seen, until2);
  }
  const latest = new Date(nearest2(last)).toISOString();
  let failed;
  const watched = {
    insert: async (id, at2) => {
      try {
        return await seen.insert(id, at2);
      } catch (error) {
        failed = unkept(error);
        throw error;
      }
    }
  };
  try {
    await module.once(handle, watched, latest);
  } catch (error) {
    throw failed ?? translated2(error, refusal);
  }
  return verified;
}
async function release2(verified, seen) {
  const module = taken.module();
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
    throw failed ?? translated2(error, refusal);
  }
}
function lent(value, secrets) {
  secrets.push(value);
  return secrets.length - 1;
}
function carried2(headers, secrets) {
  return Array.from(
    headers,
    ([name3, value]) => sameAscii(name3, "authorization") ? [name3, [{ secret: lent(value, secrets) }]] : [name3, value]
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
function named3(at2) {
  return new Date(instant2(at2)).toISOString();
}
function told(clock) {
  return named3(clock.now());
}
function kept(scheme2, handle) {
  const { proof, id, until: until2 } = JSON.parse(handle.proven());
  const verified = {
    scheme: scheme2,
    proof,
    id,
    until: until2 === null ? null : new Date(until2)
  };
  handles.set(verified, handle);
  return verified;
}
function through2(call) {
  return through(call, refusal);
}
function refusal(kind, _said, detail) {
  if (!KINDS4.includes(kind)) {
    return void 0;
  }
  const timing = TIMING_NAMES.find((one2) => one2 === detail["timing"]);
  return new Refused2(kind, detail["what"], timing);
}

// packages/ts/url/src/index.ts
var src_exports7 = {};
__export(src_exports7, {
  SPECIAL_SCHEMES: () => SPECIAL_SCHEMES,
  Url: () => Url,
  UrlError: () => UrlError,
  Userinfo: () => Userinfo,
  defaultPort: () => defaultPort,
  isSpecial: () => isSpecial
});

// packages/ts/url/src/tables.ts
var SPECIAL_SCHEMES = [
  ["ftp", 21],
  ["file", null],
  ["http", 80],
  ["https", 443],
  ["ws", 80],
  ["wss", 443]
];

// packages/ts/url/src/url.ts
var UrlError = class extends Error {
  name = "UrlError";
  /** The kind of refusal: the platform tells no two apart. */
  kind = "invalid";
  constructor() {
    super("the text is no URL");
  }
};
function isSpecial(scheme2) {
  return SPECIAL_SCHEMES.some(([special]) => special === scheme2);
}
function defaultPort(scheme2) {
  return SPECIAL_SCHEMES.find(([special]) => special === scheme2)?.[1] ?? void 0;
}
var IPV4 = /\.\d+$/u;
var Userinfo = class {
  #name;
  #word;
  constructor(name3, word) {
    this.#name = name3;
    this.#word = word;
  }
  /** The username, percent-encoded as the URL writes it. */
  exposeUsername() {
    return this.#name;
  }
  /** The password, percent-encoded as the URL writes it, where there is one. */
  exposePassword() {
    return this.#word;
  }
  /** Whether it holds a password. */
  hasPassword() {
    return this.#word !== void 0;
  }
  /** What it is shown as anywhere: `[REDACTED]`. */
  redacted() {
    return REDACTED;
  }
  toString() {
    return REDACTED;
  }
  toJSON() {
    return REDACTED;
  }
};
inspectedAsRedacted(Userinfo);
var Url = class _Url {
  #url;
  constructor(url) {
    this.#url = url;
  }
  /**
   * The URL `input` writes, on its own.
   *
   * @throws {UrlError} When `input` is no URL.
   */
  static parse(input) {
    return _Url.#read(input, void 0);
  }
  /**
   * The URL `input` writes, resolved against this one, as a browser resolves a link against the
   * page it is on.
   *
   * @throws {UrlError} When `input` is no URL, even against this one.
   */
  join(input) {
    return _Url.#read(input, this.#url);
  }
  static #read(input, base) {
    const url = URL.parse(input, base);
    if (url === null) {
      throw new UrlError();
    }
    return new _Url(url);
  }
  /** The URL's text, its login among it: the standard's `href`. */
  exposeHref() {
    return this.#url.href;
  }
  /** The scheme, in lower case, without its `:`. */
  scheme() {
    return this.#url.protocol.slice(0, -1);
  }
  /** Whether the scheme is special. */
  isSpecial() {
    return isSpecial(this.scheme());
  }
  /** What follows the scheme's `:`, where the platform's API leaves out what is absent. */
  #rest() {
    return this.#url.href.slice(this.#url.protocol.length);
  }
  /** Whether the URL has a host, which `//` after its scheme says. */
  #hasHost() {
    return this.#rest().startsWith("//");
  }
  /** The username and password, where the URL holds either. */
  userinfo() {
    const { username, password } = this.#url;
    if (username === "" && password === "") {
      return void 0;
    }
    return new Userinfo(username, password === "" ? void 0 : password);
  }
  /** The host, where the URL has one. */
  host() {
    if (!this.#hasHost()) {
      return void 0;
    }
    const text = this.#url.hostname;
    if (text === "") {
      return { kind: "empty", text };
    }
    if (text.startsWith("[")) {
      return { kind: "ipv6", text };
    }
    if (!this.isSpecial()) {
      return { kind: "opaque", text };
    }
    return { kind: IPV4.test(text) ? "ipv4" : "domain", text };
  }
  /** The host as the URL writes it, an IPv6 address in brackets: the standard's `hostname`. */
  hostStr() {
    return this.host()?.text;
  }
  /** The port, where the URL names one other than its scheme's default. */
  port() {
    return this.#url.port === "" ? void 0 : Number(this.#url.port);
  }
  /** The port, or the default port of a special scheme where it names none. */
  portOrKnownDefault() {
    return this.port() ?? defaultPort(this.scheme());
  }
  /** The path, as the URL writes it: the standard's `pathname`. */
  path() {
    return this.#url.pathname;
  }
  /** Whether the path is opaque, as that of `mailto:x` is: no host, and no `/` to start it. */
  hasOpaquePath() {
    return !this.#hasHost() && !this.#rest().startsWith("/");
  }
  /** The path's segments, parted by `/`, where the path is not opaque. */
  pathSegments() {
    if (this.hasOpaquePath()) {
      return void 0;
    }
    return this.path().slice(1).split("/");
  }
  /** The query, without its `?`, where the URL has one: an empty one too, as `a?` has. */
  query() {
    const { search, href } = this.#url;
    if (search !== "") {
      return search.slice(1);
    }
    const fragment = this.fragment();
    const end2 = fragment === void 0 ? href.length : href.length - fragment.length - 1;
    return href.slice(0, end2).endsWith("?") ? "" : void 0;
  }
  /** The fragment, without its `#`, where the URL has one: an empty one too, as `a#` has. */
  fragment() {
    const { hash, href } = this.#url;
    if (hash !== "") {
      return hash.slice(1);
    }
    return href.endsWith("#") ? "" : void 0;
  }
  /** The URL's origin as HTML serializes it, `null` where it is opaque. */
  origin() {
    return this.#url.origin;
  }
  /** The URL's text with its login, where it has one, written as `[REDACTED]`. */
  redacted() {
    const { href, username, password } = this.#url;
    if (username === "" && password === "") {
      return href;
    }
    const start = this.#url.protocol.length + 2;
    const at2 = href.indexOf("@", start);
    return `${href.slice(0, start)}${REDACTED}${href.slice(at2)}`;
  }
  toString() {
    return this.redacted();
  }
  toJSON() {
    return this.redacted();
  }
};
inspectedAsRedacted(Url);

// packages/ts/webpush/src/index.ts
var src_exports8 = {};
__export(src_exports8, {
  ANSWER_KINDS: () => ANSWER_KINDS,
  Answer: () => Answer,
  Endpoint: () => Endpoint,
  KINDS: () => KINDS5,
  MOST_ANSWER_BYTES: () => MOST_ANSWER_BYTES,
  MOST_ENDPOINT_BYTES: () => MOST_ENDPOINT_BYTES,
  MOST_SUBSCRIPTION_BYTES: () => MOST_SUBSCRIPTION_BYTES,
  MOST_TOPIC_CHARS: () => MOST_TOPIC_CHARS,
  MOST_TTL: () => MOST_TTL,
  Message: () => Message,
  Sender: () => Sender,
  Subscription: () => Subscription2,
  Topic: () => Topic,
  URGENCIES: () => URGENCIES,
  WebPushError: () => WebPushError,
  says: () => says2
});

// packages/ts/webpush/src/answer.ts
var ANSWER_KINDS = [
  "created",
  "gone",
  "too_large",
  "rate_limited",
  "unauthorized",
  "other"
];
var Answer = class _Answer {
  /** What it says. */
  kind;
  /** The status it was answered with. */
  status;
  /**
   * How long the push service asks to be left alone, in nanoseconds, by its `Retry-After` as
   * http's `retryAfterOf` reads it, where it is rate limited or answered another status and says.
   */
  retryAfter;
  constructor(kind, status, retryAfter2) {
    this.kind = kind;
    this.status = status;
    this.retryAfter = retryAfter2;
  }
  /** The answer `response`. */
  static read(response) {
    const { status } = response;
    const kind = kindOf3(status);
    const waits = kind === "rate_limited" || kind === "other";
    return new _Answer(kind, status, waits ? retryAfterOf(response) : void 0);
  }
  /** Whether the subscription is gone, and is to be dropped. */
  isGone() {
    return this.kind === "gone";
  }
};
function kindOf3(status) {
  if (status >= 200 && status <= 299) {
    return "created";
  }
  switch (status) {
    case 404:
    case 410:
      return "gone";
    case 413:
      return "too_large";
    case 429:
      return "rate_limited";
    case 401:
    case 403:
      return "unauthorized";
    default:
      return "other";
  }
}

// packages/ts/webpush/src/bounds.ts
var MOST_ENDPOINT_BYTES = 2048;
var MOST_SUBSCRIPTION_BYTES = 4096;
var MOST_TOPIC_CHARS = 32;
var MOST_TTL = 2 ** 31;
var MOST_ANSWER_BYTES = 16 * 1024;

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
    const { retryAfter: retryAfter2, cause } = this;
    return { retryAfterMs: retryAfter2 === void 0 ? void 0 : retryAfter2 * 1e3, cause };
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

// packages/ts/webpush/src/error.ts
var SAYS24 = {
  endpoint: `the endpoint is not an https URL with a host, no login and no fragment, of at most ${MOST_ENDPOINT_BYTES} bytes`,
  subscription: `the subscription is not a JSON object of at most ${MOST_SUBSCRIPTION_BYTES} bytes with an endpoint and the keys p256dh and auth as text`,
  keys: "the browser's p256dh or auth cannot be read",
  topic: `a topic is 1 to ${MOST_TOPIC_CHARS} letters, digits, - and _`,
  ttl: `a push service keeps a message for at most ${MOST_TTL} seconds`,
  too_long: `the payload and its padding are longer than the ${MOST_PUSH_BYTES} bytes a push message holds`,
  lifetime: "a VAPID token is good for at least a second and at most 24 hours",
  sealing: "the payload could not be sealed for the browser",
  signing: "the VAPID token could not be signed with the key"
};
var KINDS5 = Object.keys(SAYS24);
var UNSENT = "Nothing was sent to the push service.";
var EXPLAINED = {
  endpoint: [
    "The subscription's endpoint is not a push service's URL.",
    "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an https URL with a host and no login."
  ],
  subscription: [
    "The subscription is not one a browser writes.",
    "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh and auth."
  ],
  keys: [
    "The subscription's keys cannot be read.",
    "Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as it wrote them, in base64url."
  ],
  topic: [
    "The topic is not one a push service takes.",
    "Name the topic with 1 to 32 letters, digits, - and _."
  ],
  ttl: [
    "The message is asked to be kept longer than a push service reads.",
    "Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most whatever it is asked."
  ],
  too_long: [
    "The message is too long for one push.",
    "Send less in the message, or less padding, and have the service worker fetch the rest when it arrives."
  ],
  lifetime: [
    "The VAPID token would not last as long as a push service allows.",
    "Have each token last at least a second and at most 24 hours; 12 hours is usual."
  ],
  sealing: [
    "The message could not be sealed for the browser.",
    "Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send from a host that has a source of random bytes."
  ],
  signing: [
    "The VAPID token could not be signed with the application server's key.",
    "Give the key with its own public half, as the Web Push library that made it wrote the pair."
  ]
};
function says2(kind) {
  return SAYS24[kind];
}
var WebPushError = class extends Error {
  name = "WebPushError";
  /** What went wrong, the same in every language. */
  kind;
  /** The refusal of a browser's key, where that is why. */
  key;
  /** The refusal of the implementation of the ports, where that is why. */
  crypto;
  /** @internal */
  constructor(kind, refusal2 = {}) {
    const cause = refusal2.key ?? refusal2.crypto;
    super(cause === void 0 ? SAYS24[kind] : `${SAYS24[kind]}: ${cause.message}`, { cause });
    this.kind = kind;
    this.key = refusal2.key;
    this.crypto = refusal2.crypto;
  }
  explain(code) {
    const [what, todo] = EXPLAINED[this.kind];
    return new Problem(code, what, UNSENT, todo, this.message);
  }
};

// packages/ts/webpush/src/endpoint.ts
var HTTPS2 = "https://";
var SHOWN2 = "a push endpoint's path";
var Endpoint = class _Endpoint {
  #base;
  constructor(base) {
    this.#base = base;
  }
  /**
   * The endpoint `text`. It throws a {@link WebPushError} of `endpoint` where it is longer than
   * {@link MOST_ENDPOINT_BYTES} bytes of UTF-8, or not an `https` URL with a host and no login or
   * fragment.
   */
  static of(text) {
    if (longerThan(text, MOST_ENDPOINT_BYTES)) {
      throw new WebPushError("endpoint");
    }
    try {
      return new _Endpoint(Base.endpoint(text, "refused"));
    } catch (error) {
      throw error instanceof BaseError ? new WebPushError("endpoint") : error;
    }
  }
  /**
   * Its origin, as a VAPID token's `aud` names it: `https://`, the host in lower case, and a port
   * that is not 443.
   */
  origin() {
    return this.#base.origin();
  }
  /**
   * Its host in lower case, without its port, an IPv6 literal in its brackets: what a caller
   * checks against the push services it trusts.
   */
  host() {
    const authority2 = this.origin().slice(HTTPS2.length);
    const colon = authority2.indexOf(":", authority2.indexOf("]") + 1);
    return colon === -1 ? authority2 : authority2.slice(0, colon);
  }
  /** The endpoint as it was given, for the client that posts to it. */
  expose() {
    return this.#base.asStr();
  }
  /**
   * @internal The URL a request is sent to, as it was given: its origin plain and the rest a
   * secret where it starts with its origin as the origin is written, and the whole a secret where
   * it does not, as where its host is written in capitals. The secret is named `SHOWN`.
   */
  url() {
    return led(this.expose(), SHOWN2);
  }
  /** Its origin, and not the rest. */
  toJSON() {
    return { origin: this.origin() };
  }
};

// packages/ts/webpush/src/message.ts
var URGENCIES = ["very-low", "low", "normal", "high"];
var TOPIC = new RegExp(`^[A-Za-z0-9_-]{1,${MOST_TOPIC_CHARS}}$`);
var Topic = class _Topic {
  #text;
  constructor(text) {
    this.#text = text;
  }
  /**
   * The topic `text`: 1 to {@link MOST_TOPIC_CHARS} characters of base64url's alphabet, which is
   * what RFC 8030 has a push service take; one answers 400 to any other. It throws a
   * {@link WebPushError} of `topic` where it is not one.
   */
  static of(text) {
    if (!TOPIC.test(text)) {
      throw new WebPushError("topic");
    }
    return new _Topic(text);
  }
  /** The topic as it was given. */
  text() {
    return this.#text;
  }
};
var Message = class _Message {
  #payload;
  #ttl;
  #urgency;
  #topic;
  #padding;
  constructor(payload, ttl, urgency = "normal", topic, padding = 0) {
    this.#payload = payload;
    this.#ttl = ttl;
    this.#urgency = urgency;
    this.#topic = topic;
    this.#padding = padding;
  }
  /** The message `payload`, kept `ttl` seconds. */
  static of(payload, ttl) {
    return new _Message(payload, ttl);
  }
  /** A message without a payload, kept `ttl` seconds: it wakes the service worker, and carries no body. */
  static wake(ttl) {
    return new _Message(void 0, ttl);
  }
  /** The same message at `urgency`. */
  withUrgency(urgency) {
    return new _Message(this.#payload, this.#ttl, urgency, this.#topic, this.#padding);
  }
  /** The same message under `topic`. */
  withTopic(topic) {
    return new _Message(this.#payload, this.#ttl, this.#urgency, topic, this.#padding);
  }
  /** The same message with `padding` zero bytes after its payload, so its length says less. */
  padded(padding) {
    return new _Message(this.#payload, this.#ttl, this.#urgency, this.#topic, padding);
  }
  /** What is pushed, where there is a payload. */
  payload() {
    return this.#payload;
  }
  /**
   * How long the push service keeps it, in seconds, as it was given; it is sent in whole
   * seconds, as the Rust crate counts a `Duration`.
   */
  ttl() {
    return this.#ttl;
  }
  urgency() {
    return this.#urgency;
  }
  topic() {
    return this.#topic;
  }
  /** How many zero bytes are sealed after the payload. */
  padding() {
    return this.#padding;
  }
  /** How it is to be held, and the payload by its length alone. */
  toJSON() {
    return {
      payload: this.#payload?.length ?? null,
      ttl: this.#ttl,
      urgency: this.#urgency,
      topic: this.#topic?.text() ?? null,
      padding: this.#padding
    };
  }
};

// packages/ts/webpush/src/send.ts
var sealed = (to, plain, padding) => sealPush(to, plain, padding);
var Sender = class _Sender {
  #clock;
  #key;
  #contact;
  #lifetime;
  #sign;
  #seal;
  /** The sender with `key` and `contact`, whose tokens are counted from the time `clock` gives. */
  constructor(clock, key, contact, options = {}) {
    this.#clock = clock;
    this.#key = key;
    this.#contact = contact;
    this.#lifetime = options.lifetime ?? LIFETIME;
    this.#sign = options.sign ?? sign2;
    this.#seal = options.seal ?? sealed;
  }
  /** The same sender, its tokens lasting `seconds`. */
  lasting(seconds3) {
    return new _Sender(this.#clock, this.#key, this.#contact, {
      lifetime: seconds3,
      sign: this.#sign,
      seal: this.#seal
    });
  }
  /** The key it signs with, whose public half a browser subscribes with. */
  key() {
    return this.#key;
  }
  /**
   * The request that pushes `message` to `to`, which the caller's client sends: a `POST` to its
   * endpoint, all of it but its origin held as a secret, with the `TTL` in whole
   * seconds, the `Urgency`, the `Topic` where there is one, and with a payload the body sealed in
   * `aes128gcm` with its `Content-Encoding`, and the VAPID `Authorization`. It reads at most
   * {@link MOST_ANSWER_BYTES} of the answer. What the caller asked is checked before anything is
   * sealed or signed.
   *
   * It throws a {@link WebPushError} of `ttl`, `too_long`, `endpoint` where the endpoint's origin
   * is longer than a token names, `lifetime`, `sealing` and `signing`, in that order.
   */
  async request(to, message) {
    const ttl = message.ttl();
    if (!Number.isFinite(ttl) || ttl < 0 || Math.floor(ttl) > MOST_TTL) {
      throw new WebPushError("ttl");
    }
    const payload = message.payload();
    const padding = message.padding();
    if (payload !== void 0 && (!Number.isSafeInteger(padding) || padding < 0 || payload.length > MOST_PUSH_BYTES - padding)) {
      throw new WebPushError("too_long");
    }
    let claims;
    try {
      claims = Claims.of(
        to.endpoint.origin(),
        this.#contact,
        this.#clock.now(),
        this.#lifetime
      );
    } catch (error) {
      if (error instanceof VapidError) {
        throw new WebPushError(error.kind === "lifetime" ? "lifetime" : "endpoint");
      }
      throw error;
    }
    let body;
    try {
      body = payload === void 0 ? void 0 : await this.#seal(to.keys, payload, padding);
    } catch (error) {
      throw refused4("sealing", error);
    }
    let token2;
    try {
      token2 = await vapidToken(this.#sign, this.#key, claims);
    } catch (error) {
      throw refused4("signing", error);
    }
    const headers = [
      ["TTL", SecretText.of(String(Math.floor(ttl)))],
      ["Urgency", SecretText.of(message.urgency())]
    ];
    const topic = message.topic();
    if (topic !== void 0) {
      headers.push(["Topic", SecretText.of(topic.text())]);
    }
    if (body !== void 0) {
      headers.push(
        ["Content-Encoding", SecretText.of("aes128gcm")],
        ["Content-Type", SecretText.of("application/octet-stream")]
      );
    }
    headers.push(["Authorization", vapidAuthorization(token2, this.#key)]);
    return httpRequest({
      method: "POST",
      url: to.endpoint.url(),
      headers,
      body,
      mostBytes: MOST_ANSWER_BYTES
    });
  }
  /** The key by its public half, the contact and the lifetime, and never the private half. */
  toJSON() {
    return {
      key: this.#key.applicationServerKey(),
      contact: this.#contact.text(),
      lifetime: this.#lifetime
    };
  }
};
function refused4(kind, error) {
  return error instanceof CryptoError ? new WebPushError(kind, { crypto: error }) : error;
}

// packages/ts/webpush/src/subscription.ts
var AUTH = "auth";
var Subscription2 = class _Subscription {
  /** Where its pushes are posted. */
  endpoint;
  /** The keys a payload is sealed for. */
  keys;
  constructor(endpoint, keys2) {
    this.endpoint = endpoint;
    this.keys = keys2;
  }
  /**
   * The subscription of the three values a browser writes: the endpoint, and the keys in
   * base64url, the `auth` secret a secret. A key written with base64's padding is the same key.
   * It throws a {@link WebPushError} of `endpoint`, which is asked first, and of `keys` where
   * `p256dh` or then `auth` cannot be read, with the key's refusal, which names the secret.
   */
  static fromBase64url(endpoint, p256dh, auth) {
    const read5 = Endpoint.of(endpoint);
    try {
      const point = AgreementPublicKey.fromBase64url(unpadded2(p256dh));
      const bare = unpadded2(auth.expose());
      const secret = AuthSecret.fromBase64url(new Secret(bare, auth.name));
      return new _Subscription(read5, new Subscription(point, secret));
    } catch (error) {
      throw error instanceof KeyError ? new WebPushError("keys", { key: error }) : error;
    }
  }
  /**
   * The subscription of the JSON a browser's `PushSubscription.toJSON()` writes: an object with
   * the `endpoint` and the `keys` `p256dh` and `auth` as text. Other members, such as
   * `expirationTime`, are passed over, and of a member written twice the last is read, as the
   * Rust crate reads it. The auth secret is named `auth`. It throws a {@link WebPushError} of
   * `subscription` where the JSON is longer than {@link MOST_SUBSCRIPTION_BYTES} bytes, nested
   * deeper than is read, or not that shape, and as {@link Subscription.fromBase64url} refuses the
   * values.
   */
  static fromJson(json) {
    if (longerThan(json, MOST_SUBSCRIPTION_BYTES)) {
      throw new WebPushError("subscription");
    }
    const object2 = jsonObject(json);
    const keys2 = member2(object2, "keys");
    const endpoint = member2(object2, "endpoint");
    const p256dh = member2(keys2, "p256dh");
    const auth = member2(keys2, AUTH);
    if (typeof endpoint !== "string" || typeof p256dh !== "string" || typeof auth !== "string") {
      throw new WebPushError("subscription");
    }
    return _Subscription.fromBase64url(endpoint, p256dh, Secret.named(AUTH, auth));
  }
};
function member2(value, name3) {
  return typeof value === "object" && value !== null && !Array.isArray(value) && Object.hasOwn(value, name3) ? value[name3] : void 0;
}
function unpadded2(text) {
  const once3 = text.endsWith("=") ? text.slice(0, -1) : text;
  return once3.endsWith("=") ? once3.slice(0, -1) : once3;
}

// packages/ts/clock/src/index.ts
var src_exports9 = {};
__export(src_exports9, {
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
  constructor(at2) {
    this.#at = at2.getTime();
  }
  now() {
    return new Date(this.#at);
  }
  /** It tells `at` from now on, forwards or back, as a host does that sets its own clock. */
  set(at2) {
    this.#at = at2.getTime();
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
      await new Promise((resolve2) => {
        setTimeout(resolve2, turn);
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

// target/lunarlight-web/.stage/web/signing.ts
var signing_exports = {};
__export(signing_exports, {
  DrawError: () => DrawError,
  drawn: () => drawn,
  publicOf: () => publicOf,
  sealPush: () => sealPush,
  sign: () => sign2,
  verify: () => verify
});

// target/lunarlight-web/.stage/web/index.ts
var ENGINES = ["webhook"];
async function requireExports(started) {
  await requireWasm(started);
}
function whyNot2() {
  const why = Object.entries({
    webhook: whyNot(),
    "webhook-id-token": whyNotCheckingIdTokens(),
    "webhook-sign": whyNotSigning()
  }).filter((entry) => entry[1] !== void 0);
  return why.length === 0 ? void 0 : Object.fromEntries(why);
}

export {
  src_exports,
  src_exports2,
  src_exports3,
  src_exports4,
  src_exports5,
  ModuleRequired,
  src_exports6,
  src_exports7,
  src_exports8,
  src_exports9,
  signing_exports,
  ENGINES,
  requireExports,
  whyNot2 as whyNot
};
