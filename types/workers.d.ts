export * from './index.ts';
/**
 * Starts the module that ships beside the package and requires it of every package of sign-in, once
 * for as long as the isolate lives; later calls answer the first. Rejects with a `ModuleRequired`
 * where a package refuses it.
 */
export declare function requireModule(): Promise<void>;
