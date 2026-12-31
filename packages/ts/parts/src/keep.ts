// Values kept in the storage of a page that is handed in.

import { nameOf } from './copy.ts';
import { type Area, type Refused, type Shelf, unkeptBy } from './keeping.ts';

/** What is asked of a browser's storage, which a `Storage` has. */
export interface KeptStorage {
    readonly length: number;
    key(index: number): string | null;
    getItem(key: string): string | null;
    setItem(key: string, value: string): void;
    removeItem(key: string): void;
}

/** What a page has of storage, which a browser's `window` has. Reading either may throw. */
export interface StoragePage {
    readonly localStorage?: KeptStorage | null;
    readonly sessionStorage?: KeptStorage | null;
}

/** What `done` answers, or why it threw. */
function asked<T>(done: () => T): { readonly done: T } | Refused {
    try {
        return { done: done() };
    } catch (error_) {
        return { unkept: unkeptBy(nameOf(error_)) };
    }
}

/** The storage of `area` of `page`, its `window`, or why there is none. It never throws. */
export function storageOf(page: StoragePage, area: Area): KeptStorage | Refused {
    const read = asked(() => (area === 'local' ? page.localStorage : page.sessionStorage));
    if ('unkept' in read) {
        return read;
    }
    return read.done ?? { unkept: 'missing' };
}

/**
 * Keeps `value` as `name` of `shelf` in `storage`, and answers why where it did not. It never
 * throws. A value is a text, and a secret has no way in but its `expose`, which nothing should call
 * for this.
 */
export function keep(
    storage: KeptStorage,
    shelf: Shelf,
    name: string,
    value: string,
): Refused | undefined {
    const key = shelf.keep(name, value);
    if ('unkept' in key) {
        return key;
    }
    const done = asked(() => {
        storage.setItem(key.key, value);
    });
    return 'unkept' in done ? done : undefined;
}

/** The value kept as `name` of `shelf` in `storage`, none where nothing is, or why it is not read. */
export function kept(
    storage: KeptStorage,
    shelf: Shelf,
    name: string,
): { readonly value?: string } | Refused {
    const key = shelf.key(name);
    if ('unkept' in key) {
        return key;
    }
    const read = asked(() => storage.getItem(key.key));
    if ('unkept' in read) {
        return read;
    }
    return read.done === null ? {} : { value: read.done };
}

/** Takes the value kept as `name` of `shelf` out of `storage`, and answers why where it did not. */
export function forget(storage: KeptStorage, shelf: Shelf, name: string): Refused | undefined {
    const key = shelf.key(name);
    if ('unkept' in key) {
        return key;
    }
    const done = asked(() => {
        storage.removeItem(key.key);
    });
    return 'unkept' in done ? done : undefined;
}

/** The names `shelf` keeps a value under in `storage`, in the storage's order. */
export function names(storage: KeptStorage, shelf: Shelf): string[] {
    const read = asked(() => {
        const found: string[] = [];
        for (let at = 0; at < storage.length; at += 1) {
            // A key another tab took away as they are read is null, and no name.
            const key = storage.key(at);
            const name = key === null ? undefined : shelf.nameOf(key);
            if (name !== undefined) {
                found.push(name);
            }
        }
        return found;
    });
    return 'unkept' in read ? [] : read.done;
}
