// What each shape that ships takes, and what only starts like it and is left.
import { expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';
import { RuleError } from '../src/error.ts';
import {
    Compiled,
    RANDOM,
    type Shape,
    keys,
    keysAfterAWord,
    segmentAfter,
    shapes,
} from '../src/shape.ts';
import { utf8 } from './texts.ts';

/** What `shape` finds in `line`, as texts. */
function found(shape: Shape, line: string): string[] {
    const bytes = utf8(line);
    const decoder = new TextDecoder();
    return Array.from(new Compiled(shape).found(bytes), ([start, end]) =>
        decoder.decode(bytes.subarray(start, end)),
    );
}

/** The shape that ships as `name`. */
function standard(name: string): Shape {
    const named = shapes.filter((shape) => shape.name === name);
    expect(named).toHaveLength(1);
    const [shape] = named;
    if (shape === undefined) {
        throw new Error(`no shape ships as ${name}`);
    }
    return shape;
}

/** A body of `length` characters for a made-up token, of the letters and digits a random one has. */
const body = (length: number) =>
    'n0tAr3alK3yF0rAny'.repeat(Math.ceil(length / 17)).slice(0, length);

const hex = '0123456789abcdef'.repeat(2);

test.each([
    ['anthropic', `sk-ant-api03-${body(93)}AA`],
    ['anthropic', `sk-ant-admin01-${body(93)}AA`],
    ['anthropic', `sk-ant-oat01-${body(93)}AA`],
    ['openai', `sk-proj-${body(156)}`],
    ['openai', `sk-admin-${body(60)}`],
    ['openai', `sk-svcacct-${body(156)}`],
    ['openai', `sk-${body(20)}T3BlbkFJ${body(20)}`],
    ['linear', `lin_api_${body(40)}`],
    ['linear', `lin_oauth_${body(64)}`],
    ['npm', `npm_${body(36)}`],
    ['shopify', `shpat_${hex}`],
    ['shopify', `shprt_${hex}`],
    ['shopify', `shpss_${hex}`],
    ['sendgrid', `SG.${body(22)}.${body(43)}`],
    ['cloudflare', `cfut_${body(46)}`],
    ['cloudflare', `cfat_${body(46)}`],
    ['cloudflare', `cfk_${body(46)}`],
    ['cloudflare', `cfoat_${body(40)}`],
    ['slack', `xapp-1-${body(8)}`],
    ['digitalocean', `doo_v1_${body(64)}`],
    ['digitalocean', `dop_v1_${body(64)}`],
    ['digitalocean', `dor_v1_${body(64)}`],
    ['huggingface', `hf_${body(34)}`],
    ['pypi', `pypi-AgEI${body(61)}`],
    ['gitlab', `glcbt-${body(20)}`],
    ['gitlab', `glrt-${body(20)}`],
    ['gitlab', `glsoat-${body(20)}`],
    ['gitlab', `glagent-${body(50)}`],
    ['atlassian', `ATATT3x${body(180)}`],
    ['atlassian', `ATBB${body(32)}`],
    ['slack', `xoxc-${body(40)}`],
    ['slack', `xoxd-${body(40)}`],
    ['discord_bot', `M${body(23)}.${body(6)}.${body(38)}`],
    ['matrix', `syt_${body(30)}`],
    ['matrix', `mat_${body(36)}`],
])('a key of %s is taken by its prefix and its length', (name, key) => {
    const shape = standard(name);
    for (const line of [
        key,
        `KEY=${key}`,
        `"key": "${key}",`,
        `Authorization: ${key}`,
        String.raw`said:\n` + key,
        `key%3D${key}&a=b`,
    ]) {
        expect(found(shape, line), line).toEqual([key]);
    }
});

test.each([
    ['anthropic', 'export ANTHROPIC_API_KEY=sk-ant-...'],
    ['anthropic', `sk-ant-api03-${body(19)}`],
    ['anthropic', `sk-ant-${body(40)}`],
    ['openai', 'a task-specific tool, a desk-admin-panel-component'],
    ['openai', `task-${body(48)}`],
    ['openai', 'sk-admin-panel-component-wrapper-for-review'],
    ['openai', 'use sk-learn-and-its-examples-for-classification'],
    ['openai', `sk-proj-${body(19)}`],
    ['openai', `sk-${body(31)}`],
    ['linear', `lin_api_${body(39)}`],
    ['linear', `lin_wh_${body(40)}`],
    ['npm', 'npm_config_cache npm_package_name npm_lifecycle_event'],
    ['npm', `npm_${body(35)}`],
    ['shopify', `shpat_${body(31)}`],
    ['sendgrid', 'SG.example.com and SG.mail.send'],
    ['sendgrid', `SG.${body(22)}.${body(39)}`],
    ['cloudflare', `cfut_${body(39)}`],
    ['cloudflare', 'cfoat_ is what wrangler login hands out'],
    ['slack', 'an xapp-component-library and xapp-1-short'],
    ['digitalocean', `dop_v1_${body(63)}`],
    ['digitalocean', `dox_v1_${body(64)}`],
    ['huggingface', 'pip install hf_transfer hf_xet and an itself_'],
    ['huggingface', `hf_${body(33)}`],
    ['pypi', 'a pypi-server and its pypi-AgEI'],
    ['pypi', `pypi-AgEI${body(60)}`],
    ['gitlab', `glrt-${body(19)}`],
    ['gitlab', `glxyz-${body(20)}`],
    ['atlassian', `ATBB${body(23)}`],
    ['discord_bot', `xM${body(23)}.${body(6)}.${body(27)}`],
    ['discord_bot', `M${'a'.repeat(23)}.abcdef.${'a'.repeat(27)}`],
    ['matrix', 'a format_specification_for_numbers_and_dates'],
    ['matrix', 'mat_transform_matrix_values_here'],
])('what only starts like a key of %s is left: %s', (name, line) => {
    expect(found(standard(name), line)).toEqual([]);
});

test.each([
    ['IBAN NL91ABNA0417164300 voor', 'NL91ABNA0417164300'],
    ['IBAN: NL91 ABNA 0417 1643 00.', 'NL91 ABNA 0417 1643 00'],
    ['rekening BE68 5390 0754 7034 2026', 'BE68 5390 0754 7034'],
    ['/IBAN/DE89370400440532013000/BIC/', 'DE89370400440532013000'],
    [String.raw`to:\nGB29NWBK60161331926819`, 'GB29NWBK60161331926819'],
    ['iban%3DNO9386011117947', 'NO9386011117947'],
    ['NL91ABNA0417164300', 'NL91ABNA0417164300'],
])('an IBAN is taken where its checksum holds: %s', (line, taken) => {
    expect(found(standard('iban'), line)).toEqual([taken]);
});

test.each([
    'IBAN NL91ABNA0417164301',
    'IBAN NL00BANK0123456789',
    'XNL91ABNA0417164300',
    'NL91ABNA0417164300X',
    ':25:NL91ABNA0417164300EUR',
    'nl91abna0417164300',
    'RF18539007547034',
    'order AB12CDEF3456789012 shipped',
    'NL91 ABNA 0417 1643 0012',
])('what only looks like an IBAN is left: %s', (line) => {
    expect(found(standard('iban'), line)).toEqual([]);
});

test.each([
    ['BSN 123456782.', '123456782'],
    ['bsn=111222333&a=b', '111222333'],
    ['"bsn": "123456782"', '123456782'],
    ['%20123456782', '123456782'],
    [String.raw`\n123456782`, '123456782'],
    ['burgerservicenummer: 123456782, geboren', '123456782'],
    ['(123456782)', '123456782'],
])('a BSN is taken where its 11-test holds: %s', (line, taken) => {
    expect(found(standard('bsn'), line)).toEqual([taken]);
});

test.each([
    'order 123456789 shipped',
    '123456782,50 euro',
    '1.123456782',
    '3.141592653',
    'order-123456782',
    'user_123456782',
    '1234567820',
    '12345678',
    'a123456782',
    '123456782ms',
    '1234.56.782',
    '000000000',
])('what only looks like a BSN is left: %s', (line) => {
    expect(found(standard('bsn'), line)).toEqual([]);
});

test('every proof a shape is given has to hold', () => {
    const shape: Shape = { name: 'id', pattern: 'id ([0-9A-Za-z]+)', proof: ['[0-9]', '[A-Z]'] };
    expect(found(shape, 'id a1 id Ab id A1 id 1A')).toEqual(['A1', '1A']);
    expect(found({ ...shape, proof: [] }, 'id a')).toEqual(['a']);
    expect(() => found({ ...shape, proof: ['a', '['] }, 'id a')).toThrow(RuleError);
});

test('a checksum keeps its value and a proof is asked of it', () => {
    const checked: Shape = { name: 'account', pattern: 'account ([A-Z0-9 ]+)', checksum: 'iban' };
    expect(found(checked, 'account BE68 5390 0754 7034 2026')).toEqual(['BE68 5390 0754 7034']);
    const proven: Shape = { ...checked, proof: '^NL' };
    expect(found(proven, 'account BE68 5390 0754 7034')).toEqual([]);
    expect(found(proven, 'account NL91 ABNA 0417 1643 00')).toEqual(['NL91 ABNA 0417 1643 00']);
});

/** A URL with a secret in its path, as a line of a log, as JSON writes it, and inside a query. */
const writtenWays = (url: string): string[] => [
    url,
    `POST ${url} 200`,
    `{"url":"${url.replaceAll('/', String.raw`\/`)}"}`,
    `https://app.example/?hook=${url.replaceAll(':', '%3A').replaceAll('/', '%2F')}&a=b`,
];

const secret = `n0tAr3alSec4et${body(16)}`;
const slack = ['hooks', 'slack'].join('.');
const telegram = ['api', 'telegram'].join('.');

test.each([
    ['slack_webhook', `https://${slack}.com/services/T0ABCDEFG/B0ABCDEFG/${secret}`, secret],
    [
        'slack_webhook',
        `https://${slack}.com/workflows/T0ABCDEFG/A0ABCDEFG/123456789/${secret}`,
        secret,
    ],
    ['slack_webhook', `https://${slack}.com/triggers/T0ABCDEFG/123456789/${secret}`, secret],
    ['slack_webhook', `https://${slack}-gov.com/services/T0ABCDEFG/B0ABCDEFG/${secret}`, secret],
    ['discord_webhook', `https://discord.com/api/webhooks/123456789012345678/${secret}`, secret],
    [
        'discord_webhook',
        `https://canary.discordapp.com/api/v10/webhooks/123456789012345678/${secret}?wait=true`,
        secret,
    ],
    [
        'discord_webhook',
        `https://discord.com/api/v10/interactions/123456789012345678/${secret}/callback`,
        secret,
    ],
    [
        'telegram_bot',
        `https://${telegram}.org/bot123456789:${secret}${body(3)}/getMe`,
        `123456789:${secret}${body(3)}`,
    ],
    [
        'telegram_bot',
        `http://localhost:8081/file/bot123456789:${secret}${body(3)}/a.jpg`,
        `123456789:${secret}${body(3)}`,
    ],
    ['path_key', `https://maker.ifttt.com/trigger/door/with/key/${secret}`, secret],
    ['path_key', `https://api.example/v1/api_key/${secret}/items`, secret],
])('the secret of %s is taken from its path: %s', (name, url, taken) => {
    const shape = standard(name);
    for (const line of writtenWays(url)) {
        const encoded = line.includes('%2F') ? taken.replaceAll(':', '%3A') : taken;
        expect(found(shape, line), line).toEqual([encoded]);
    }
});

test.each(['', `/V2${secret}${body(14)}`])(
    'a Teams webhook loses what follows IncomingWebhook: %s',
    (tail) => {
        const id = '8c1f3a2e-4b5d-4e6f-9a0b-1c2d3e4f5a6b';
        const taken = `${'0123456789abcdef'.repeat(2)}/${id}${tail}`;
        const url = `https://contoso.webhook.office.com/webhookb2/${id}@${id}/IncomingWebhook/${taken}`;
        for (const line of writtenWays(url)) {
            const slash = line.includes('%2F')
                ? '%2F'
                : line.includes(String.raw`\/`)
                  ? String.raw`\/`
                  : '/';
            expect(found(standard('teams_webhook'), line), line).toEqual([
                taken.replaceAll('/', slash),
            ]);
        }
        expect(
            found(
                standard('teams_webhook'),
                'https://contoso.webhook.office.com/webhookb2/{group}@{tenant}',
            ),
        ).toEqual([]);
    },
);

test.each([
    ['slack_webhook', `https://${slack}.com/services/T000/B000/XXXX`],
    ['slack_webhook', 'see https://api.slack.com/apps'],
    ['discord_webhook', 'POST https://discord.com/api/webhooks/{webhook.id}/{webhook.token}'],
    ['discord_webhook', `https://discord.com/api/channels/123456789012345678/${body(30)}`],
    ['telegram_bot', `https://${telegram}.org/bot<token>/getMe`],
    ['telegram_bot', '/bot/help and /robots.txt'],
    ['telegram_bot', '/bot123:short'],
    ['path_key', 'POST /oauth/token/revoke'],
    ['path_key', 'GET /settings/api-key/rotate-every-ninety-days'],
    ['path_key', `/keys/${body(30)}`],
    ['path_key', `/monkey/${body(30)}`],
])('what only looks like a webhook of %s is left: %s', (name, line) => {
    expect(found(standard(name), line)).toEqual([]);
});

test.each([
    ['https://chat.example/hooks/abc', ['abc']],
    ['POST /hooks/abc?x=1 200', ['abc']],
    ['/hooks/abc#top', ['abc']],
    ['/hooks/abc/more', ['abc']],
    ["'https://chat.example/hooks/abc', other", ['abc']],
    [String.raw`{"url":"https:\/\/chat.example\/hooks\/abc\/more"}`, ['abc']],
    ['?u=https%3A%2F%2Fchat.example%2Fhooks%2Fabc%2Fmore', ['abc']],
    ['/hooks/a%3Db%2fc', ['a%3Db']],
    ['/hooks/a=b:c@d!$*+~.-_', ['a=b:c@d!$*+~.-_']],
    ['/hooks/a /hooks/b', ['a', 'b']],
    ['/hooks/password', ['password']],
    ['/hooks/', []],
    ['/hooks/?x', []],
    ['/webhooks/abc', []],
    ['/HOOKS/abc', []],
])('the segment after a prefix the caller names is taken: %s', (line, taken) => {
    const hooks = segmentAfter('hooks', '/hooks/');
    expect(hooks.name).toBe('hooks');
    expect(found(hooks, line)).toEqual(taken);
});

test('a prefix may end inside a segment and hold the signs of a pattern', () => {
    const glued = segmentAfter('bot', 'api.example/bot');
    expect(found(glued, 'https://api.example/bot12:ab/getMe')).toEqual(['12:ab']);
    expect(found(glued, 'https://api.example/bots/x')).toEqual(['s']);
    const signs = segmentAfter('signs', String.raw`/v1.0/(a|b)+[c]{d}^$*?\/`);
    expect(found(signs, String.raw`/v1.0/(a|b)+[c]{d}^$*?\/x`)).toEqual(['x']);
    expect(found(signs, String.raw`/v1x0/(a|b)+[c]{d}^$*?\/x`)).toEqual([]);
});

test.each(['', '/a b/', '/a\tb/', '/é/', '/a\n'])(
    'a prefix no URL writes is refused: %j',
    (prefix) => {
        const refused = thrown(() => segmentAfter('ours', prefix));
        expect(refused).toBeInstanceOf(RuleError);
        expect((refused as RuleError).kind).toBe('pattern');
        expect((refused as RuleError).message).toContain('ours');
        expect((refused as RuleError).message).toContain('prefix');
    },
);

test('a prefix too long to read is refused as a pattern is', () => {
    expect(() => new Compiled(segmentAfter('ours', '/a'.repeat(1000)))).toThrow(RuleError);
});

test('a vendor’s keys are a shape where the secret package’s table holds them', () => {
    expect(keys('nobody')).toEqual([]);
    expect(keysAfterAWord('nobody', RANDOM)).toEqual([]);
    const [openai] = keysAfterAWord('openai', RANDOM);
    const [keysOfOpenai] = keys('openai', RANDOM);
    expect(openai?.pattern.endsWith(`(${String(keysOfOpenai?.pattern)})`)).toBe(true);
    expect(standard('openai')).toEqual(openai);
});
