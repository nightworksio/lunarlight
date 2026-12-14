import { describe, expect, test } from 'vitest';

import { google, microsoft } from '../src/vendors.ts';

describe('Microsoft', () => {
    const { Cloud, Tenant, defaultScope } = microsoft;
    const id = '72f988bf-86f1-41af-91ab-2d7cd011db47';

    test('names each tenant by what it is', () => {
        expect(
            [
                'common',
                'organizations',
                'consumers',
                id,
                id.toUpperCase(),
                'contoso.onmicrosoft.com',
            ].map((written) => {
                const tenant = Tenant.of(written);
                return [tenant.kind, tenant.isOne(), tenant.toString()];
            }),
        ).toEqual([
            ['common', false, 'common'],
            ['organizations', false, 'organizations'],
            ['consumers', false, 'consumers'],
            ['id', true, id],
            ['id', true, id.toUpperCase()],
            ['domain', true, 'contoso.onmicrosoft.com'],
        ]);
        expect(Tenant.of(`${'a'.repeat(63)}.b`).kind).toBe('domain');
        // A domain of the most bytes, and one whose last label is no number though it ends in a digit.
        expect(Tenant.of(`${'a.'.repeat(126)}a`).kind).toBe('domain');
        expect(Tenant.of('example.a1').kind).toBe('domain');
    });

    test('refuses what no path may hold as one segment', () => {
        for (const written of [
            '',
            'Common',
            'contoso',
            'contoso.com.',
            '..',
            'a/b.com',
            '-a.com',
            'a-.com',
            `${'a'.repeat(64)}.com`,
            `${'a.'.repeat(126)}ab`,
            'example.123',
            'example.0x1f',
            'example.0X',
            `x${id}`,
        ]) {
            expect([
                written,
                (() => {
                    try {
                        Tenant.of(written);
                    } catch (failed) {
                        return (failed as { kind?: unknown }).kind;
                    }
                    return undefined;
                })(),
            ]).toEqual([written, 'bad_setting']);
        }
        expect(Tenant.of('example.1a').kind).toBe('domain');
    });

    test("names each cloud's addresses", () => {
        const tenant = Tenant.of(id);
        expect(Cloud.ALL.map((cloud) => [cloud.name, cloud.issuer(tenant)])).toEqual([
            ['public', `https://login.microsoftonline.com/${id}/v2.0`],
            ['us_government', `https://login.microsoftonline.us/${id}/v2.0`],
            ['us_government_dod', `https://login.microsoftonline.us/${id}/v2.0`],
            ['china', `https://login.partner.microsoftonline.cn/${id}/v2.0`],
        ]);
        expect(Cloud.CHINA.issuer(Tenant.of('common'))).toBeUndefined();
        expect(Cloud.CHINA.tokenUrl(tenant)).toBe(
            `https://login.chinacloudapi.cn/${id}/oauth2/v2.0/token`,
        );
        expect(Cloud.PUBLIC.authorizeUrl(tenant)).toBe(
            `https://login.microsoftonline.com/${id}/oauth2/v2.0/authorize`,
        );
        expect(Cloud.US_GOVERNMENT_DOD.graph()).toBe('https://dod-graph.microsoft.us');
        expect(Cloud.US_GOVERNMENT.federationAudience()).toBe('api://AzureADTokenExchangeUSGov');
        expect(Cloud.PUBLIC.openidConfiguration(tenant)).toBe(
            `https://login.microsoftonline.com/${id}/v2.0/.well-known/openid-configuration`,
        );
        expect(Cloud.PUBLIC.login()).toBe('https://login.microsoftonline.com');
    });

    test('asks for every permission on a resource', () => {
        expect(defaultScope('https://graph.microsoft.com//')).toBe(
            'https://graph.microsoft.com/.default',
        );
        expect(defaultScope('api://app')).toBe('api://app/.default');
    });
});

describe('Google', () => {
    test('names its addresses', () => {
        expect([
            google.TOKEN_URL,
            google.ISSUER,
            google.ID_TOKEN_ISSUERS,
            google.LIFETIME,
            google.STS_TOKEN_URL,
        ]).toEqual([
            'https://oauth2.googleapis.com/token',
            'https://accounts.google.com',
            ['https://accounts.google.com', 'accounts.google.com'],
            3600,
            'https://sts.googleapis.com/v1/token',
        ]);
        expect(
            google.workloadAudience(
                'projects/1/locations/global/workloadIdentityPools/p/providers/q',
            ),
        ).toBe(
            '//iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/p/providers/q',
        );
    });
});
