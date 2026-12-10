<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use InvalidArgumentException;
use LogicException;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\Jws;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\JwsReason;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\Limits;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;

/** A JWK set read as the crate reads one, and a JWS read, checked and written. */
final class JwsTest extends TestCase
{
    /** The shared key of RFC 7515, appendix A.1. */
    private const string K = 'AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow';

    /** The Ed25519 key of RFC 8037, appendix A. */
    private const string X = '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo';

    /** @param list<mixed> $keys */
    private static function set(array $keys): JwkSet
    {
        return JwkSet::read(json_encode(['keys' => $keys], JSON_THROW_ON_ERROR));
    }

    private static function token(string $header, string $payload, string $signature): string
    {
        return Jws::compact(Jws::signingInput($header, $payload), $signature);
    }

    /** What `read` throws, by its kind, or what it answers. */
    private static function why(callable $read): mixed
    {
        try {
            return $read();
        } catch (JwsError|KeyError $error) {
            return $error->kind;
        }
    }

    /** A verifier that holds a signature of `good`, and refuses Ed25519. */
    private static function verifier(): callable
    {
        return static function (
            Algorithm $algorithm,
            SharedKey|PublicKey $key,
            string $message,
            string $signature,
        ): bool {
            if ($algorithm === Algorithm::Ed25519) {
                throw new CryptoError(Failure::Refused);
            }
            self::assertInstanceOf(SharedKey::class, $key);

            return $signature === 'good' && str_ends_with($message, '.e30');
        };
    }

