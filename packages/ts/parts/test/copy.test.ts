import { expect, test } from 'vitest';

import { type CopyField, type CopyPage, copy, select } from '../src/index.ts';

/** What a page is made of: what its clipboard does, and what it was as it was asked. */
interface Made {
    readonly write?: (text: string) => Promise<void>;
    readonly focused?: boolean;
    readonly gesture?: boolean;
    /** Whether a text of the page can be selected. */
    readonly selects?: boolean;
}

/** A page, and what was done to it. */
function page(made: Made): { readonly page: CopyPage; readonly done: unknown[] } {
    const done: unknown[] = [];
    const { write, focused = true, gesture, selects = true } = made;
    const clipboard = write && {
        writeText(text: string): Promise<void> {
            done.push(`write ${text}`);
            return write(text);
        },
    };
    let isCollapsed = true;
    const selection = {
        get isCollapsed(): boolean {
            return isCollapsed;
        },
        selectAllChildren(node: CopyField): void {
            done.push(`contents ${node.tagName}`);
            isCollapsed = !selects;
        },
    };
    const userActivation = gesture === undefined ? undefined : { isActive: gesture };
    return {
        page: {
            navigator: { clipboard, userActivation },
            document: { hasFocus: () => focused },
            getSelection: () => selection,
        },
        done,
    };
}

/** An element of `tag` that holds `value`, which takes the focus or does not. */
function element(done: unknown[], tag: string, value: unknown, takes = true): CopyField {
    const root: { activeElement: unknown } = { activeElement: undefined };
    const made: CopyField = {
        tagName: tag,
        type: tag === 'INPUT' ? 'text' : '',
        value,
        focus() {
            done.push('focus');
            root.activeElement = takes ? made : undefined;
        },
        select() {
            done.push('select');
        },
        getRootNode: () => root,
    };
    return made;
}

/** A clipboard that throws an error named `name`. */
function throwing(name: string): () => Promise<void> {
    return () => Promise.reject(new DOMException('it says the text', name));
}

const written = (): Promise<void> => Promise.resolve();

test('a text that is copied leaves the field alone', async () => {
    const { page: to, done } = page({ write: written });
    const field = element(done, 'INPUT', 'a link');
    expect(await copy(to, 'a link', field)).toEqual({ copied: true });
    expect(done).toEqual(['write a link']);
});

test('the browser is asked before anything is awaited', async () => {
    const { page: to, done } = page({ write: written });
    const copied = copy(to, 'a');
    expect(done).toEqual(['write a']);
    await copied;
});

test('a text that is not copied is selected, and says why', async () => {
    const of = async (made: Made): Promise<unknown> => {
        const { page: to, done } = page(made);
        const field = element(done, 'INPUT', 'a link');
        const copied = await copy(to, 'a link', field);
        expect(done.slice(-2)).toEqual(['focus', 'select']);
        return copied;
    };
    const not = (why: string): unknown => ({ copied: false, why, selected: true });
    const refused = throwing('NotAllowedError');
    expect(await of({})).toEqual(not('missing'));
    expect(await of({ write: refused })).toEqual(not('refused'));
    expect(await of({ write: refused, gesture: true })).toEqual(not('refused'));
    expect(await of({ write: refused, gesture: false })).toEqual(not('gesture'));
    expect(await of({ write: refused, focused: false })).toEqual(not('unfocused'));
    expect(await of({ write: throwing('DataError') })).toEqual(not('failed'));
});

test('a clipboard that is not written to is none, and anything may be thrown', async () => {
    const { page: to } = page({});
    const clipboard = {} as NonNullable<CopyPage['navigator']['clipboard']>;
    const old: CopyPage = { ...to, navigator: { clipboard } };
    expect(await copy(old, 'a')).toEqual({ copied: false, why: 'missing', selected: false });
    // What is thrown need not be an error.
    const others: readonly unknown[] = [undefined, null, 'no', { name: 7 }];
    for (const thrown of others) {
        const write = async (): Promise<void> => {
            await Promise.resolve();
            throw thrown as Error;
        };
        const copied = await copy(page({ write }).page, 'a');
        expect(copied).toEqual({ copied: false, why: 'failed', selected: false });
    }
});

test('a field is selected where it has the focus and a text', () => {
    const { page: to, done } = page({});
    expect(select(to, element(done, 'TEXTAREA', 'a'))).toBe(true);
    expect(done).toEqual(['focus', 'select']);
    expect(select(to, element(done, 'INPUT', 'a', false))).toBe(false);
    expect(select(to, element(done, 'INPUT', ''))).toBe(false);
    expect(select(to, element(done, 'INPUT', undefined))).toBe(false);
});

test('nothing is done to an element nothing is copied out of', () => {
    const { page: to, done } = page({});
    const field = element(done, 'INPUT', 'a');
    expect(select(to, { ...field, type: 'password' })).toBe(false);
    const untyped: CopyField = {
        tagName: 'INPUT',
        focus: () => done.push('focus'),
        getRootNode: () => undefined,
    };
    expect(select(to, untyped)).toBe(false);
    expect(done).toEqual([]);
});

test('the text of the page is selected as it is', () => {
    const { page: to, done } = page({});
    expect(select(to, element(done, 'CODE', ''))).toBe(true);
    expect(done).toEqual(['contents CODE']);
    const { page: bare } = page({ selects: false });
    expect(select(bare, element([], 'CODE', ''))).toBe(false);
    expect(select({ ...to, getSelection: () => null }, element([], 'CODE', ''))).toBe(false);
});
