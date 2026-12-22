export * from './index.ts';
/**
 * Starts the module that ships beside the package and requires it of webhook, once
 * for as long as the process runs; later calls answer the first. Rejects with a `ModuleRequired`
 * where it refuses it.
 */
export declare function requireModule(): Promise<void>;
