// The bounds a reader keeps to, the media types it names and the ways a request goes unanswered are
// the Rust crate's, as the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MONTH_NAMES, WEEKDAY_NAMES } from '../src/date.ts';
import {
    ACCEPT_ENCODING,
    Authorization,
    FORM_BYTES,
    FORM_FIELDS,
    FORM_TYPE,
    GZIP_CODING,
    HANDED,
    HSTS_SECONDS,
    HTML_TYPE,
    IDEMPOTENCY_HEADER,
    IDENTITY_CODING,
    JAR_PER_KEY,
    JAR_TOTAL,
    JSON_TYPE,
    LED,
    Link,
    MOST_BYTES,
    MOST_CACHE_SECONDS,
    MOST_CODINGS,
    MOST_COOKIE_BYTES,
    MOST_COOKIE_HEADER_BYTES,
    MOST_KEY_BYTES,
    MOST_LABEL_BYTES,
    MOST_MAX_AGE,
    MOST_RANGES,
    MOST_RESPONSE,
    MOST_SAID,
    MediaType,
    OCTET_STREAM_TYPE,
    PROBLEM_TYPE,
    QUERY_READINGS,
    RATE_LIMIT,
    RATE_LIMIT_DRAFT,
    RATE_LIMIT_POLICY,
    SIGNED_OUT,
    TEXT_TYPE,
    Target,
    UNANSWERED,
    UNCONNECTED,
    XML_TYPE,
} from '../src/index.ts';

const crate = tables('http');

/** What the crate's table `name` holds that is no list: its bounds and its names, not its kinds. */
function bounds(name: string): Record<string, unknown> {
    return Object.fromEntries(
        Object.entries(crate[name] as Record<string, unknown>).filter(
            ([, held]) => !Array.isArray(held),
        ),
    );
}

test('the bounds of each reader are the crate’s', () => {
    expect({
        AUTHORIZATION: {
            MOST_BYTES: Authorization.MOST_BYTES,
            MOST_PARAMETERS: Authorization.MOST_PARAMETERS,
        },
        CACHING: { MOST_SECONDS: MOST_CACHE_SECONDS },
        CALL: { MOST_SAID },
        CODING: {
            ACCEPT_ENCODING,
            GZIP: GZIP_CODING,
            IDENTITY: IDENTITY_CODING,
            MOST_CODINGS,
        },
        COOKIE: {
            MOST_BYTES: MOST_COOKIE_BYTES,
            MOST_HEADER_BYTES: MOST_COOKIE_HEADER_BYTES,
            MOST_MAX_AGE,
        },
        FORM: { LIMITS: { bytes: FORM_BYTES, fields: FORM_FIELDS } },
        HOST: { MOST_BYTES, MOST_LABEL_BYTES },
        IDEMPOTENCY: { HEADER: IDEMPOTENCY_HEADER, MOST_BYTES: MOST_KEY_BYTES },
        JAR: { PER_KEY: JAR_PER_KEY, TOTAL: JAR_TOTAL },
        LINK: {
            MOST_BYTES: Link.MOST_BYTES,
            MOST_LINKS: Link.MOST_LINKS,
            MOST_PARAMETERS: Link.MOST_PARAMETERS,
        },
        MEDIA: {
            FORM: FORM_TYPE,
            HTML: HTML_TYPE,
            JSON: JSON_TYPE,
            MOST_BYTES: MediaType.MOST_BYTES,
            MOST_NAME_BYTES: MediaType.MOST_NAME_BYTES,
            MOST_PARAMETERS: MediaType.MOST_PARAMETERS,
            OCTET_STREAM: OCTET_STREAM_TYPE,
            PROBLEM: PROBLEM_TYPE,
            TEXT: TEXT_TYPE,
            XML: XML_TYPE,
        },
        QUOTA: {
            DRAFT: RATE_LIMIT_DRAFT,
            LIMIT: RATE_LIMIT,
            POLICY: RATE_LIMIT_POLICY,
        },
        RANGE: { MOST_RANGES },
        REQUEST: { MOST: MOST_RESPONSE },
        SECURITY: { HSTS_SECONDS },
        SESSION: { HANDED, SIGNED_OUT },
        TARGET: { MOST_BYTES: Target.MOST_BYTES },
    }).toEqual(
        Object.fromEntries(
            [
                'AUTHORIZATION',
                'CACHING',
                'CALL',
                'CODING',
                'COOKIE',
                'FORM',
                'HOST',
                'IDEMPOTENCY',
                'JAR',
                'LINK',
                'MEDIA',
                'QUOTA',
                'RANGE',
                'REQUEST',
                'SECURITY',
                'SESSION',
                'TARGET',
            ].map((name) => [name, bounds(name)]),
        ),
    );
});

test('the URL a service led to and the ways a request goes unanswered are the crate’s', () => {
    expect(bounds('BASE')).toEqual({ LED });
    expect(crate['UNANSWERED_KINDS']).toEqual(UNANSWERED);
    expect(crate['UNCONNECTED_KINDS']).toEqual(UNCONNECTED);
    expect(crate['TARGET']).toMatchObject({ QUERY_READINGS });
});

test('an HTTP date is written with the crate’s names of the days and the months', () => {
    expect(crate['DATE']).toEqual({ MONTHS: MONTH_NAMES, WEEKDAYS: WEEKDAY_NAMES });
});
