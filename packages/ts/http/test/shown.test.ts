// What the vectors of `vectors/http/received/` do not ask of the set of headers that are shown: its
// names, which are the crate's, and a value taken out of the headers it held.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { ShownHeaders, ShownHeadersError, receivedHeaders } from '../src/index.ts';

/** Why `make` is refused. */
function refused(make: () => unknown): ShownHeadersError {
    try {
        make();
    } catch (error) {
        if (error instanceof ShownHeadersError) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

test('the standard headers and the kinds are the crate’s', () => {
    const name = refused(() => ShownHeaders.STANDARD.without('Date:'));
    const credential = refused(() => ShownHeaders.STANDARD.with('Cookie'));
    expect({
        KINDS: [name.kind, credential.kind],
        STANDARD: ShownHeaders.STANDARD.names(),
    }).toEqual(tables('http')['SHOWN']);
    expect(name.message).toBe('a header that is shown is named by a token of RFC 9110');
    expect(credential.message).toBe(
        'a header that carries a credential by its name is never shown',
    );
    expect(name.name).toBe('ShownHeadersError');
});

test('a header added stands once after those there are, in small letters', () => {
    const shown = ShownHeaders.NONE.with('X-Served-By').with('server');
    expect(shown.names()).toEqual(['x-served-by', 'server']);
    expect(shown.with('x-served-BY').names()).toEqual(shown.names());
    expect(shown.without('X-SERVED-by').names()).toEqual(['server']);
    expect(shown.shows('Server')).toBe(true);
    expect(shown.shows('Date')).toBe(false);
});

test('a value is held as it is shown, and whole for whoever exposes it', () => {
    const digits = '0123456789abcdef'.repeat(2);
    const received = receivedHeaders([
        ['Accept', 'text/html'],
        ['Accept', `text/html, ${digits};q=1`],
        ['Accept', 'Bearer given'],
        ['Server', 'nginx'],
    ]);
    expect(received.map(([name]) => name)).toEqual(['Accept', 'Accept', 'Accept', 'Server']);
    expect(received.map(([, value]) => value.redacted())).toEqual([
        'text/html',
        'text/html, [REDACTED];q=1',
        '[REDACTED]',
        '[REDACTED]',
    ]);
    expect(received.map(([, value]) => value.expose())).toEqual([
        'text/html',
        `text/html, ${digits};q=1`,
        'Bearer given',
        'nginx',
    ]);
});
