/**
 * Files other programs own, edited a value at a time with every other character as it was, as the
 * Rust crate `lunarlight-config` edits them.
 *
 * - {@link Dotenv} reads an environment file as Docker Compose reads it, and sets a value so that
 *   Compose reads back exactly that value and expands nothing in it.
 * - {@link Ini} reads an INI file as Qt's settings do, each value an {@link IniValue} of the type Qt
 *   reads, and sets a value as Qt writes it.
 * - {@link Toml} is the toml package's file: it reads a TOML file's structure as a TOML reader
 *   does, a table or a key defined twice refused among it, and sets a value at a key path, adds one
 *   where the file has none, takes one out, pushes an item onto an array or an array of tables,
 *   clears a table and splices in another file's table with its own characters, a
 *   {@link TomlValue} of the types every language reads alike, a whole table among them, with
 *   every other character as it was. It is read within these {@link Limits}, and its refusal is a
 *   {@link TomlError}, which `ConfigError.fromToml` makes this package's.
 * - {@link Php} reads a PHP file that returns an array, as a framework's settings and translations
 *   are written, each value a {@link PhpValue}: a text, an array, or an expression it keeps and
 *   never writes; and edits it as {@link Toml} is edited, with every other character as it was.
 * - {@link get} and {@link set} reach a value by a dotted path, which {@link dotted} reads, in a
 *   YAML, an INI, a `.env`, a TOML, a PHP, a JSON or an XML file alike. YAML, TOML and JSON are read
 *   and edited by the packages of those names. In XML a path names an element by its name from the
 *   root's on, or an attribute as `@name`.
 * - {@link Regions} are blocks of another program's file the caller writes and owns.
 * - {@link Marker} is the first line of a file the caller writes whole, with the SHA-256 of the rest.
 * - `ConfigError.toml` reads a TOML reader's refusal of a program's own settings into the line, the
 *   column and the key path of the setting it is at, and its message into a {@link TomlReason}.
 *   `ConfigError.tomlSetting` goes the other way, for a setting the program refuses by a check of
 *   its own after the reader took it: from its key path to the place it is written. Each carries
 *   its reason's `fix`, a short sentence that says how to put it right.
 * - A {@link ConfigError} names its reason by the word every language uses, and never quotes the
 *   file.
 */

export { Dotenv } from './dotenv.ts';
export { ConfigError, type Reason } from './error.ts';
export { Ini } from './ini.ts';
export { type IniKind, IniValue } from './qt.ts';
export { BYTES, LINES, Limits } from './limits.ts';
export { Marker, Standing } from './marker.ts';
export { dotted, type Format, get, set } from './path.ts';
export { Php } from './php.ts';
export { MOST_DEPTH as PHP_MOST_DEPTH, type PhpReason } from './php-scan.ts';
export { type PhpKind, PhpValue } from './php-value.ts';
export { Regions } from './regions.ts';
export { DotenvValue } from './value.ts';
export { XML_MOST_DEPTH, type XmlReason } from './xml-reason.ts';
export {
    MOST_DEPTH as TOML_MOST_DEPTH,
    Toml,
    TomlError,
    type ValueKind as TomlKind,
    type Reason as TomlReason,
    Value as TomlValue,
} from '@nightworksio/lunarlight-toml';
