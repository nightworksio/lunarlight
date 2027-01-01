/**
 * A JSON document checked against a JSON Schema (draft 2020-12), the schema read into a model of
 * types, and two such models compared for what a change breaks, as the Rust crate
 * `lunarlight-schema` does each; the shared vectors in `vectors/schema`, the official JSON Schema
 * Test Suite's among them, hold both to that.
 */

export { Every, Failure, Unmet } from './check.ts';
export { type Change, compare, type What } from './compare.ts';
export { Schema } from './compile.ts';
export {
    BOUNDS,
    type Bound,
    KINDS,
    type Kind,
    type Past,
    type Place,
    SchemaError,
    says,
} from './error.ts';
export { DIALECT, KEYWORDS } from './keyword.ts';
export {
    BYTES,
    type Bounds,
    DEPTH,
    DOCUMENTS,
    Limits,
    MOST_DEPTH,
    NESTING,
    PATTERN,
    SCHEMAS,
    WORK,
} from './limits.ts';
export {
    type Constant,
    type Definition,
    type Field,
    isStrings,
    Model,
    type Preset,
    plain,
    type Rest,
    type Shape,
    type Struct,
    type Type,
    type Variant,
} from './model.ts';
