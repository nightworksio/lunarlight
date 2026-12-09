<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto\Tests;

use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\CryptoRustCrypto\Ecdsa;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/** ECDSA signed with OpenSSL, and a key whose halves differ refused. */
final class EcdsaTest extends TestCase
{
    /** RFC 7515 A.3's key on P-256. */
    private const string JWK = '{"kty":"EC","crv":"P-256","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU",'
        . '"y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0","d":"jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI"}';

    /** RFC 8037's Ed25519 key. */
    private const string OKP = '{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo",'
        . '"d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A"}';

    private static function jwk(string $json): Jwk
    {
        return Jwk::readSecret(Secret::named('signing', $json));
    }

    private static function private(Jwk $jwk): PrivateKey
    {
        return $jwk->private() ?? throw new RuntimeException('no private key');
    }

    private static function holds(Algorithm $algorithm, PublicKey $key, string $message, string $signature): bool
    {
        $curve = $algorithm->key()->curve() ?? throw new RuntimeException('no curve');

        $der = $curve->signatureToDer($signature) ?? '';

        return openssl_verify($message, $der, $key->toPem(), $algorithm->hash()) === 1;
    }

    public function testASignatureHoldsByTheKeysPublicHalfAndDiffersEachTime(): void
    {
        $jwk = self::jwk(self::JWK);
        $first = Ecdsa::signed(Algorithm::EcdsaP256Sha256, self::private($jwk), 'message') ?? '';
        $second = Ecdsa::signed(Algorithm::EcdsaP256Sha256, self::private($jwk), 'message') ?? '';
        self::assertSame(Curve::P256->signatureLength(), \strlen($first));
        self::assertNotSame($first, $second);
        $public = $jwk->public() ?? throw new RuntimeException('no public key');
        self::assertTrue(self::holds(Algorithm::EcdsaP256Sha256, $public, 'message', $first));
        self::assertFalse(self::holds(Algorithm::EcdsaP256Sha256, $public, 'another', $first));

        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'secp384r1']);
        self::assertNotFalse($made);
        openssl_pkey_export($made, $pem);
        self::assertIsString($pem);
        $p384 = PrivateKey::fromPem(Secret::of($pem));
        $signature = Ecdsa::signed(Algorithm::EcdsaP384Sha384, $p384, 'message') ?? '';
        self::assertSame(Curve::P384->signatureLength(), \strlen($signature));
        $details = openssl_pkey_get_details($made);
        self::assertIsArray($details);
        self::assertIsString($details['key']);
        $public = PublicKey::fromPem($details['key']);
        self::assertTrue(self::holds(Algorithm::EcdsaP384Sha384, $public, 'message', $signature));
        self::assertNull(Ecdsa::signed(Algorithm::EcdsaP256Sha256, $p384, 'message'));
    }

    public function testAKeyOfAnotherKindOrAnAlgorithmThatIsNotEcdsasSignsNothing(): void
    {
        self::assertNull(Ecdsa::signed(Algorithm::EcdsaP256Sha256, self::private(self::jwk(self::OKP)), 'message'));
        self::assertNull(Ecdsa::signed(Algorithm::Ed25519, self::private(self::jwk(self::OKP)), 'message'));
        self::assertNull(Ecdsa::signed(Algorithm::RsaPkcs1Sha256, self::private(self::jwk(self::JWK)), 'message'));
    }

    public function testAKeyWhosePointIsNotItsOwnIsRefusedNamingItsSecret(): void
    {
        $scalar = Base64Url::decoded('jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI') ?? '';
        $other = Base64Url::decoded(
            'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
        ) ?? '';
        foreach (["\x04" . str_repeat("\x01", 64), $other] as $point) {
            $key = PrivateKey::ec(Curve::P256, $scalar, $point, 'vapid');
            try {
                Ecdsa::signed(Algorithm::EcdsaP256Sha256, $key, 'message');
                self::fail('a key whose point is not its own signed');
            } catch (CryptoError $error) {
                self::assertSame('refused', $error->kind);
                self::assertSame('vapid', $error->secretName);
            }
        }
    }
}
