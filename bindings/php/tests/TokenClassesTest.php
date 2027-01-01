<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Problem;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Token\Codes;
use Lunarlight\Token\Expect;
use Lunarlight\Token\Hash;
use Lunarlight\Token\KeptCode;
use Lunarlight\Token\Keys;
use Lunarlight\Token\Mint;
use Lunarlight\Token\Reason;
use Lunarlight\Token\Signing;
use Lunarlight\Token\Token;
use Lunarlight\Token\TokenError;
use Lunarlight\Token\Totp;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's token classes beyond what the vectors ask: the constants, a link signed under
 * each kind of key and spent once, a code typed from a mail and from an app, and what is refused.
 */
final class TokenClassesTest extends TestCase
{
    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('token');
        self::assertSame(
            [
                $crate['RANDOM_BYTES'], $crate['MOST_LIFE'], $crate['MOST_SUBJECT_BYTES'], $crate['FEWEST_KEY_BYTES'],
                $crate['LEEWAY'], $crate['DIGITS'], $crate['FEWEST_DIGITS'], $crate['MOST_DIGITS'],
            ],
            [
                Token::RANDOM_BYTES, Mint::MOST_LIFE, Mint::MOST_SUBJECT_BYTES, Keys::FEWEST_KEY_BYTES,
                Expect::LEEWAY, Codes::DIGITS, Codes::DIGITS, Codes::MOST_DIGITS,
            ],
        );
        self::assertSame(
            [
                $crate['TOTP_STEP'], $crate['TOTP_WINDOW'], $crate['TOTP_DIGITS'], $crate['TOTP_MOST_DIGITS'],
                $crate['TOTP_SECRET_BYTES'], $crate['TOTP_MOST_STEP'],
            ],
            [
                Totp::STEP, Totp::WINDOW, Totp::DIGITS, Totp::MOST_DIGITS, Totp::SECRET_BYTES, Totp::MOST_STEP,
            ],
        );
        self::assertIsArray($crate['KINDS']);
        self::assertSame(array_column($crate['KINDS'], 0), array_column(Reason::cases(), 'value'));
    }

    public function testALinkIsSignedReadAndSpentOnce(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2026-12-01T10:00:00Z'));
        $key = new SharedKey(random_bytes(32));
        $signing = Signing::hmac('2026-12', $key);
        $invite = new Mint('invite', 86_400, 'project-7', 'acme', 'shop');
        $minted = $signing->mint($invite, clock: $clock);
        // The link carries the token; the issuer keeps its hash, never the token.
        $link = 'https://acme.example/join?token=' . $minted->token()->expose();
        $kept = (string) $minted->hash;

        $presented = Secret::of(substr($link, \strlen('https://acme.example/join?token=')));
        $claims = new Keys()->hmac('2026-12', $key)
            ->read($presented, new Expect('invite', issuer: 'acme', audience: 'shop'), $clock);
        self::assertSame([$kept, 'project-7'], [(string) $claims->hash, $claims->subject]);

        self::assertSame(
            ['invite', 86_400, 'project-7', 'acme', 'shop'],
            [$invite->purpose, $invite->lasts, $invite->subject, $invite->issuer, $invite->audience],
        );
        self::assertSame(['2026-12', '2026-12'], [$signing->id, $claims->keyId]);
        self::assertTrue($claims->hash->equals($minted->hash));
        self::assertSame($kept, (string) $claims->spend->hash);
        self::assertSame('2026-12-02 10:01', $claims->spend->until->format('Y-m-d H:i'));
        self::assertSame('project-7', $claims->once(true)->subject);
        $again = Printing::thrown(static fn(): mixed => $claims->once(false));
        self::assertInstanceOf(TokenError::class, $again);
        self::assertSame([Reason::AlreadyUsed, true], [$again->reason, $again->refused]);
    }

    public function testEachKeyReadsWhatItSignedAndAnOldOneIsKept(): void
    {
        $private = PrivateKey::drawn(KeyKind::Ed25519);
        $old = new SharedKey(random_bytes(32));
        $keys = new Keys()->hmac('old', $old)->ed25519('new', $private->public());
        self::assertSame([['old', 'new'], 2], [$keys->ids(), $keys->size]);
        foreach ([Signing::hmac('old', $old), Signing::ed25519('new', $private)] as $signing) {
            $token = Secret::of($signing->mint(new Mint('invite', 60))->token()->expose());
            $claims = $keys->read($token, new Expect('invite'));
            self::assertSame([$signing->id, null, null], [$claims->keyId, $claims->subject, $claims->issuer]);
            self::assertGreaterThan($claims->issued, $claims->expires);
        }
        self::assertSame(['invite', 60, null, null], [
            new Expect('invite')->purpose, new Expect('invite')->leeway, new Expect('invite')->issuer,
            new Expect('invite')->audience,
        ]);
        $expect = new Expect('invite', issuer: 'acme', audience: 'shop');
        self::assertSame(['acme', 'shop'], [$expect->issuer, $expect->audience]);
    }

    public function testAKeptCodeIsTheSameAsAnotherOnlyWhereItsDigitsAre(): void
    {
        $kept = KeptCode::read('hmac-sha256:' . str_repeat('a', 64));
        self::assertTrue($kept->equals(KeptCode::read('hmac-sha256:' . str_repeat('a', 64))));
        self::assertFalse($kept->equals(KeptCode::read('hmac-sha256:' . str_repeat('b', 64))));
    }

    public function testATokenOfNoClaimIsFoundByItsHash(): void
    {
        [$first, $second] = [Token::random(), Token::random()];
        self::assertNotSame($first->expose(), $second->expose());
        $hashes = [$first->hash, $second->hash];
        self::assertTrue(Hash::among($hashes, Secret::of($second->expose()))?->equals($second->hash));
        self::assertNull(Hash::among($hashes, Secret::of('another')));
        self::assertTrue($first->hash->holds(Secret::of($first->expose())));
        self::assertFalse($first->hash->holds(Secret::of($second->expose())));
        self::assertTrue(Hash::of(Secret::of($first->expose()))->equals($first->hash));
        self::assertSame("sha256:{$first->hash->hex}", (string) $first->hash);
        self::assertFalse($first->hash->equals($second->hash));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $wrong = Printing::thrown(static fn(): mixed => Hash::among(['sha256:'], Secret::of('a')));
        self::assertSame([TypeError::class, 'a Hash was expected'], [$wrong::class, $wrong->getMessage()]);
    }

    public function testACodeTypedFromAMailHoldsForItsPurposeAlone(): void
    {
        $codes = new Codes(new SharedKey(random_bytes(32)))->digits(8);
        self::assertSame(8, $codes->length);
        $minted = $codes->mint('sign-in', 'ada@example.test');
        $typed = Secret::of($minted->code()->expose());
        self::assertMatchesRegularExpression('/^\d{8}$/', $typed->expose());
        self::assertTrue($codes->holds($minted->kept, 'sign-in', 'ada@example.test', $typed));
        self::assertFalse($codes->holds($minted->kept, 'invite', 'ada@example.test', $typed));
        self::assertFalse($codes->holds($minted->kept, 'sign-in', 'ada@example.test', Secret::of('not a code')));
        self::assertTrue($codes->kept('sign-in', 'ada@example.test', $typed)->equals($minted->kept));
    }

    public function testACodeOfAnAppIsTakenOnce(): void
    {
        $totp = Totp::draw()->digits(8);
        self::assertSame(8, $totp->length);
        $at = new DateTimeImmutable('2026-12-01T10:00:00Z');
        $step = Totp::stepOf($at);
        self::assertSame(59_870_640, $step);
        $clock = new StoppedClock($at);
        $code = Secret::of($totp->code($step)->expose());
        self::assertSame($step, $totp->check($code, clock: $clock));
        self::assertNull($totp->check($code, $step, $clock));
        self::assertNull(Totp::stepOf(new DateTimeImmutable('1969-12-31')));
        $uri = $totp->uri('Acme', 'ada')->expose();
        self::assertStringContainsString($totp->base32()->expose(), $uri);
        self::assertStringEndsWith('&digits=8&period=30', $uri);
    }

    /** @return array<string, array{Closure(): mixed, Reason, ?Failure}> */
    public static function refused(): array
    {
        $key = static fn(): SharedKey => new SharedKey(random_bytes(32));
        $short = static fn(): SharedKey => new SharedKey('short');
        $signing = static fn(): Signing => Signing::hmac('a', $key());
        $curve = static fn(): PrivateKey => PrivateKey::drawn(KeyKind::EcP256);
        $dry = static fn(): Randomizer => new Randomizer(new Handed(''));
        // The two halves are of two keys, so the signer refuses to sign with them.
        $parted = static fn(): Signing => Signing::ed25519('a', self::parted());

        return [
            'an id that is none' => [static fn(): mixed => Signing::hmac('a b', $key()), Reason::BadKeyId, null],
            'a key too short to sign' => [static fn(): mixed => Signing::hmac('a', $short()), Reason::WeakKey, null],
            'a key of another curve' => [
                static fn(): mixed => Signing::ed25519('a', $curve()), Reason::WrongKey, null,
            ],
            'a key too short to read' => [
                static fn(): mixed => new Keys()->hmac('a', $short()), Reason::WeakKey, null,
            ],
            'a public key of another curve' => [
                static fn(): mixed => new Keys()->ed25519('a', $curve()->public()), Reason::WrongKey, null,
            ],
            'a key too short for codes' => [static fn(): mixed => new Codes($short()), Reason::WeakKey, null],
            'codes of fewer digits than none' => [
                static fn(): mixed => new Codes($key())->digits(-1), Reason::BadDigits, null,
            ],
            'a code to keep that is none' => [
                static fn(): mixed => new Codes($key())->kept('sign-in', 'ada', Secret::of('x')), Reason::BadCode, null,
            ],
            'a token that lasts less than none' => [
                static fn(): mixed => $signing()->mint(new Mint('invite', -1)), Reason::BadLasts, null,
            ],
            'a key whose halves are two' => [
                static fn(): mixed => $parted()->mint(new Mint('invite', 60)), Reason::Crypto, Failure::Refused,
            ],
            'a token of no random bytes' => [static fn(): mixed => Token::random($dry()), Reason::Unrandom, null],
            'a signed token of none' => [
                static fn(): mixed => $signing()->mint(new Mint('invite', 60), $dry()), Reason::Unrandom, null,
            ],
            'a code of none' => [
                static fn(): mixed => new Codes($key())->mint('sign-in', 'ada', $dry()), Reason::Unrandom, null,
            ],
            'an app\'s secret of none' => [static fn(): mixed => Totp::draw($dry()), Reason::Unrandom, null],
            'an app\'s secret too short' => [
                static fn(): mixed => new Totp(new Secret('short')), Reason::BadSecret, null,
            ],
            'a step below zero' => [static fn(): mixed => Totp::draw()->code(-1), Reason::BadStep, null],
            'a step taken below zero' => [
                static fn(): mixed => Totp::draw()->check(Secret::of('123456'), -1), Reason::BadStep, null,
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testWhatIsRefusedSaysWhy(Closure $call, Reason $reason, ?Failure $failure): void
    {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(TokenError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(
            [$reason, $reason, $reason->value, false, $failure],
            [$refused->reason, $refused->reason(), $refused->kind(), $refused->refused, $refused->failure],
        );
        $drawn = $reason === Reason::Unrandom ? 'no bytes are left to draw' : null;
        self::assertSame($drawn, $refused->getPrevious()?->getMessage());
        $ids = Said::ids($refused->said());
        // That no random bytes were drawn is said in the words every component shares.
        $named = $reason === Reason::Unrandom
            ? array_intersect($ids, ['said.unrandom.because'])
            : array_filter($ids, static fn(string $id): bool => str_ends_with($id, '.' . $reason->value));
        self::assertNotSame([], $named, implode(', ', $ids));
        $code = Problem\Code::declare('TOK-1', 400, 'No token', 'Ask for another.', 'https://acme.example/errors');
        self::assertStringContainsString($refused->getMessage(), (string) $refused->explain($code)->detail());
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function wrong(): array
    {
        return [
            'a leeway below zero' => [
                static fn(): mixed => new Expect('invite', -1),
                ValueError::class,
                'a leeway is a count from 0, not -1',
            ],
            'a randomizer that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Token::random('random'),
                TypeError::class,
                'a Random\Randomizer was expected',
            ],
            ...self::untexted(),
        ];
    }

    /**
     * Each credential a method is handed that is no text, as the crate reads every one.
     *
     * @return array<string, array{Closure(): mixed, class-string<Throwable>, string}>
     */
    private static function untexted(): array
    {
        [$bytes, $key] = [Secret::of("\xFF"), new SharedKey(random_bytes(32))];
        $said = 'a secret in a text is UTF-8';
        $calls = [
            'a token read that is no text' => static fn(): mixed => new Keys()->hmac('a', $key)
                ->read($bytes, new Expect('invite')),
            'a token hashed that is no text' => static fn(): mixed => Hash::of($bytes),
            'a token found that is no text' => static fn(): mixed => Hash::among([], $bytes),
            'a token held that is no text' => static fn(): mixed => Token::random()->hash->holds($bytes),
            'a code kept that is no text' => static fn(): mixed => new Codes($key)->kept('sign-in', 'ada', $bytes),
            'a code typed that is no text' => static function () use ($key, $bytes): mixed {
                $codes = new Codes($key);

                return $codes->holds($codes->mint('sign-in', 'ada')->kept, 'sign-in', 'ada', $bytes);
            },
            'an app\'s code that is no text' => static fn(): mixed => Totp::draw()->check($bytes),
        ];

        return array_map(static fn(Closure $call): array => [$call, ValueError::class, $said], $calls);
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('wrong')]
    public function testWhatIsNoArgumentIsRefused(Closure $call, string $class, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([$class, $said], [$refused::class, $refused->getMessage()]);
    }

    /** An Ed25519 key whose public half is another key's. */
    private static function parted(): PrivateKey
    {
        [$seed, $public] = [random_bytes(32), random_bytes(32)];
        // RFC 8410's OneAsymmetricKey: the version, the algorithm, the seed and the public half.
        $der = "\x30\x51\x02\x01\x01\x30\x05\x06\x03\x2b\x65\x70\x04\x22\x04\x20{$seed}\x81\x21\x00{$public}";

        return PrivateKey::fromPkcs8(new Secret($der));
    }
}
