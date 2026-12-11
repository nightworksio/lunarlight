<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use InvalidArgumentException;
use LogicException;
use Lunarlight\Bytes\Extension;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Webhook\IdToken;
use Lunarlight\Webhook\IdTokenRules;
use Lunarlight\Webhook\Internal\Claims;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Verified;
use OpenSSLAsymmetricKey;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;

final class IdTokenTest extends TestCase
{
    private const string ISSUER = 'https://token.actions.example';

    private const string AUDIENCE = 'https://hooks.example';

    private const int NOW = 1_800_000_000;

    private const array CLAIMS = [
        'iss' => self::ISSUER,
        'sub' => 'repo:org/plugin:ref:refs/heads/main',
        'aud' => self::AUDIENCE,
        'iat' => self::NOW - 10,
        'nbf' => self::NOW - 10,
        'exp' => self::NOW + 300,
        'repository' => 'org/plugin',
        'repository_id' => 42,
        'ref_protected' => true,
        'steps' => ['a'],
        'ratio' => 1.5,
    ];

    /** @var non-empty-string */
    private static string $ed;

    private static OpenSSLAsymmetricKey $rsa;

    /** @var array<string, string> */
    private static array $edKey;

    /** @var array<string, string> */
    private static array $rsaKey;

    public static function setUpBeforeClass(): void
    {
        // A key made from a seed for these tests alone, so no private key is written down.
        $pair = sodium_crypto_sign_seed_keypair(str_repeat("\x07", SODIUM_CRYPTO_SIGN_SEEDBYTES));
        self::$ed = sodium_crypto_sign_secretkey($pair);
        self::$edKey = [
            'kty' => 'OKP',
            'crv' => 'Ed25519',
            'x' => self::part(sodium_crypto_sign_publickey($pair)),
            'kid' => 'ed',
        ];
        $rsa = openssl_pkey_new(['private_key_bits' => 2048, 'private_key_type' => OPENSSL_KEYTYPE_RSA]);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $rsa);
        self::$rsa = $rsa;
        $details = openssl_pkey_get_details($rsa);
        self::assertIsArray($details);
        self::assertIsArray($details['rsa']);
        ['n' => $n, 'e' => $e] = $details['rsa'];
        self::assertIsString($n);
        self::assertIsString($e);
        self::$rsaKey = ['kty' => 'RSA', 'n' => self::part($n), 'e' => self::part($e), 'kid' => 'rsa'];
    }

    public function testATokenItsIssuerSignedIsTakenWithWhatItSays(): void
    {
        $token = self::signed();
        $taken = self::check($token);
        self::assertSame(self::ISSUER, $taken->issuer);
        self::assertSame(self::CLAIMS['sub'], $taken->subject());
        self::assertSame('org/plugin', $taken->claim('repository'));
        self::assertSame('42', $taken->claim('repository_id'));
        self::assertSame('true', $taken->claim('ref_protected'));
        self::assertNull($taken->claim('steps'));
        self::assertNull($taken->claim('ratio'));
        self::assertNull($taken->claim('absent'));
        self::assertSame(Proof::Presented, $taken->verified->proof);
        $signed = substr($token, 0, (int) strrpos($token, '.'));
        self::assertSame('openid:' . hash('sha256', $signed), $taken->verified->id);
        self::assertEquals(new DateTimeImmutable('@' . (self::NOW + 360)), $taken->verified->until);
        $rsa = self::signed(head: ['alg' => 'RS256', 'kid' => 'rsa'], by: 'rsa');
        self::assertSame(self::ISSUER, self::check($rsa)->issuer);
    }

    public function testEitherEngineChecksATokenTheSame(): void
    {
        $token = self::signed();
        $made = static fn(): array => [self::rules(['claims' => ['repository' => 'org/*']]), self::jwks()];
        $parts = [$made(), Extension::without($made)];
        foreach ($parts as [$rules]) {
            foreach ($parts as [, $keys]) {
                $taken = $rules->check($token, $keys, new DateTimeImmutable('@' . self::NOW));
                self::assertSame(self::ISSUER, $taken->issuer);
                self::assertSame(self::CLAIMS['sub'], $taken->subject());
                self::assertSame('org/plugin', $taken->claim('repository'));
                self::assertSame('42', $taken->claim('repository_id'));
                self::assertSame('true', $taken->claim('ref_protected'));
                self::assertNull($taken->claim('steps'));
                self::assertNull($taken->claim("\xFF"));
                self::assertSame(Proof::Presented, $taken->verified->proof);
                self::assertSame(
                    'openid:' . hash('sha256', substr($token, 0, (int) strrpos($token, '.'))),
                    $taken->verified->id,
                );
                self::assertEquals(new DateTimeImmutable('@' . (self::NOW + 360)), $taken->verified->until);
                $seen = new FakeSeen();
                self::assertSame(
                    $taken->verified,
                    $taken->verified->once($seen, new DateTimeImmutable('@' . self::NOW)),
                );
                self::assertEquals(
                    [$taken->verified->id => new DateTimeImmutable('@' . (self::NOW + 360))],
                    $seen->until,
                );
            }
        }
    }

    /** The engine's rules are text. A rule that is none is still one the token is held to. */
    public function testARuleThatIsNotTextIsHeldAllTheSame(): void
    {
        $token = self::signed();
        self::assertRefusedAs(Reason::WrongNonce, $token, ['nonce' => "\xFF"]);
        self::assertRefusedAs(Reason::WrongAudience, $token, ['party' => "\xFF"]);
        self::assertSame(self::ISSUER, self::check($token, ['issuers' => [self::ISSUER, "\xFF"]])->issuer);
        self::assertSame(self::ISSUER, self::check($token, ['audiences' => ["\xFF", self::AUDIENCE]])->issuer);
        self::assertSame(self::ISSUER, self::check($token, ['audiences' => [self::AUDIENCE, "\xFF"]])->issuer);
    }

    public function testNothingATokenSaysOfWhomIsShown(): void
    {
        $taken = self::check(self::signed());
        ob_start();
        var_dump($taken);
        $dumped = (string) ob_get_clean();
        foreach ([
            $dumped,
            print_r($taken, true),
            var_export($taken, true),
            print_r((array) $taken, true),
            (string) json_encode($taken, JSON_UNESCAPED_SLASHES),
        ] as $shown) {
            self::assertStringContainsString(self::ISSUER, $shown);
            self::assertStringNotContainsString('org/plugin', $shown);
            self::assertStringNotContainsString('refs/heads', $shown);
        }
        self::assertStringContainsString('[REDACTED]', $dumped);
        $this->expectException(LogicException::class);
        serialize($taken);
    }

    public function testATokenIsNotMadeFromASerialisedText(): void
    {
        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('an ID token is not unserialised');
        (new ReflectionClass(IdToken::class))->newInstanceWithoutConstructor()->__unserialize([]);
    }

    public function testATokenNotInItsFormIsMalformed(): void
    {
        $token = self::signed();
        [$head, $claims, $signature] = explode('.', $token);
        foreach ([
            '',
            'plain',
            "{$head}.{$claims}",
            "{$token}.{$signature}",
            "!!.{$claims}.{$signature}",
            "{$head}.!!.{$signature}",
            self::part('not json') . ".{$claims}.{$signature}",
            self::part('["alg","EdDSA"]') . ".{$claims}.{$signature}",
            self::part('[]') . ".{$claims}.{$signature}",
            "{$head}." . self::part('"claims"') . ".{$signature}",
            "{$head}." . self::part('{"a":1e999}') . ".{$signature}",
            "{$head}.{$claims}.!!",
            "{$token}=",
        ] as $text) {
            IdTokenTest::assertRefusedAs(Reason::Malformed, $text, what: 'id_token');
        }
    }

    public function testATokenIsReadUpToItsMostBytes(): void
    {
        $start = self::part('{"alg":"none"}') . '.' . self::part('{}') . '.';
        $longest = $start . str_repeat('A', 16 * 1024 - \strlen($start));
        self::assertRefusedAs(Reason::Algorithm, $longest);
        self::assertRefusedAs(Reason::Malformed, "{$longest}A", what: 'id_token');
    }

    public function testATokenChoosesNoAlgorithmThatIsNotAccepted(): void
    {
        foreach ([
            ['alg' => 'none', 'kid' => 'ed'],
            ['alg' => 'HS256', 'kid' => 'ed'],
            ['alg' => 'eddsa', 'kid' => 'ed'],
            ['kid' => 'ed'],
        ] as $head) {
            self::assertRefusedAs(Reason::Algorithm, self::signed(head: $head));
        }
        foreach ([['exp'], null] as $critical) {
            $head = ['alg' => 'EdDSA', 'kid' => 'ed', 'crit' => $critical];
            self::assertRefusedAs(self::told(Reason::Critical), self::signed(head: $head));
        }
        self::assertRefusedAs(Reason::Algorithm, self::signed(), ['algorithms' => [Algorithm::RsaPkcs1Sha256]]);
        self::assertSame(self::ISSUER, self::check(self::signed(), ['algorithms' => [Algorithm::Ed25519]])->issuer);
        // RFC 9864 names the algorithm by its curve.
        $curved = self::signed(head: ['alg' => 'Ed25519', 'kid' => 'ed']);
        self::assertSame(self::ISSUER, self::check($curved)->issuer);
    }

    public function testAKeyIsTheOneTheTokenNamesOrElseTheOnlyOne(): void
    {
        $unnamed = self::signed(head: ['alg' => 'EdDSA']);
        self::assertSame(self::ISSUER, self::check($unnamed, [], [self::$edKey])->issuer);
        self::assertRefusedAs(Reason::UnknownKey, $unnamed);
        self::assertRefusedAs(Reason::UnknownKey, $unnamed, [], []);
        self::assertRefusedAs(Reason::UnknownKey, self::signed(head: ['alg' => 'EdDSA', 'kid' => 'other']));
        self::assertRefusedAs(self::told(Reason::UnfitKey), $unnamed, [], [self::$rsaKey]);
        // A member that is no key is passed over, and leaves no key to take.
        self::assertRefusedAs(Reason::UnknownKey, $unnamed, [], [null]);
        self::assertRefusedAs(Reason::UnknownKey, $unnamed, [], ['key']);
        self::assertSame(self::ISSUER, self::check($unnamed, [], ['key', self::$edKey])->issuer);
        $named = self::signed(head: ['alg' => 'EdDSA', 'kid' => 'ed']);
        self::assertRefusedAs(Reason::UnknownKey, $named, [], ['ed', null, ['kid' => 'other']]);
    }

    /** @return iterable<string, array{array<string, mixed>, Reason}> */
    public static function keys(): iterable
    {
        // A key that is not read is passed over, and a token that names it names one that cannot be
        // used.
        yield 'of another type' => [['kty' => 'RSA'], Reason::UnusableKey];
        yield 'of an elliptic curve' => [['kty' => 'EC'], Reason::UnusableKey];
        yield 'on another curve' => [['crv' => 'X25519'], Reason::UnusableKey];
        yield 'on no curve' => [['crv' => null], Reason::UnusableKey];
        yield 'for another algorithm' => [['alg' => 'RS256'], self::told(Reason::UnfitKey)];
        yield 'for encryption' => [['use' => 'enc'], self::told(Reason::UnfitKey)];
        yield 'too short' => [['x' => 'AAAA'], Reason::UnusableKey];
        yield 'not base64' => [['x' => '!!'], Reason::UnusableKey];
        yield 'a number' => [['x' => 1], Reason::UnusableKey];
        yield 'missing' => [['x' => null], Reason::UnusableKey];
        yield 'too long' => [['x' => self::part(str_repeat("\x01", 33))], Reason::UnusableKey];
    }

    /** @param array<string, mixed> $changes */
    #[DataProvider('keys')]
    public function testAKeyIsOfTheTypeTheAlgorithmIsCheckedWith(array $changes, Reason $reason): void
    {
        $key = array_filter([...self::$edKey, ...$changes], static fn(mixed $value): bool => $value !== null);
        self::assertRefusedAs($reason, self::signed(), [], [$key]);
    }

    public function testAKeyThatSaysItIsForTheAlgorithmAndForSigningIsUsed(): void
    {
        $key = [...self::$edKey, 'alg' => 'EdDSA', 'use' => 'sig'];
        self::assertSame(self::ISSUER, self::check(self::signed(), [], [$key])->issuer);
        $rsa = self::signed(head: ['alg' => 'RS256', 'kid' => 'rsa'], by: 'rsa');
        self::assertRefusedAs(Reason::UnusableKey, $rsa, [], [[...self::$rsaKey, 'n' => 'AQAB']]);
        self::assertRefusedAs(
            self::told(Reason::UnfitKey),
            self::signed(head: ['alg' => 'RS256', 'kid' => 'ed'], by: 'rsa'),
        );
    }

    public function testASignatureThatDoesNotHoldIsWrong(): void
    {
        $token = self::signed();
        $at = (int) strrpos($token, '.');
        $signed = substr($token, 0, $at);
        $signature = (string) base64_decode(strtr(substr($token, $at + 1), '-_', '+/'), true);
        $altered = ($signature[0] ^ "\x01") . substr($signature, 1);
        $other = self::part((string) json_encode(['alg' => 'EdDSA', 'kid' => 'ed']))
            . '.' . self::part((string) json_encode(['sub' => 'else'] + self::CLAIMS));
        $rsa = self::signed(head: ['alg' => 'RS256', 'kid' => 'rsa'], by: 'rsa');
        $rsaSigned = substr($rsa, 0, (int) strrpos($rsa, '.'));
        foreach ([
            "{$signed}." . self::part($altered),
            "{$signed}." . self::part(substr($signature, 0, 63)),
            "{$other}." . substr($token, $at + 1),
            "{$signed}.",
            "{$rsaSigned}." . self::part($signature),
            "{$rsaSigned}.",
        ] as $text) {
            self::assertRefusedAs(Reason::WrongSignature, $text);
        }
    }

    public function testATokenOfAnotherIssuerIsRefused(): void
    {
        foreach (['https://evil.example', null, 1] as $issuer) {
            self::assertRefusedAs(Reason::WrongIssuer, self::signed(['iss' => $issuer]));
        }
        $other = self::signed(['iss' => 'https://other.example']);
        self::assertSame(
            'https://other.example',
            self::check($other, ['issuers' => [self::ISSUER, 'https://other.example']])->issuer,
        );
    }

    public function testATokenAboutNobodyIsNoIdToken(): void
    {
        foreach ([null, '', 42] as $subject) {
            self::assertRefusedAs(Reason::Malformed, self::signed(['sub' => $subject]), what: 'id_token');
        }
    }

    /** @return iterable<string, array{array<string, mixed>, array<string, mixed>, bool}> */
    public static function audiences(): iterable
    {
        $second = 'https://second.example';
        $both = ['audiences' => [self::AUDIENCE, $second]];
        $party = ['party' => 'android'];
        yield 'in a list' => [['aud' => [self::AUDIENCE]], [], true];
        yield 'the second' => [['aud' => $second], $both, true];
        yield 'none' => [['aud' => null], [], false];
        yield 'a number' => [['aud' => 1], [], false];
        yield 'an empty list' => [['aud' => []], [], false];
        yield 'an object' => [['aud' => (object) ['0' => self::AUDIENCE]], [], false];
        yield 'an empty object' => [['aud' => (object) []], [], false];
        yield 'beside a claim whose name starts with NUL' => [["\0aud" => 'x'], [], true];
        yield 'a number among them' => [['aud' => [self::AUDIENCE, 1]], [], false];
        yield 'another' => [['aud' => 'https://other.example'], [], false];
        yield 'one not accepted among several' => [
            ['aud' => [self::AUDIENCE, $second], 'azp' => self::AUDIENCE],
            [],
            false,
        ];
        yield 'several, and the party' => [['aud' => [self::AUDIENCE, $second], 'azp' => self::AUDIENCE], $both, true];
        yield 'several, and no party' => [['aud' => [self::AUDIENCE, $second]], $both, false];
        yield 'a party among them' => [['azp' => self::AUDIENCE], [], true];
        yield 'a party not among them' => [['azp' => $second], [], false];
        yield 'a party that is a number' => [['azp' => 1], [], false];
        yield 'a party that is null' => [['azp' => null], [], false];
        yield 'the party wanted' => [['azp' => 'android'], $party, true];
        yield 'another party than wanted' => [['azp' => self::AUDIENCE], $party, false];
        yield 'no party where one is wanted' => [[], $party, false];
        yield 'a number where a party is wanted' => [['azp' => 1], $party, false];
    }

    /**
     * @param array<string, mixed> $claims
     * @param array<string, mixed> $rules
     */
    #[DataProvider('audiences')]
    public function testATokenIsForAudiencesAcceptedHereAndNoOther(array $claims, array $rules, bool $accepted): void
    {
        self::assertAccepted($accepted, Reason::WrongAudience, self::signed($claims, keep: true), $rules);
    }

    /** @return iterable<string, array{0: array<string, mixed>, 1: array<string, mixed>, 2: bool, 3?: bool}> */
    public static function times(): iterable
    {
        $now = self::NOW;
        $long = ['lifetime' => 3600];
        $exact = ['leeway' => 0];
        yield 'no expiry' => [['exp' => null], [], false];
        yield 'no issue' => [['iat' => null], [], false];
        yield 'no start' => [['nbf' => null], [], true];
        yield 'an expiry as text' => [['exp' => (string) ($now + 300)], [], false];
        yield 'just expired' => [['exp' => $now - 60], [], false];
        yield 'expired within the leeway' => [['exp' => $now - 59, 'iat' => $now - 100], [], true];
        yield 'issued ahead' => [['iat' => $now + 61], [], false];
        yield 'issued ahead within the leeway' => [['iat' => $now + 60, 'nbf' => $now], [], true];
        yield 'not valid yet' => [['nbf' => $now + 61], [], false];
        yield 'valid within the leeway' => [['nbf' => $now + 60], [], true];
        yield 'a start as text' => [['nbf' => 'now'], [], false];
        yield 'a start of null' => [['nbf' => null], [], false, true];
        yield 'a start with a fraction' => [['nbf' => 1.5], [], false];
        yield 'expires before issued' => [['exp' => $now + 10, 'iat' => $now + 11], [], false];
        yield 'expires as issued' => [['exp' => $now + 10, 'iat' => $now + 10], [], true];
        yield 'lives as long as it may' => [['iat' => $now - 10, 'exp' => $now + 3590], $long, true];
        yield 'lives too long' => [['iat' => $now - 10, 'exp' => $now + 3591], $long, false];
        yield 'expires now' => [['exp' => $now], $exact, false];
        yield 'expires in a second' => [['exp' => $now + 1], $exact, true];
        yield 'issued in a second' => [['iat' => $now + 1], $exact, false];
        yield 'valid in a second' => [['nbf' => $now + 1], $exact, false];
        yield 'past every whole number read' => [['exp' => 2 ** 53], [], false];
    }

    /**
     * @param array<string, mixed> $claims
     * @param array<string, mixed> $rules
     */
    #[DataProvider('times')]
    public function testATokenHoldsFromWhenItIsIssuedUntilItExpiresGiveOrTakeTheLeeway(
        array $claims,
        array $rules,
        bool $accepted,
        bool $keep = false,
    ): void {
        self::assertAccepted($accepted, Reason::OutsideTolerance, self::signed($claims, keep: $keep), $rules);
    }

    public function testATokenAcceptedPastTheLastDateIsAcceptedUntilThen(): void
    {
        $far = self::check(self::signed(['exp' => 2 ** 53 - 1]));
        // To the second: the engine's last instant is the end of that second, and the package's its start.
        self::assertSame(253402207200, $far->verified->until?->getTimestamp());
        $late = self::signed(['exp' => self::NOW - 1_000_000, 'iat' => self::NOW - 2_000_000]);
        $forever = self::check($late, ['leeway' => PHP_INT_MAX]);
        self::assertSame(253402207200, $forever->verified->until?->getTimestamp());
    }

    public function testTheTimeIsThisMomentUnlessItIsGiven(): void
    {
        $now = time();
        $token = self::signed(['iat' => $now, 'nbf' => $now, 'exp' => $now + 300]);
        $rules = new IdTokenRules([self::ISSUER], [self::AUDIENCE]);
        self::assertSame(self::ISSUER, $rules->check($token, self::jwks())->issuer);
    }

    public function testASignInIsAcceptedForAsLongAsItsMaxAgeAndTheLeeway(): void
    {
        $recent = ['maxAge' => 600];
        foreach ([
            [null, false],
            ['then', false],
            [self::NOW - 660, true],
            [self::NOW - 661, false],
            [self::NOW, true],
        ] as [$at, $accepted]) {
            self::assertAccepted($accepted, Reason::StaleSignIn, self::signed(['auth_time' => $at]), $recent);
        }
        self::assertSame(self::ISSUER, self::check(self::signed(['auth_time' => 0]))->issuer);
    }

    public function testANonceThatIsAskedForHasToBeTheOne(): void
    {
        $asked = ['nonce' => 'n-0S6_WzA2Mj'];
        foreach ([
            ['n-0S6_WzA2Mj', true],
            ['n-0S6_WzA2Mk', false],
            ['n-0S6_WzA2Mj2', false],
            ['', false],
            [1, false],
            [null, false],
        ] as [$nonce, $accepted]) {
            self::assertAccepted($accepted, Reason::WrongNonce, self::signed(['nonce' => $nonce]), $asked);
        }
        self::assertSame(self::ISSUER, self::check(self::signed(['nonce' => '']), ['nonce' => ''])->issuer);
        self::assertSame(self::ISSUER, self::check(self::signed(['nonce' => 'any']))->issuer);
    }

    public function testAClaimHasToMatchItsPatternAndTheFirstByNameThatDoesNotIsNamed(): void
    {
        $token = self::signed();
        self::assertSame(self::ISSUER, self::check($token, ['claims' => ['repository' => 'org/*']])->issuer);
        self::assertSame(
            self::ISSUER,
            self::check($token, ['claims' => ['repository_id' => '4?', 'ref_protected' => 'true']])->issuer,
        );
        foreach ([
            [['repository' => 'org'], 'repository'],
            [['repository' => 'other/*'], 'repository'],
            [['ref_protected' => 'false'], 'ref_protected'],
            [['steps' => '*'], 'steps'],
            [['ratio' => '*'], 'ratio'],
            [['absent' => '*'], 'absent'],
            [['zz' => 'x', 'repository' => 'x', 'aa' => 'x'], 'aa'],
            [['ab' => 'x', 'a' => 'x', '1' => 'x'], '1'],
        ] as [$claims, $name]) {
            $refused = self::assertRefusedAs(Reason::WrongClaim, $token, ['claims' => $claims], what: $name);
            self::assertSame("the token carries no accepted value of the claim {$name}", $refused->getMessage());
        }
    }

    public function testWhatATokenSaysIsHeldToTheRulesInTheirOrder(): void
    {
        $all = ['maxAge' => 1, 'nonce' => 'n', 'claims' => ['repository' => 'x']];
        $claims = ['iss' => 'x', 'sub' => '', 'aud' => 'x', 'exp' => 0];
        foreach ([
            [[], Reason::WrongIssuer],
            [['iss' => self::ISSUER], Reason::Malformed],
            [['sub' => 's'], Reason::WrongAudience],
            [['aud' => self::AUDIENCE], Reason::OutsideTolerance],
            [['exp' => self::NOW + 300], Reason::StaleSignIn],
            [['auth_time' => self::NOW], Reason::WrongNonce],
            [['nonce' => 'n'], Reason::WrongClaim],
        ] as [$fix, $reason]) {
            $claims = [...$claims, ...$fix];
            $refused = self::refusal(self::signed($claims), $all);
            self::assertSame($reason, $refused->reason);
        }
    }

    public function testRulesThatCannotBeReadAreRefused(): void
    {
        foreach ([
            ['issuers' => []],
            ['audiences' => []],
            ['issuers' => [1]],
            ['audiences' => [self::AUDIENCE, null]],
            ['algorithms' => ['none']],
            ['algorithms' => ['RS256']],
            ['algorithms' => [Algorithm::HmacSha256]],
            ['leeway' => -1],
            ['maxAge' => -1],
            ['lifetime' => -1],
            ['claims' => ['repository' => 1]],
            ['claims' => ['repository' => "org/\xFF*"]],
            ['claims' => ["\xFF" => '*']],
        ] as $wrong) {
            try {
                self::rules($wrong);
                self::fail('the rules were read: ' . json_encode($wrong, JSON_INVALID_UTF8_SUBSTITUTE));
            } catch (InvalidArgumentException) {
                self::addToAssertionCount(1);
            }
        }
        $zero = new IdTokenRules([self::ISSUER], [self::AUDIENCE], leeway: 0, maxAge: 0, lifetime: 0);
        self::assertRefusedAsBy($zero, Reason::OutsideTolerance, self::signed());
    }

    public function testAPatternStaysWithinEachPartAndCaseCounts(): void
    {
        foreach ([
            ['org/*', 'org/x', true],
            ['org/*', 'org/', true],
            ['org/*', 'org/a/b', false],
            ['org/*', 'org-evil/x', false],
            ['org/*', 'Org/x', false],
            ['org/*', 'org', false],
            ['refs/heads/main', 'refs/heads/main', true],
            ['refs/heads/main', 'refs/heads/main2', false],
            ['refs/tags/v?.*', 'refs/tags/v1.2', true],
            ['refs/tags/v?.*', 'refs/tags/v12.2', false],
            ['*', 'a/b', false],
            ['*/*', 'a/b', true],
            ['', '', true],
            ['', '1', false],
            ['**', '', true],
            ['*a*', 'aa', true],
            ['*a*', 'bbb', false],
            ['?', 'é', true],
            ['?', '😀', true],
            ['??', '😀', false],
            ['a?c', 'ac', false],
            ['*-alpine', '2.11.7-alpine3', false],
        ] as [$pattern, $claim, $matched]) {
            self::assertSame($matched, Claims::matches($pattern, $claim), "{$pattern} {$claim}");
        }
        self::assertFalse(Claims::matches(str_repeat('*a', 512), str_repeat('a', 511)));
    }

    public function testATokenTakenOnceIsRefusedTheSecondTime(): void
    {
        $taken = self::check(self::signed());
        $seen = new FakeSeen();
        $now = new DateTimeImmutable('@' . self::NOW);
        self::assertSame($taken->verified, $taken->verified->once($seen, $now));
        VerifierTest::assertRefused(Reason::Replayed, static fn(): Verified => $taken->verified->once($seen, $now));
    }

    /**
     * A token of the claims of {@see self::CLAIMS} and `claims`: one given as null is left out, unless
     * `keep` says it is written as null.
     *
     * @param array<string, mixed> $claims
     * @param array<string, mixed> $head
     */
    private static function signed(
        array $claims = [],
        array $head = ['alg' => 'EdDSA', 'kid' => 'ed'],
        string $by = 'ed',
        bool $keep = false,
    ): string {
        $all = [...self::CLAIMS, ...$claims];
        if (!$keep) {
            $all = array_filter($all, static fn(mixed $value): bool => $value !== null);
        }
        $signed = self::part((string) json_encode($head)) . '.' . self::part((string) json_encode($all));
        if ($by === 'ed') {
            return "{$signed}." . self::part(sodium_crypto_sign_detached($signed, self::$ed));
        }
        $signature = '';
        openssl_sign($signed, $signature, self::$rsa, OPENSSL_ALGO_SHA256);
        self::assertIsString($signature);

        return "{$signed}." . self::part($signature);
    }

    /**
     * @param array<string, mixed> $rules
     * @param ?list<mixed> $keys
     */
    private static function check(string $token, array $rules = [], ?array $keys = null): IdToken
    {
        return self::rules($rules)->check($token, self::jwks($keys), new DateTimeImmutable('@' . self::NOW));
    }

    /** @param array<string, mixed> $rules */
    private static function rules(array $rules): IdTokenRules
    {
        // Made from what the test names, of any type, as a caller without the analysis would.
        $made = new ReflectionClass(IdTokenRules::class)
            ->newInstanceArgs(['issuers' => [self::ISSUER], 'audiences' => [self::AUDIENCE], ...$rules]);
        self::assertInstanceOf(IdTokenRules::class, $made);

        return $made;
    }

    /** @param ?list<mixed> $keys */
    private static function jwks(?array $keys = null): JwkSet
    {
        return JwkSet::read((string) json_encode(['keys' => $keys ?? [self::$edKey, self::$rsaKey]]));
    }

    /**
     * @param array<string, mixed> $rules
     * @param ?list<mixed> $keys
     */
    private static function refusal(string $token, array $rules = [], ?array $keys = null): Refused
    {
        try {
            self::check($token, $rules, $keys);
        } catch (Refused $refused) {
            return $refused;
        }
        throw new LogicException('it was accepted');
    }

    /**
     * `reason`, where the extension checks the token: the package's own code names a critical
     * header and an unfit key as an algorithm that is not accepted.
     */
    private static function told(Reason $reason): Reason
    {
        return Extension::answers('webhook') ? $reason : Reason::Algorithm;
    }

    /**
     * @param array<string, mixed> $rules
     * @param ?list<mixed> $keys
     */
    private static function assertRefusedAs(
        Reason $reason,
        string $token,
        array $rules = [],
        ?array $keys = null,
        ?string $what = null,
    ): Refused {
        return VerifierTest::assertRefused($reason, static fn(): IdToken => self::check($token, $rules, $keys), $what);
    }

    private static function assertRefusedAsBy(IdTokenRules $rules, Reason $reason, string $token): void
    {
        VerifierTest::assertRefused(
            $reason,
            static fn(): IdToken => $rules->check($token, self::jwks(), new DateTimeImmutable('@' . self::NOW)),
        );
    }

    /** @param array<string, mixed> $rules */
    private static function assertAccepted(bool $accepted, Reason $reason, string $token, array $rules): void
    {
        if ($accepted) {
            self::assertSame(self::ISSUER, self::check($token, $rules)->issuer);
        } else {
            self::assertSame($reason, self::refusal($token, $rules)->reason);
        }
    }

    private static function part(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }
}
