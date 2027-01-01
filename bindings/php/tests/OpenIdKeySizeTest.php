<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\OpenId\Rules;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;

/** An RSA key is taken from the size the engine takes one in every language, a few bits under 2048. */
final class OpenIdKeySizeTest extends TestCase
{
    public function testATokenSignedWithTheShortestKeyTheEngineTakesIsChecked(): void
    {
        $fewest = Tables::of('openid')['FEWEST_RSA_BITS'] ?? null;
        self::assertIsInt($fewest);
        $key = openssl_pkey_new(['private_key_type' => \OPENSSL_KEYTYPE_RSA, 'private_key_bits' => $fewest]);
        self::assertNotFalse($key);
        $details = openssl_pkey_get_details($key);
        self::assertIsArray($details);
        self::assertSame($fewest, $details['bits']);
        self::assertIsArray($details['rsa']);
        ['n' => $n, 'e' => $e] = $details['rsa'];
        self::assertIsString($n);
        self::assertIsString($e);
        $jwk = ['kty' => 'RSA', 'kid' => 'short', 'n' => self::base64url($n), 'e' => self::base64url($e)];
        $now = 1_800_000_000;
        $claims = [
            'iss' => 'https://issuer.example',
            'aud' => 'us',
            'sub' => 'one',
            'iat' => $now,
            'exp' => $now + 300,
        ];
        $signed = self::json(['alg' => 'RS256', 'kid' => 'short']) . '.' . self::json($claims);
        self::assertTrue(openssl_sign($signed, $signature, $key, \OPENSSL_ALGO_SHA256));
        self::assertIsString($signature);
        $rules = new Rules(['https://issuer.example'], ['us'], null, null, ['RS256'], [], []);
        $keys = json_encode(['keys' => [$jwk]], \JSON_THROW_ON_ERROR);
        $token = $signed . '.' . self::base64url($signature);
        self::assertSame('one', $rules->check($token, $keys, Stopped::at('2027-01-15T08:00:10Z'))->subject());
    }

    /** @param array<string, int|string> $part */
    private static function json(array $part): string
    {
        return self::base64url(json_encode($part, \JSON_THROW_ON_ERROR));
    }

    private static function base64url(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }
}
