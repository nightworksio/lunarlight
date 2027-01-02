<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Token;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\Token\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made holding a key, a token or a code, printed every way PHP
 * prints an object and refused by `serialize`.
 */
final class TokenPrintsNothingTest extends TestCase
{
    /** A key of 32 bytes, made up, and what every object below may show nothing of. */
    private const string KEY = 'n0t-a-real-one-4u-n0t-a-real-one';

    /** The key in base32, as an app's setup writes it. */
    private const string BASE32 = 'NYYHILLBFVZGKYLMFVXW4ZJNGR2S23RQOQWWCLLSMVQWYLLPNZSQ';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        Token\Token::class, Token\Minted::class, Token\Signing::class, Token\Hash::class, Token\Claims::class,
        Token\Spend::class, Token\Code::class, Token\KeptCode::class, Token\MintedCode::class,
    ];

    /** The token of every row, minted once, and the code. */
    private static ?Token\Minted $minted = null;

    private static ?Token\MintedCode $code = null;

    /**
     * Every class of token the extension registers, as each other component's `made()` lists its
     * own.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|string>>
     */
    public static function made(): array
    {
        $key = new SharedKey(self::KEY);
        $signing = Token\Signing::hmac('a', $key);
        $minted = self::$minted ??= $signing->mint(new Token\Mint('invite', 60));
        $token = $minted->token()->expose();
        $keys = new Token\Keys()->hmac('a', $key);
        $claims = static fn(): Token\Claims => $keys->read(Secret::of($token), new Token\Expect('invite'));
        $code = self::$code ??= new Token\Codes($key)->digits(10)->mint('sign-in', 'ada');
        $digits = $code->code()->expose();

        return [
            Token\TokenError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Token\Keys()->read(Secret::of($token), new Token\Expect('invite')),
                ),
                $token,
            ],
            Token\Hash::class => [static fn(): object => $minted->hash, $token],
            Token\Token::class => [static fn(): object => $minted->token(), $token],
            Token\Mint::class => [static fn(): object => new Token\Mint('invite', 60), self::KEY],
            Token\Minted::class => [static fn(): object => $minted, $token],
            Token\Signing::class => [static fn(): object => Token\Signing::hmac('a', $key), self::KEY],
            Token\Expect::class => [static fn(): object => new Token\Expect('invite'), self::KEY],
            Token\Claims::class => [$claims, $token, self::KEY],
            Token\Spend::class => [static fn(): object => $claims()->spend, $token],
            Token\Keys::class => [static fn(): object => new Token\Keys()->hmac('a', $key), self::KEY],
            Token\Code::class => [static fn(): object => $code->code(), $digits],
            Token\KeptCode::class => [static fn(): object => $code->kept, $digits, self::KEY],
            Token\MintedCode::class => [static fn(): object => $code, $digits],
            Token\Codes::class => [static fn(): object => new Token\Codes($key), self::KEY],
            Token\Totp::class => [
                static fn(): object => new Token\Totp(new Secret(self::KEY)), self::KEY, self::BASE32,
            ],
        ];
    }

    /** @param Closure(): object $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A token or a code written into a text by mistake fails there, and is never a text of its own. */
    public function testATokenAndACodeHaveNoString(): void
    {
        foreach ([Token\Token::class, Token\Code::class, Token\Totp::class, Token\Minted::class] as $class) {
            self::assertFalse(method_exists($class, '__toString'), $class);
        }
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }
}
