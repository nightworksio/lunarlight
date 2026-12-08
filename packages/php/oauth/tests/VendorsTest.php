<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Vendors\Google;
use Lunarlight\OAuth\Vendors\Microsoft;
use Lunarlight\OAuth\Vendors\Microsoft\Cloud;
use Lunarlight\OAuth\Vendors\Microsoft\Tenant;
use Lunarlight\OAuth\Vendors\Microsoft\TenantKind;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class VendorsTest extends TestCase
{
    private const string ID = '72f988bf-86f1-41af-91ab-2d7cd011db47';

    public function testEachTenantIsNamedByWhatItIs(): void
    {
        $named = array_map(static function (string $written): array {
            $tenant = Tenant::of($written);

            return [$tenant->kind, $tenant->isOne(), (string) $tenant];
        }, ['common', 'organizations', 'consumers', self::ID, strtoupper(self::ID), 'contoso.onmicrosoft.com']);
        self::assertSame([
            [TenantKind::Common, false, 'common'],
            [TenantKind::Organizations, false, 'organizations'],
            [TenantKind::Consumers, false, 'consumers'],
            [TenantKind::Id, true, self::ID],
            [TenantKind::Id, true, strtoupper(self::ID)],
            [TenantKind::Domain, true, 'contoso.onmicrosoft.com'],
        ], $named);
        self::assertSame(TenantKind::Domain, Tenant::of(str_repeat('a', 63) . '.b')->kind);
        self::assertSame(TenantKind::Domain, Tenant::of('example.1a')->kind);
    }

    /** @return iterable<string, array{string}> */
    public static function notTenants(): iterable
    {
        foreach ([
            '', 'Common', 'contoso', 'contoso.com.', '..', 'a/b.com', '-a.com', 'a-.com',
            str_repeat('a', 64) . '.com', str_repeat('a.', 126) . 'ab', 'example.123', 'example.0x1f',
            'example.0X', "contoso.com\n", self::ID . "\n",
        ] as $written) {
            yield json_encode($written, JSON_THROW_ON_ERROR) => [$written];
        }
    }

    #[DataProvider('notTenants')]
    public function testWhatNoPathMayHoldAsOneSegmentIsRefused(string $written): void
    {
        try {
            Tenant::of($written);
            self::fail('it was taken');
        } catch (Failure $failed) {
            self::assertSame('bad_setting', $failed->kind);
        }
    }

    public function testEachCloudNamesItsAddresses(): void
    {
        $tenant = Tenant::of(self::ID);
        self::assertSame([
            'public' => 'https://login.microsoftonline.com/' . self::ID . '/v2.0',
            'us_government' => 'https://login.microsoftonline.us/' . self::ID . '/v2.0',
            'us_government_dod' => 'https://login.microsoftonline.us/' . self::ID . '/v2.0',
            'china' => 'https://login.partner.microsoftonline.cn/' . self::ID . '/v2.0',
        ], array_combine(
            array_map(static fn(Cloud $cloud): string => $cloud->value, Cloud::cases()),
            array_map(static fn(Cloud $cloud): ?string => $cloud->issuer($tenant), Cloud::cases()),
        ));
        self::assertNull(Cloud::China->issuer(Tenant::of('common')));
        self::assertSame(
            'https://login.chinacloudapi.cn/' . self::ID . '/oauth2/v2.0/token',
            Cloud::China->tokenUrl($tenant),
        );
        self::assertSame(
            'https://login.microsoftonline.com/' . self::ID . '/oauth2/v2.0/authorize',
            Cloud::Public->authorizeUrl($tenant),
        );
        self::assertSame('https://dod-graph.microsoft.us', Cloud::UsGovernmentDod->graph());
        self::assertSame('api://AzureADTokenExchangeUSGov', Cloud::UsGovernment->federationAudience());
        self::assertSame(
            'https://login.microsoftonline.com/' . self::ID . '/v2.0/.well-known/openid-configuration',
            Cloud::Public->openidConfiguration($tenant),
        );
        self::assertSame('https://login.microsoftonline.com', Cloud::Public->login());
    }

    public function testEveryPermissionOnAResourceIsAskedFor(): void
    {
        self::assertSame(
            'https://graph.microsoft.com/.default',
            Microsoft::defaultScope('https://graph.microsoft.com//'),
        );
        self::assertSame('api://app/.default', Microsoft::defaultScope('api://app'));
    }

    public function testGoogleNamesTheAudienceOfAWorkloadIdentityProvider(): void
    {
        self::assertSame(
            '//iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/p/providers/q',
            Google::workloadAudience('projects/1/locations/global/workloadIdentityPools/p/providers/q'),
        );
    }
}
