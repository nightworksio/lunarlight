<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\State;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\Verifier;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing that holds a credential shows it, by any route PHP has for showing an object, and none
 * is serialised or made from a serialised text.
 */
final class ShownTest extends TestCase
{
    private const string KEY = 'specimen-value-1234';

    /** @return iterable<string, array{object, array<string, mixed>}> */
    public static function holders(): iterable
    {
        $token = Token::read(new Response(200, [], '{"access_token":"' . self::KEY . '","token_type":"Bearer",'
            . '"expires_in":600,"refresh_token":"' . self::KEY . '","id_token":"' . self::KEY . '","scope":"a b",'
            . '"issued_token_type":"urn:x"}'));
        $held = new Held();
        $held->keep($token, new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00Z')));
        yield 'a client' => [
            Client::basic('app', Secret::named('CLIENT_SECRET', self::KEY)),
            ['id' => 'app', 'proof' => 'basic', 'secret' => '[REDACTED:CLIENT_SECRET]'],
        ];
        yield 'a public client' => [Client::public('app'), ['id' => 'app', 'proof' => 'nothing', 'secret' => null]];
        yield 'a state' => [State::of(Secret::of(self::KEY)), ['secret' => '[REDACTED]']];
        yield 'a verifier' => [
            Verifier::of(Secret::named('VERIFIER', str_repeat(self::KEY, 3))),
            ['secret' => '[REDACTED:VERIFIER]'],
        ];
        yield 'a token' => [$token, [
            'accessToken' => '[REDACTED:access_token]',
            'tokenType' => 'Bearer',
            'expiresIn' => 600,
            'refreshToken' => '[REDACTED:refresh_token]',
            'idToken' => '[REDACTED:id_token]',
            'scope' => 'a b',
            'issuedTokenType' => 'urn:x',
        ]];
        yield 'a token with nothing beside it' => [
            Token::read(new Response(200, [], '{"access_token":"' . self::KEY . '"}')),
            [
                'accessToken' => '[REDACTED:access_token]',
                'tokenType' => null,
                'expiresIn' => null,
                'refreshToken' => null,
                'idToken' => null,
                'scope' => null,
                'issuedTokenType' => null,
            ],
        ];
        yield 'a held token' => [$held, ['margin' => 300, 'longest' => 3600, 'token' => $token->accessToken]];
    }

    /** @param array<string, mixed> $shown */
    #[DataProvider('holders')]
    public function testNoDumpShowsACredential(object $holder, array $shown): void
    {
        self::assertTrue(method_exists($holder, '__debugInfo'));
        self::assertEquals($shown, $holder->__debugInfo());
        ob_start();
        var_dump($holder);
        $dumped = (string) ob_get_clean();
        $dumped .= print_r($holder, true) . var_export($holder, true) . var_export((array) $holder, true)
            . json_encode($holder);
        self::assertStringNotContainsString(self::KEY, $dumped);
    }

    /** @param array<string, mixed> $shown */
    #[DataProvider('holders')]
    public function testNothingThatHoldsOneIsSerialised(object $holder, array $shown): void
    {
        self::assertNotSame([], $shown);
        $this->expectException(LogicException::class);
        $this->expectExceptionMessageMatches('/^an? [a-z ]+ is not serialised: /');
        serialize($holder);
    }

    /** @return iterable<string, array{class-string}> */
    public static function classes(): iterable
    {
        foreach ([Client::class, State::class, Verifier::class, Token::class, Held::class] as $class) {
            yield $class => [$class];
        }
    }

    #[DataProvider('classes')]
    public function testNothingThatHoldsOneIsMadeFromASerialisedText(string $class): void
    {
        $this->expectException(LogicException::class);
        $this->expectExceptionMessageMatches('/^an? [a-z ]+ is not unserialised: make it with /');
        unserialize('O:' . \strlen($class) . ':"' . $class . '":0:{}');
    }
}
