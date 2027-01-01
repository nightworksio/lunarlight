// The wasm module as a package's vectors run through it, and the count that proves they reached it.
//
// A package that hands its work to the module answers as one that does not: that is the point of both.
// So the answers cannot show which code gave them, and a package whose hand-off is broken passes every
// vector with its own code. The module is therefore handed over inside a count: every function and
// class it exports, and every method of every object those give back, adds one to the count when it is
// called. The package reaches the module only through what it was given, so a case that leaves the
// count where it was did not reach the module.
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { repository } from './files.ts';
import type { Answer } from './vectors.ts';

/** The exports of a build of the module, started. */
export type Exports = Readonly<Record<string, unknown>>;

/**
 * The build of the module with `engines`, as `bindings/wasm/build.sh` wrote it, started. It fails
 * where there is none, since a run through the module without one would prove nothing.
 */
export async function built(engines: string): Promise<Exports> {
    const target = resolve(repository, process.env['CARGO_TARGET_DIR'] ?? 'target');
    const directory = join(target, 'wasm-bindgen', engines);
    const glue = (await import(pathToFileURL(join(directory, 'engines.js')).href)) as Exports & {
        initSync(options: { module: BufferSource }): unknown;
    };
    glue.initSync({ module: readFileSync(join(directory, 'engines_bg.wasm')) });
    return glue;
}

/** A module, and how often anything of it was called. */
export interface Counted {
    readonly module: Exports;
    /** How often a function, a class or a method of the module was called so far. */
    readonly calls: () => number;
}

/** `module` inside a count of every call into it. */
export function counted(module: Exports): Counted {
    let calls = 0;
    const wrapped = new WeakMap<object, object>();
    const wrap = (value: unknown): unknown => {
        if (value instanceof Promise) {
            return value.then(wrap);
        }
        // Bytes are answers and not objects of the module.
        if (
            (typeof value !== 'object' && typeof value !== 'function') ||
            value === null ||
            ArrayBuffer.isView(value)
        ) {
            return value;
        }
        // So is a list, whose own methods are no work of the module: what it holds is counted.
        if (Array.isArray(value)) {
            return value.map((held: unknown) => wrap(held));
        }
        const known = wrapped.get(value);
        if (known !== undefined) {
            return known;
        }
        const proxy = new Proxy(value, {
            apply(target, self: unknown, args: unknown[]) {
                calls++;
                return wrap(Reflect.apply(target as (...args: unknown[]) => unknown, self, args));
            },
            construct(target, args: unknown[]) {
                calls++;
                return wrap(
                    Reflect.construct(target as new (...args: unknown[]) => object, args),
                ) as object;
            },
            get(target, name) {
                const held: unknown = Reflect.get(target, name);
                // What can never change, such as a class's prototype, is what it is: a proxy may not
                // say otherwise.
                const own = Reflect.getOwnPropertyDescriptor(target, name);
                if (own?.configurable === false && own.writable === false) {
                    return held;
                }
                // A method is called on the object it belongs to, which the glue reads its pointer
                // from, and not on the count around it.
                return typeof held === 'function' && typeof target === 'object'
                    ? wrap((held as (...args: unknown[]) => unknown).bind(target))
                    : wrap(held);
            },
        });
        wrapped.set(value, proxy);
        return proxy;
    };
    // A copy, as the exports of a module are its own and no proxy may answer for them.
    return { module: wrap({ ...module }) as Exports, calls: () => calls };
}

/**
 * `answer`, which fails a case that does not call into the module at least once. What it throws has
 * no kind, so no vector expects it.
 */
export function reaching(count: Counted, answer: Answer): Answer {
    return async (input) => {
        const before = count.calls();
        const answered: unknown = await answer(input);
        if (count.calls() === before) {
            throw new Error('the case was answered without the module');
        }
        return answered;
    };
}

/** `answer`, which fails a case that calls into the module at all. */
export function passing(count: Counted, answer: Answer): Answer {
    return async (input) => {
        const before = count.calls();
        const answered: unknown = await answer(input);
        if (count.calls() !== before) {
            throw new Error('the case reached a module that was refused');
        }
        return answered;
    };
}

/** `module`, which says it carries every engine at `version`, as a module of another release does. */
export function versioned(module: Exports, version: string): Exports {
    const versions = JSON.parse((module['versions'] as () => string)()) as Record<string, string>;
    const other = Object.fromEntries(Object.keys(versions).map((engine) => [engine, version]));
    return { ...module, versions: () => JSON.stringify(other) };
}

/** `module` without `name`, as a build without that engine is. */
export function without(module: Exports, ...names: string[]): Exports {
    return Object.fromEntries(Object.entries(module).filter(([name]) => !names.includes(name)));
}
