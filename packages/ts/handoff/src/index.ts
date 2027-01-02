/**
 * How a package takes the wasm module, and how it reads what the module throws.
 *
 * Internal to the Lunarlight packages that hand their work to the module. Each of them keeps the
 * module it was given, refuses one that does not match it, and translates the module's errors into
 * its own: this is the one copy of that, so no two of them can come to differ.
 */

export {
    type Handoff,
    ModuleRequired,
    type RequireWasm,
    type UseWasm,
    type WhyNot,
    handoff,
} from './handoff.ts';
export { type Holding, opened } from './holding.ts';
export { type Instant, dateOf, instantOf } from './instant.ts';
export { type Detail, type Exports, Fault, type Own, settled, through } from './thrown.ts';