    public function testASetPassesOverAMemberItCannotReadAndKnowsItByItsId(): void
    {
        $set = self::set([
            ['kty' => 'OKP', 'crv' => 'X25519', 'x' => self::X, 'kid' => 'agree'],
            7,
            ['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => self::X, 'kid' => 'a'],
            ['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => self::X, 'kid' => 'a', 'use' => 'enc'],
            ['kty' => 'OKP', 'crv' => 'Ed448', 'x' => self::X, 'kid' => 5],
        ]);
        self::assertSame([2, 3], [\count($set->keys()), $set->skipped()]);
        self::assertNull($set->find('a')?->usage());
        self::assertNull($set->find('agree'));
        self::assertSame([true, false, false], [$set->skips('agree'), $set->skips('a'), $set->skips('5')]);
        self::assertNull($set->only());
        self::assertSame(['keys' => 2, 'skipped' => 3], $set->__debugInfo());
        self::assertSame(KeyKind::Shared, self::set([['kty' => 'oct', 'k' => self::K]])->only()?->kind());
        self::assertNull(self::set([])->only());
    }

    public function testASetIsAnObjectWithAListOfKeysWithinItsLimits(): void
    {
        foreach (['[]', '{}', '{"keys":{}}', 'nope', '{"keys":null}', "\xFF"] as $text) {
            self::assertSame('json', self::why(static fn(): JwkSet => JwkSet::read($text)), $text);
        }
        $three = json_encode(['keys' => array_fill(0, 3, ['kty' => 'oct', 'k' => self::K])], JSON_THROW_ON_ERROR);
        self::assertCount(3, JwkSet::read($three)->keys());
        self::assertSame($three, JwkSet::read($three)->exposeJson());
        $limits = new Limits()->bytes(\strlen($three));
        self::assertSame('too_large', self::why(static fn(): JwkSet => JwkSet::read($three, $limits->keys(2))));
        $short = $limits->bytes(\strlen($three) - 1);
        self::assertSame('too_large', self::why(static fn(): JwkSet => JwkSet::read($three, $short)));
        self::assertCount(3, JwkSet::read($three, $limits->keys(3))->keys());
        self::assertSame([256 * 1024, 64], [new Limits()->mostBytes(), new Limits()->mostKeys()]);
        self::assertSame([3, 2], [$limits->keys(2)->bytes(3)->mostBytes(), $limits->keys(2)->bytes(3)->mostKeys()]);
        $negatives = [static fn(): Limits => new Limits()->bytes(-1), static fn(): Limits => new Limits()->keys(-1)];
        foreach ($negatives as $negative) {
            try {
                $negative();
                self::fail('a negative bound is refused');
            } catch (InvalidArgumentException $error) {
                self::assertSame('a limit is a count, not -1', $error->getMessage());
            }
        }
    }

    public function testASetIsReadAsTheCrateReadsJson(): void
    {
        $one = ['kty' => 'oct', 'k' => self::K, 'kid' => 'one'];
        $members = json_encode($one, JSON_THROW_ON_ERROR);
        foreach ([
            '{"keys":[],"x":1e999}', '{"keys":[-1e999]}', '{"keys":{"0":' . $members . '}}', ' []',
            '{"keys":' . str_repeat('[', 127) . str_repeat(']', 127) . '}',
        ] as $text) {
            self::assertSame('json', self::why(static fn(): JwkSet => JwkSet::read($text)), $text);
        }
        $named = JwkSet::read('{"keys":[' . substr($members, 0, -1) . ',"\u0000":1}],"\u0000":{"keys":{}}}');
        self::assertSame(['one', 0], [$named->only()?->id(), $named->skipped()]);
        $deep = '{"keys":[' . str_repeat('[', 125) . str_repeat(']', 125) . ']}';
        self::assertSame(1, JwkSet::read(" \t\r\n{$deep}")->skipped());
        self::assertSame(['one', 1], [
            JwkSet::read('{"keys":[' . $members . ',{"kid":"\u0000"}]}')->only()?->id(),
            JwkSet::read('{"keys":[{"kid":"\u0000"}]}')->skipped(),
        ]);
        self::assertTrue(JwkSet::read('{"keys":[{"kid":"\u0000"}]}')->skips("\0"));
        $endless = '{"kty":"oct","k":"' . self::K . '","x":1e999}';
        self::assertSame('json', self::why(static fn(): Jwk => Jwk::read($endless)));
        self::assertSame('one', Jwk::read(substr($members, 0, -1) . ',"\u0000":1}')->id());
    }

    public function testASetShowsNoKeyAndNoTextAndIsNotSerialised(): void
    {
        $set = JwkSet::read(
            '{"keys":[{"kty":"EC","crv":"P-521","kid":"a","x":"AA","y":"AA","d":"TOP-SECRET"},'
                . '{"kty":"oct","kid":"b","k":"bad!! TOP-SECRET"}]}',
        );
        self::assertSame(2, $set->skipped());
        foreach ([var_export($set, true), print_r((array) $set, true), print_r($set, true)] as $shown) {
            self::assertStringNotContainsString('TOP-SECRET', $shown);
        }
        self::assertStringContainsString('TOP-SECRET', $set->exposeJson());
        try {
            serialize($set);
            self::fail('it was serialised');
        } catch (LogicException) {
        }
        $this->expectException(LogicException::class);
        $set->__unserialize([]);
    }

    public function testATokenIsWrittenInBase64UrlAndSignedAsASecret(): void
    {
        $input = Jws::signingInput('{"alg":"HS256"}', "\xFB\xFF");
        self::assertSame('eyJhbGciOiJIUzI1NiJ9.-_8', $input);
        self::assertSame('eyJhbGciOiJIUzI1NiJ9.-_8.-g', Jws::compact($input, "\xFA"));
        $key = self::set([['kty' => 'oct', 'k' => self::K]])->only()?->signing();
        self::assertInstanceOf(SharedKey::class, $key);
        $signed = Jws::sign(
            static function (Algorithm $algorithm, SharedKey|PrivateKey $given, string $message) use ($key): string {
                self::assertSame([Algorithm::HmacSha256, $key], [$algorithm, $given]);

                return "signed:{$message}";
            },
            Algorithm::HmacSha256,
            $key,
            '{}',
            '{}',
        );
        self::assertSame('e30.e30.' . Base64Url::encoded('signed:e30.e30'), $signed->expose());
    }

    public function testATokenIsReadIntoItsParts(): void
    {
        $written = self::token('{"alg":"HS256","kid":"one","x-hidden":"aside"}', '{"sub":"someone"}', 'good');
        $read = Compact::read($written);
        self::assertSame(substr($written, 0, (int) strrpos($written, '.')), $read->signingInput());
        self::assertSame(['{"sub":"someone"}', 'good'], [$read->payload(), $read->signature()]);
        self::assertSame(['one', 'HS256', null], [$read->keyId(), $read->member('alg'), $read->member('nope')]);
        self::assertSame(['alg' => 'HS256', 'kid' => 'one', 'payload' => '[REDACTED]'], $read->__debugInfo());
        self::assertSame('aside', $read->member('x-hidden'));
        foreach ([print_r($read, true), Dumps::of($read)] as $shown) {
            self::assertStringNotContainsString('aside', $shown);
            self::assertStringNotContainsString('someone', $shown);
            self::assertStringNotContainsString('good', $shown);
            self::assertStringNotContainsString(Base64Url::encoded('{"sub":"someone"}'), $shown);
        }
        self::assertNull(Compact::read(self::token('{"alg":7}', '{}', ''))->member('alg'));
    }

    public function testTheClaimsASignedTokenMakesAreReadUnverified(): void
    {
        $claims = static fn(string $token): mixed => self::why(
            static fn(): array => Compact::read($token)->unverifiedClaims(),
        );
        self::assertSame(['aud' => 'x', 'n' => 1], $claims(self::token('{"alg":"none"}', '{"aud":"x","n":1}', 's')));
        foreach ([
            self::token('{"alg":"HS256"}', '{"aud":"x"}', ''),
            self::token('{"alg":"HS256"}', '["x"]', 's'),
            self::token('{"alg":"HS256"}', '1', 's'),
            self::token('{"alg":"HS256"}', '{', 's'),
            self::token('{"alg":"HS256"}', '', 's'),
        ] as $refused) {
            self::assertSame('malformed', $claims($refused), $refused);
        }
    }

    public function testATokenIsNotSerialised(): void
    {
        $read = Compact::read(self::token('{"alg":"HS256"}', '{}', 'good'));
        try {
            serialize($read);
            self::fail('it was serialised');
        } catch (LogicException) {
        }
        $this->expectException(LogicException::class);
        $read->__unserialize([]);
    }

    public function testATokenOutOfItsFormKeepsItsPartsOutOfAStackTrace(): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            Compact::read(Base64Url::encoded('{"alg":"HS256"}') . '.' . Base64Url::encoded('TOP-SECRET') . '.Z29vZA=');
            self::fail('read');
        } catch (JwsError $error) {
            self::assertStringNotContainsString('TOP-SECRET', print_r($error->getTrace(), true));
            self::assertStringNotContainsString(Base64Url::encoded('TOP-SECRET'), print_r($error->getTrace(), true));
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
    }

    public function testAHeaderIsReadAsTheCrateReadsJson(): void
    {
        $set = self::set([['kty' => 'oct', 'k' => self::K, 'kid' => 'one']]);
        $key = static fn(string $header): mixed => self::why(
            static fn(): Jwk => Compact::read(self::token($header, '{}', ''))->key($set, Algorithm::HmacSha256),
        );
        self::assertSame('malformed', $key('{"alg":"HS256","kid":"one","x":1e999}'));
        $deep = str_repeat('[', 126) . str_repeat(']', 126);
        self::assertSame('malformed', $key('{"alg":"HS256","kid":"one","x":[' . $deep . ']}'));
        self::assertSame('malformed', $key(' ["HS256"]'));
        self::assertSame('unknown_key', $key('{"alg":"HS256","kid":"other","\u0000":1}'));
        self::assertInstanceOf(Jwk::class, $key(" {\"alg\":\"HS256\",\"kid\":\"one\",\"x\":[\"\\u0000\"]}"));
        self::assertSame(['HS256', null], [
            Compact::read(self::token('{"alg":"HS256","crit":["\u0000"],"\u0000":1}', '{}', ''))->member('alg'),
            Compact::read(self::token('{"alg":"HS256"}', '{}', ''))->member("\0"),
        ]);
    }

    public function testATokenOutOfItsFormIsMalformed(): void
    {
        $good = self::token('{"alg":"HS256"}', '{}', 'good');
        foreach ([
            '', 'e30', 'e30.e30', 'e30.e30.e30.e30', 'e30=.e30.Z29vZA', 'e30.e30=.Z29vZA',
            'e30.e30.Z29vZA=', 'e31.e30.Z29vZA', 'W10.e30.Z29vZA', 'bm9wZQ.e30.Z29vZA',
            self::token('{"alg":"HS256","kid":1}', '{}', 'good'),
            self::token('{"alg":"HS256","kid":null}', '{}', 'good'),
        ] as $written) {
            self::assertSame('malformed', self::why(static fn(): Compact => Compact::read($written)), $written);
        }
        self::assertSame('{}', Compact::read($good, \strlen($good))->payload());
        self::assertSame('malformed', self::why(static fn(): Compact => Compact::read($good, \strlen($good) - 1)));
        $long = self::token('{"alg":"HS256"}', str_repeat('7', Compact::MOST_COMPACT_BYTES), '');
        self::assertSame('malformed', self::why(static fn(): Compact => Compact::read($long)));
        // A token of millions of dots is refused by its length, before it is cut into parts.
        $dots = str_repeat('.', 20 * 1024 * 1024);
        memory_reset_peak_usage();
        $before = memory_get_usage();
        self::assertSame('malformed', self::why(static fn(): Compact => Compact::read($dots)));
        self::assertLessThan($before + 1024 * 1024, memory_get_peak_usage());
    }

    public function testTheAlgorithmIsOneThatIsAcceptedAndNothingIsCritical(): void
    {
        $accepted = [Algorithm::RsaPkcs1Sha256, Algorithm::Ed25519];
        $named = static fn(string $header): Compact => Compact::read(self::token($header, '{}', ''));
        self::assertSame(Algorithm::RsaPkcs1Sha256, $named('{"alg":"RS256"}')->algorithm($accepted));
        self::assertSame(Algorithm::Ed25519, $named('{"alg":"Ed25519"}')->algorithm($accepted));
        foreach (['{"alg":"HS256"}', '{"alg":"none"}', '{"alg":7}', '{}', '{"alg":"RS256","crit":[]}'] as $header) {
            self::assertSame(
                'algorithm',
                self::why(static fn(): Algorithm => $named($header)->algorithm($accepted)),
                $header,
            );
        }
    }

    public function testTheKeyIsTheOneNamedOrTheOnlyOneAndFitsTheAlgorithm(): void
    {
        $one = self::set([
            ['kty' => 'oct', 'k' => self::K, 'kid' => 'one'],
            ['kty' => 'OKP', 'crv' => 'X25519', 'x' => self::X, 'kid' => 'gone'],
        ]);
        $id = static fn(string $header, JwkSet $keys, Algorithm $algorithm = Algorithm::HmacSha256): mixed => self::why(
            static fn(): ?string => Compact::read(self::token($header, '{}', ''))->key($keys, $algorithm)->id(),
        );
        self::assertSame('one', $id('{"kid":"one"}', $one));
        self::assertSame('one', $id('{}', $one));
        self::assertSame('unknown_key', $id('{"kid":"other"}', $one));
        self::assertSame('unusable_key', $id('{"kid":"gone"}', $one));
        self::assertSame('unfit_key', $id('{"kid":"one"}', $one, Algorithm::RsaPkcs1Sha256));
        $two = self::set([['kty' => 'oct', 'k' => self::K], ['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => self::X]]);
        self::assertSame('unknown_key', $id('{}', $two));
        self::assertSame('unfit_key', $id('{}', self::set([['kty' => 'oct', 'k' => self::K, 'use' => 'enc']])));
    }

    public function testASignatureIsCheckedThroughTheVerifierHandedOver(): void
    {
        $key = self::set([['kty' => 'oct', 'k' => self::K]])->only();
        $ed = self::set([['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => self::X]])->only();
        self::assertInstanceOf(Jwk::class, $key);
        self::assertInstanceOf(Jwk::class, $ed);
        $check = static fn(string $signature, Algorithm $algorithm, Jwk $with): mixed => self::why(
            static function () use ($signature, $algorithm, $with): string {
                Compact::read(self::token('{"alg":"HS256"}', '{}', $signature))
                    ->verify(self::verifier(), $algorithm, $with);

                return 'ok';
            },
        );
        self::assertSame('ok', $check('good', Algorithm::HmacSha256, $key));
        self::assertSame('wrong_signature', $check('bad', Algorithm::HmacSha256, $key));
        self::assertSame('unfit_key', $check('good', Algorithm::Ed25519, $key));
        self::assertSame('unusable_key', $check('good', Algorithm::Ed25519, $ed));
        $longest = str_repeat("\0", Compact::MOST_SIGNATURE_BYTES);
        self::assertSame('wrong_signature', $check($longest, Algorithm::HmacSha256, $key));
        self::assertSame('malformed', $check("{$longest}\0", Algorithm::HmacSha256, $key));
    }

    public function testEachRefusalHasANameAndASentence(): void
    {
        foreach (JwsReason::cases() as $reason) {
            $error = new JwsError($reason);
            self::assertSame([$reason->value, $reason], [$error->kind, $error->reason]);
            self::assertStringStartsWith('the ', $error->getMessage());
        }
        self::assertSame(
            'the token is signed with an algorithm that is not accepted, or asks for an extension that is '
                . 'not understood',
            new JwsError(JwsReason::Algorithm)->getMessage(),
        );
        self::assertSame(
            'the key the token names cannot be read or is refused; check the keys that were given',
            new JwsError(JwsReason::UnusableKey)->getMessage(),
        );
    }
}
