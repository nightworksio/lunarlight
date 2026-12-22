import { isSecret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Redactor } from '../src/index.ts';
import { type Keys, isAccount, isCount, listed, meansOtherwise, position } from '../src/keys.ts';

function entry(keys: Keys, key: string): string | undefined {
    const entries = listed(keys);
    return entries[position(entries, key)]?.written;
}

test('a key is found however it is spelled, and is the whole key', () => {
    for (const key of ['client_secret', 'Client-Secret', 'clientSecret', 'CLIENT SECRET']) {
        expect(entry({ sets: ['credentials'] }, key), key).toBe('client_secret');
    }
    for (const key of ['client', 'secret_santa', 'mail.username', 'tokens', '']) {
        expect(entry({ sets: ['credentials'] }, key), key).toBeUndefined();
    }
});

test('a credential is known by how its key ends', () => {
    for (const [key, ending] of [
        ['DB_PASSWORD', '_password'],
        ['dbPassword', '_password'],
        ['db-password', '_password'],
        ['PGPASSWORD', '_password'],
        ['mail.passwd', '_passwd'],
        ['GITHUB_TOKEN', '_token'],
        ['AWS_SECRET_ACCESS_KEY', '_access_key'],
        ['stripe_secret_key', '_secret_key'],
        ['password', 'password'],
        ['dbPass', '_pass'],
        ['my_pass', '_pass'],
        ['my2pass', '_pass'],
        ['DBPASS', '_pass'],
    ] as const) {
        expect(entry({ sets: ['credentials'] }, key), key).toBe(ending);
    }
    for (const key of [
        ...['max_tokens', 'csrf_token_name', 'API_KEY_FILE', 'public_key'],
        ...['bypass', 'compass', 'BYPASS'],
    ]) {
        expect(entry({ sets: ['credentials'] }, key), key).toBeUndefined();
    }
});

test('the sets hold different things and go together', () => {
    expect(entry({ sets: ['credentials'] }, 'file_name')).toBeUndefined();
    expect(entry({ sets: ['private_content'] }, 'file_name')).toBe('filename');
    expect(entry({ sets: ['private_content'] }, 'token')).toBeUndefined();
    const both: Keys = { sets: ['credentials', 'private_content'], named: ['pin'] };
    expect(entry(both, 'original-filename')).toBe('original_filename');
    expect(entry(both, 'token')).toBe('token');
    expect(entry(both, 'PIN')).toBe('pin');
});

test('settings are read by the words in their names', () => {
    for (const [key, written] of [
        ['mail.password', 'pass'],
        ['sync.relay_credentials', 'credential'],
        ['APP_KEY', 'key'],
        ['app.previous_keys', 'key'],
        ['keyboard.layout', 'key'],
        ['USER', 'user'],
        ['SESSION_ID', 'session'],
        ['AUTH_MODE', 'auth'],
        ['qbt_sid', 'sid'],
        ['SID', 'sid'],
        ['app.kind', undefined],
        ['INSIDE', undefined],
        ['PHPSESSID', 'phpsessid'],
    ] as const) {
        expect(entry({ sets: ['settings'] }, key), key).toBe(written);
    }
});

test("settings are the withholder's settings", () => {
    for (const key of [
        'USER',
        'SESSION_ID',
        'AUTH_MODE',
        'keyboard.layout',
        'token_count',
        'qbt_sid',
        'php.sid',
        'SID',
        'INSIDE',
        'SIDE_PANEL',
        'PHPSESSID',
        'DATA_ROOT',
        'TZ',
        'app.kind',
        '',
        'bearer',
        'X-Cookie-Name',
        'PRIVATE_KEY_PATH',
        'émile_token',
        'ésid',
        'TO_KEN',
        'P-ASS',
        'SE CRET',
        'S_ID',
        'MYAPP_PASS',
    ]) {
        expect(entry({ sets: ['settings'] }, key) !== undefined, key).toBe(isSecret(key));
    }
});

test('a blank entry is no entry', () => {
    expect(listed({ holding: ['', '_'], ending: [' '], named: ['-'] })).toEqual([]);
});

test('a key that has another meaning is told by its value', () => {
    for (const [key, value] of [
        ...[
            'ok',
            'OK',
            ' passed \u0085',
            '12',
            '0.5',
            '.5',
            '5.',
            '98%',
            '12ms',
            '12/12',
            '12 of 12',
        ].map((value) => ['pass', value]),
        ['tests-pass', '3'],
        ...['/home/me', '/work', '/abcdefgh', '/a1', '~', '.', '..', '~/a1', './a', '../a'].map(
            (value) => ['PWD', value],
        ),
        ...['/', '/12345678', 'C:\\Users', '/a1b2c3d4/e'].map((value) => ['pwd', value]),
    ] as [string, string][]) {
        expect(meansOtherwise(key, value), `${key} ${value}`).toBe(true);
    }
    for (const [key, value] of [
        ...[
            'hunter2',
            '.',
            '',
            '1.2.3',
            '12x',
            '12/x',
            'x/12',
            'okay',
            '12 or 12',
            '%',
            'ms12',
        ].map((value) => ['pass', value]),
        ...['db_pass', 'db-pass', 'SMTPPASS'].map((key) => [key, '12']),
        ...['hunter2', '/a1b2c3d4', '/ab+c', '/ab=c', 'a~/', '...', 'x/y', 'C:/'].map((value) => [
            'pwd',
            value,
        ]),
        ...['token', 'passed', 'pwd2'].map((key) => [key, 'ok']),
    ] as [string, string][]) {
        expect(meansOtherwise(key, value), `${key} ${value}`).toBe(false);
    }
});

test('the password of an account is one whatever it looks like', () => {
    for (const key of ['DB_PASS', 'smtppass', 'my-user-pass']) {
        expect(isAccount(key), key).toBe(true);
    }
    for (const key of ['pass', 'tests_pass', 'db__pass', 'db_passes', 'db', 'mydbxxxx']) {
        expect(isAccount(key), key).toBe(false);
    }
});

test('a count under pass is no credential from zero up, and never under an account', () => {
    // Zero is the least a count is, so it is kept, and anything below it is no count.
    for (const number of [0, -0, 1e-7, 2.5e3, 1e21]) {
        expect(isCount('pass', number), String(number)).toBe(true);
    }
    for (const number of [-1e-7, -1, Number.NEGATIVE_INFINITY]) {
        expect(isCount('pass', number), String(number)).toBe(false);
    }
    expect(isCount('tests_pass', 0)).toBe(true);
    expect(isCount('DB_PASS', 0)).toBe(false);
    expect(isCount('pwd', 0)).toBe(false);
});

test('what is under a word of the settings goes, whatever it says', () => {
    // A directory under a key that ends in `pwd` is the working directory, unless the key is a
    // setting's, as `sid` alone makes it.
    const settings = new Redactor({ keys: { sets: ['settings'] } });
    expect(settings.value({ sid_pwd: '/home/ana' })).toEqual({ sid_pwd: '[REDACTED]' });
    const named = new Redactor({ keys: { named: ['sid_pwd'] } });
    expect(named.value({ sid_pwd: '/home/ana' })).toEqual({ sid_pwd: '/home/ana' });
});
