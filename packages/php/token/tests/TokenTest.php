<?php

declare(strict_types=1);

namespace Lunarlight\Token\Tests;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Token\Expect;
use Lunarlight\Token\Hash;
use Lunarlight\Token\Keys;
use Lunarlight\Token\Kind;
use Lunarlight\Token\Mint;
use Lunarlight\Token\Signing;
use Lunarlight\Token\Token;
use Lunarlight\Token\TokenError;
use PHPUnit\Framework\TestCase;
use Random\Engine;
use Random\Randomizer;

/** What the vectors cannot hold: that nothing prints a token or a key, and how a refusal explains itself. */
final class TokenTest extends TestCase
{
    /** The Ed25519 key of RFC 8037's appendix A.1, which is no credential. */
    private const string ED25519 = '{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A",'
        . '"x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}';

    /** The second the tests mint at: 2027-01-15T08:00:00Z. */
    private const int NOW = 1_800_000_000;

    private static function key(): SharedKey
    {
        return SharedKey::of(Secret::named('TOKEN_KEY', str_repeat("\x07", 32)));
    }

    private static function clock(int $second = self::NOW): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable("@{$second}"));
    }

    private static function invite(): Token
    {
        return Signing::hmac('k1', self::key())
            ->mint(self::clock(), new Mint('invite', 86_400), Bytes::of(str_repeat("\x00", 16)))
            ->token;
    }

    public function testATokenNeverPrints(): void
    {
        $token = self::invite();
        $written = $token->expose();

        self::assertStringStartsWith('llt1.k1.invite.1800000000.1800086400.', $written);
        self::assertStringNotContainsString($written, (string) $token);
        self::assertStringNotContainsString($written, json_encode($token, JSON_THROW_ON_ERROR));
        self::assertStringNotContainsString($written, print_r($token, true));
        self::assertStringNotContainsString($written, var_export($token, true));
        self::assertSame((string) Hash::of($written), (string) $token->hash());
    }

    public function testARandomTokenIsDrawnFromTheHostWhereNoSourceIsGiven(): void
    {
        $one = Token::random()->expose();

        self::assertMatchesRegularExpression('/^[A-Za-z0-9_-]{43}$/D', $one);
        self::assertNotSame($one, Token::random()->expose());
    }

    public function testNoKeyPrints(): void
    {
        $signing = Signing::hmac('k1', self::key());
        $public = Jwk::read(self::ED25519)->public() ?? self::fail();
        $keys = Keys::none()->hmac('k1', self::key())->ed25519('e1', $public);

        self::assertSame('k1', $signing->id());
        self::assertSame(['id' => 'k1', 'algorithm' => 'HmacSha256'], $signing->__debugInfo());
        self::assertSame(['k1' => 'HmacSha256', 'e1' => 'Ed25519'], $keys->__debugInfo());
        self::assertSame(['k1', 'e1'], $keys->ids());
        self::assertCount(2, $keys);
        self::assertCount(0, Keys::none());
        self::assertStringNotContainsString("\x07\x07", print_r([$signing, $keys], true));
    }

    public function testAnEd25519KeySignsWhatItsPublicHalfReads(): void
    {
        $jwk = Jwk::read(self::ED25519);
        $signing = Signing::ed25519('e1', $jwk->private() ?? self::fail());
        $minted = $signing->mint(self::clock(), new Mint('invite', 60), Bytes::of(str_repeat("\x01", 16)));
        $keys = Keys::none()->ed25519('e1', $jwk->public() ?? self::fail());
        $claims = $keys->read(self::clock(), $minted->token->expose(), new Expect('invite'));

        self::assertSame(['id' => 'e1', 'algorithm' => 'Ed25519'], $signing->__debugInfo());
        self::assertTrue($claims->hash()->equals($minted->hash));
        self::assertSame('e1', $claims->keyId);
    }

    public function testALeewayIsFromNoneTo400Days(): void
    {
        $token = self::invite()->expose();
        $keys = Keys::none()->hmac('k1', self::key());
        $late = self::NOW + 86_400;

        self::assertSame(-1, new Expect('invite')->leeway(-1)->leeway);
        $none = new Expect('invite')->leeway(-60);
        $this->refused(Kind::Expired, static fn() => $keys->read(self::clock($late), $token, $none));
        $last = $keys->read(self::clock($late - 1), $token, $none)->spend->until;
        self::assertSame($late, $last->getTimestamp(), 'less than none is none');
        $until = $keys->read(self::clock($late), $token, new Expect('invite')->leeway(PHP_INT_MAX))->spend->until;
        self::assertSame(self::NOW + 86_400 + 34_560_000, $until->getTimestamp());
    }

    public function testASubjectIsUtf8(): void
    {
        $signing = Signing::hmac('k1', self::key());

        $notUtf8 = new Mint('invite', 60, "\xff");
        $this->refused(Kind::BadSubject, static fn() => $signing->mint(self::clock(), $notUtf8, Bytes::of('')));
        $mint = new Mint('invite', 60)->subject('é');
        $minted = $signing->mint(self::clock(), $mint, Bytes::of(str_repeat("\x02", 16)));
        $keys = Keys::none()->hmac('k1', self::key());
        $claims = $keys->read(self::clock(), $minted->token->expose(), new Expect('invite'));
        self::assertSame('é', $claims->subject);
    }

    public function testAKeptHashIsFoundAmongOthers(): void
    {
        $token = self::invite()->expose();
        $other = Hash::of('another');
        $kept = Hash::of($token);

        self::assertSame($kept, Hash::among([$other, $kept, Hash::of($token)], $token));
        self::assertNull(Hash::among([$other], $token));
        self::assertSame(substr((string) $kept, 7), $kept->hex());
        self::assertFalse($kept->holds('another'));
    }

    public function testATokenUsedOnceIsRefusedTheSecondTime(): void
    {
        $token = self::invite()->expose();
        $claims = Keys::none()->hmac('k1', self::key())->read(self::clock(), $token, new Expect('invite'));

        self::assertSame($claims, $claims->once(true));
        $this->refused(Kind::AlreadyUsed, static fn() => $claims->once(false));
    }

    public function testEachKindExplainsItself(): void
    {
        $code = Code::declare('https://acme.example/errors', 'ACME-4', 403, 'Token', 'Ask for a new link.');
        foreach (Kind::cases() as $kind) {
            $problem = new TokenError($kind)->explain($code);
            self::assertSame($kind->says(), $problem->detail, $kind->value);
            self::assertSame($kind->refused(), str_starts_with($problem->means, 'Whoever presented it'), $kind->value);
        }

        $what = static fn(Kind $kind): string => new TokenError($kind)->explain($code)->what;
        // A forged token is not told apart by which part of it was wrong.
        self::assertSame($what(Kind::Malformed), $what(Kind::BadSignature));
        self::assertSame($what(Kind::UnknownKey), $what(Kind::UnknownVersion));
        self::assertNotSame($what(Kind::Expired), $what(Kind::AlreadyUsed));
        $todo = static fn(Kind $kind): string => new TokenError($kind)->explain($code)->todo;
        self::assertSame(
            'Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes '
                . 'or more, or an Ed25519 key.',
            $todo(Kind::BadKeyId),
        );
        self::assertSame(
            'Name the purpose by 1 to 64 letters, digits, `-` and `_`, let it last from a second to 400 days, and '
                . 'keep a subject from 1 to 128 bytes.',
            $todo(Kind::BadPurpose),
        );
        $unrandom = new TokenError(Kind::Unrandom, 'none left');
        self::assertSame('no random bytes could be drawn: none left', $unrandom->getMessage());
        self::assertSame('unrandom', new TokenError(Kind::Unrandom)->kind());
        self::assertSame(Kind::Unrandom, new TokenError(Kind::Unrandom)->reason());
    }

    public function testASourceThatBreaksIsUnrandomToo(): void
    {
        // An engine that gives no bytes is one PHP's Randomizer calls broken.
        $broken = new Randomizer(new class implements Engine {
            public function generate(): string
            {
                return '';
            }
        });
        $this->refused(Kind::Unrandom, static fn() => Token::random($broken));
    }

    /** @param callable(): mixed $act */
    private function refused(Kind $kind, callable $act): void
    {
        try {
            $act();
            self::fail("{$kind->value} was not refused");
        } catch (TokenError $error) {
            self::assertSame($kind, $error->reason);
        }
    }
}
