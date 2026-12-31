import { expect, test } from 'vitest';

import {
    type KeptStorage,
    Shelf,
    type StoragePage,
    forget,
    keep,
    kept,
    names,
    storageOf,
} from '../src/index.ts';

/** An error a browser throws, by its name. */
function thrown(name: string): Error {
    const error = new Error(name);
    error.name = name;
    return error;
}

/** A storage that holds what it is given, and throws `refusing` on each write while it is set. */
function storage(): { readonly storage: KeptStorage; refusing?: string } {
    const held = new Map<string, string>();
    const made: { readonly storage: KeptStorage; refusing?: string } = {
        storage: {
            get length(): number {
                return held.size;
            },
            key: (index) => [...held.keys()][index] ?? null,
            getItem: (key) => held.get(key) ?? null,
            setItem(key, value) {
                if (made.refusing !== undefined) {
                    throw thrown(made.refusing);
                }
                held.set(key, value);
            },
            removeItem(key) {
                held.delete(key);
            },
        },
    };
    return made;
}

/** The shelf of `prefix`, which is one. */
function shelf(prefix: string): Shelf {
    const made = Shelf.of(prefix);
    if (!(made instanceof Shelf)) {
        throw new TypeError(`${prefix} is refused: ${made.unkept}`);
    }
    return made;
}

test('a value is kept under its shelf, read, listed and forgotten', () => {
    const { storage: held } = storage();
    const editor = shelf('editor');
    expect(keep(held, editor, 'draft', 'Dear all,')).toBeUndefined();
    held.setItem('other:draft', 'theirs');
    held.setItem('editor:api-token', 'an older page wrote it');
    expect(kept(held, editor, 'draft')).toEqual({ value: 'Dear all,' });
    expect(kept(held, editor, 'title')).toEqual({});
    expect(names(held, editor)).toEqual(['draft']);
    expect(forget(held, editor, 'draft')).toBeUndefined();
    expect(kept(held, editor, 'draft')).toEqual({});
    expect(held.getItem('other:draft')).toBe('theirs');
});

test('a name of a credential is neither kept, read nor forgotten', () => {
    const { storage: held } = storage();
    const editor = shelf('editor');
    expect(keep(held, editor, 'api-token', 'x')).toEqual({ unkept: 'secret' });
    expect(kept(held, editor, 'password')).toEqual({ unkept: 'secret' });
    expect(forget(held, editor, 'a b')).toEqual({ unkept: 'name' });
    expect(held).toHaveLength(0);
    expect(Shelf.of('session-token')).toEqual({ unkept: 'secret' });
});

test('what the browser throws is said by why', () => {
    const made = storage();
    const editor = shelf('editor');
    made.refusing = 'QuotaExceededError';
    expect(keep(made.storage, editor, 'draft', 'x')).toEqual({ unkept: 'full' });
    made.refusing = 'SecurityError';
    expect(keep(made.storage, editor, 'draft', 'x')).toEqual({ unkept: 'refused' });
    const broken: KeptStorage = {
        get length(): number {
            throw thrown('SecurityError');
        },
        key: () => null,
        getItem() {
            throw thrown('SecurityError');
        },
        setItem: () => undefined,
        removeItem() {
            throw thrown('TypeError');
        },
    };
    expect(kept(broken, editor, 'draft')).toEqual({ unkept: 'refused' });
    expect(forget(broken, editor, 'draft')).toEqual({ unkept: 'failed' });
    expect(names(broken, editor)).toEqual([]);
    // A key taken away by another tab while the keys are read is no name, and one it adds past
    // the length read is not read.
    const changing: KeptStorage = {
        length: 2,
        key: (index) => (index === 0 ? null : `editor:${index === 1 ? 'draft' : 'added'}`),
        getItem: () => null,
        setItem: () => undefined,
        removeItem: () => undefined,
    };
    expect(names(changing, editor)).toEqual(['draft']);
});

test('a page answers its storage, or why it has none', () => {
    const { storage: local } = storage();
    const page: StoragePage = {
        localStorage: local,
        get sessionStorage(): KeptStorage {
            throw thrown('SecurityError');
        },
    };
    expect(storageOf(page, 'local')).toBe(local);
    expect(storageOf(page, 'session')).toEqual({ unkept: 'refused' });
    expect(storageOf({ localStorage: null }, 'local')).toEqual({ unkept: 'missing' });
    expect(storageOf({}, 'session')).toEqual({ unkept: 'missing' });
});
