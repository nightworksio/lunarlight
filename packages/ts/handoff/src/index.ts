/**
 * How a package takes the wasm module, and how it reads what the module throws.
 *
 * Internal to the Lunarlight packages that hand their work to the module. Each of them keeps the
 * module it was given, refuses one that does not match it, and translates the module's errors into
 * its own: this is the one copy of that, so no two of them can come to differ.
 */

export { type Handoff, ModuleRequired, handoff } from './handoff.ts';
export { type Holding, opened } from './holding.ts';
export { type Detail, FAULT, Fault, type Own, through, translated } from './thrown.ts';
