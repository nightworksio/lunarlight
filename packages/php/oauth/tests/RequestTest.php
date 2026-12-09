<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Closure;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Exchange;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\Internal\Address;
use Lunarlight\OAuth\Internal\Form;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\TokenType;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class RequestTest extends TestCase
{
    private const string ENDPOINT = 'https://login.example/token';

    /** The kind of the failure `made` throws, or null where it throws none. */
    private static function kind(Closure $made): ?string
    {
        try {
            $made();
        } catch (Failure $failed) {
            return $failed->kind;
        }

        return null;
    }

    /** @return iterable<string, array{string}> */
    public static function secure(): iterable
    {
        foreach ([
            'https://login.example/token', 'https://login.example:443/token?a=b', 'https://login.example',
            'https://[2001:db8::1]:8443/token', 'http://localhost:8080/token', 'http://LOCALHOST/token',
            'http://127.0.0.1/token', 'http://[::1]/token', 'https://[::1]',
        ] as $url) {
            yield $url => [$url];
        }
    }

    #[DataProvider('secure')]
    public function testAnAddressIsHttpsOrHttpToThisMachine(string $url): void
    {
        self::assertSame($url, Address::secure($url, false, false));
    }

    /** @return iterable<string, array{string}> */
    public static function insecure(): iterable
    {
        foreach ([
            'ftp://login.example/token', 'HTTPS://login.example/token', 'https://login.example/to ken',
            'https://login.example/token#part', 'https://user@login.example/token', 'https:///token',
            'https://:443/token', 'https://login.example:port/token', 'https://login.example:/token',
            'https://[::1/token', 'https://[::1]x/token', 'https://[]/token', "https://login.example/\u{e9}",
        ] as $url) {
            yield $url => [$url];
        }
    }

    #[DataProvider('insecure')]
    public function testAnAddressIsRefusedWhereACredentialWouldGoElsewhere(string $url): void
    {
        self::assertSame('bad_url', self::kind(static fn() => Address::secure($url, false, true)));
    }

    public function testAnIssuerHasNoQueryAndPlainHttpGoesElsewhereOnlyWhereAllowed(): void
    {
        self::assertSame(
            'bad_url',
            self::kind(static fn() => Address::secure('https://login.example/?a', true, false)),
        );
        self::assertSame(
            'bad_url',
            self::kind(static fn() => Address::secure('http://login.example/token', false, false)),
        );
        self::assertSame('http://login.example/token', Address::secure('http://login.example/token', false, true));
    }

    public function testAQueryIsAddedAfterItsOwn(): void
    {
        self::assertSame('https://a.example/x?b=c', Address::withQuery('https://a.example/x', 'b=c'));
        self::assertSame('https://a.example/x?b=c', Address::withQuery('https://a.example/x?', 'b=c'));
        self::assertSame('https://a.example/x?a=1&b=c', Address::withQuery('https://a.example/x?a=1', 'b=c'));
    }

    public function testAFormIsWrittenAsTheUrlStandardWritesIt(): void
    {
        $form = new Form();
        $form->add("a Z0*-._~+/\u{e9}", "\n");
        self::assertSame("a+Z0*-._%7E%2B%2F%C3%A9=%0A", $form->written());
    }

    public function testAFormNamesEachParameterOnceAndNoneEmpty(): void
    {
        $form = new Form();
        $form->add('a', '1');
        $form->add('b', Secret::of('2'));
        self::assertSame('a=1&b=2', $form->written());
        self::assertSame('bad_setting', self::kind(static fn() => $form->add('a', '3')));
        self::assertSame('bad_setting', self::kind(static fn() => $form->add('', '3')));
        self::assertSame('bad_setting', self::kind(static fn() => $form->add('c', Secret::of(''))));
        self::assertSame('bad_setting', self::kind(static fn() => $form->again('a', '')));
        $form->again('a', '3');
        self::assertSame('a=1&b=2&a=3', $form->written());
        $other = new Form();
        $other->add('b', '3');
        self::assertSame('bad_setting', self::kind(static fn() => $form->then($other)));
        $other = new Form();
        $other->add('c', '3');
        $form->then($other);
        self::assertSame('a=1&b=2&a=3&c=3', $form->written());
    }

    public function testAClientProvesItselfAsItWasMadeTo(): void
    {
        $secret = Secret::of('s');
        self::assertSame('client_id=app', Client::public('app')->form()->written());
        self::assertSame('', Client::unnamed()->form()->written());
        self::assertNull(Client::unnamed()->authorization());
        self::assertNull(Client::post('app', $secret)->authorization());
        self::assertSame('client_id=app&client_secret=s', Client::post('app', $secret)->form()->written());
        self::assertSame('', Client::basic('app', $secret)->form()->written());
        self::assertSame(
            'Basic ' . base64_encode('a%3Ap+p:s+%C3%A9'),
            Client::basic('a:p p', Secret::of("s \u{e9}"))->authorization()?->expose(),
        );
        self::assertStringNotContainsString(
            base64_encode('app:s'),
            (string) Client::basic('app', $secret)->authorization(),
        );
        self::assertSame(
            'client_assertion_type=' . urlencode(Client::CLIENT_ASSERTION_TYPE) . '&client_assertion=jwt',
            Client::assertion(null, Secret::of('jwt'))->form()->written(),
        );
        self::assertStringStartsWith('client_id=app&', Client::assertion('app', Secret::of('jwt'))->form()->written());
        self::assertSame('bad_setting', self::kind(static fn() => Client::basic('', $secret)->authorization()));
        self::assertSame(
            'bad_setting',
            self::kind(static fn() => Client::basic('app', Secret::of(''))->authorization()),
        );
    }

    public function testAGrantIsAPostOfItsFormItsCredentialsHidden(): void
    {
        $request = Grant::refresh(Secret::of('r1'))
            ->scope('a b')
            ->resource('https://one.example')
            ->resource('https://two.example')
            ->audience('api')
            ->requestedTokenType(TokenType::ACCESS_TOKEN)
            ->with('x', 'y')
            ->withSecret('z', Secret::of('hidden'))
            ->request(self::ENDPOINT, Client::basic('app', Secret::of('s')));
        self::assertSame(
            ['POST', self::ENDPOINT, Token::MOST_ANSWER_BYTES],
            [$request->method, $request->url->expose(), $request->mostBytes],
        );
        self::assertSame(['Content-Type', 'Accept', 'Authorization'], array_column($request->headers, 0));
        self::assertSame(
            'grant_type=refresh_token&refresh_token=r1&scope=a+b&resource=https%3A%2F%2Fone.example'
            . '&resource=https%3A%2F%2Ftwo.example&audience=api'
            . '&requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token&x=y&z=hidden',
            $request->exposedBody(),
        );
        self::assertStringNotContainsString('hidden', print_r($request, true));
        self::assertStringNotContainsString('r1', var_export($request, true));
    }

    public function testAGrantOfEachType(): void
    {
        $body = static fn(Grant $grant): ?string => $grant->request(self::ENDPOINT, Client::unnamed())->exposedBody();
        self::assertSame('grant_type=client_credentials', $body(Grant::clientCredentials()));
        self::assertSame(
            'grant_type=' . urlencode(Grant::JWT_BEARER) . '&assertion=j',
            $body(Grant::jwtBearer(Secret::of('j'))),
        );
        self::assertSame('grant_type=authorization_code&code=c', $body(Grant::authorizationCode(Secret::of('c'))));
        self::assertSame('grant_type=device', $body(Grant::extension('device')));
        $exchange = new Exchange(Secret::of('sub'), TokenType::JWT)->actor(Secret::of('act'), TokenType::ID_TOKEN);
        self::assertSame(
            'grant_type=' . urlencode(Grant::TOKEN_EXCHANGE) . '&subject_token=sub&subject_token_type='
            . urlencode(TokenType::JWT) . '&actor_token=act&actor_token_type=' . urlencode(TokenType::ID_TOKEN),
            $body(Grant::tokenExchange($exchange)),
        );
    }

    public function testAGrantAnswersTheFirstThingWrongWithItWhenItIsWritten(): void
    {
        $unnamed = Client::unnamed();
        $write = static fn(Grant $grant, ?Client $client = null): ?string => self::kind(
            static fn() => $grant->request(self::ENDPOINT, $client ?? $unnamed),
        );
        self::assertSame('bad_setting', $write(Grant::refresh(Secret::of(''))->scope('')));
        self::assertSame('bad_setting', $write(Grant::clientCredentials()->scope('a')->scope('b')));
        self::assertSame('bad_setting', $write(Grant::clientCredentials()->with('grant_type', 'x')));
        self::assertSame('bad_setting', $write(Grant::clientCredentials(), Client::basic('', Secret::of('s'))));
        self::assertSame(
            'bad_setting',
            $write(Grant::clientCredentials()->with('client_id', 'x'), Client::public('a')),
        );
        $empty = new Exchange(Secret::of(''), TokenType::JWT);
        self::assertSame('bad_setting', self::kind(static fn() => $empty->form()));
        self::assertSame(
            'bad_setting',
            self::kind(static fn() => $empty->actor(Secret::of('a'), TokenType::JWT)->form()),
        );
        self::assertSame('bad_setting', $write(Grant::tokenExchange($empty)));
        self::assertSame(
            'bad_setting',
            $write(Grant::tokenExchange(new Exchange(Secret::of('s'), TokenType::JWT))->with('subject_token', 'x')),
        );
    }

    public function testAGrantIsNotChangedByWhatIsMadeOfIt(): void
    {
        $grant = Grant::clientCredentials();
        $grant->scope('a');
        $exchange = new Exchange(Secret::of('s'), TokenType::JWT);
        $exchange->actor(Secret::of('a'), TokenType::JWT);
        self::assertSame(
            'grant_type=client_credentials',
            $grant->request(self::ENDPOINT, Client::unnamed())->exposedBody(),
        );
        self::assertStringNotContainsString('actor', $exchange->form()->written());
    }

    public function testAGrantGoesOverPlainHttpElsewhereOnlyWhereAllowed(): void
    {
        $plain = 'http://login.example/token';
        self::assertSame(
            'bad_url',
            self::kind(static fn() => Grant::clientCredentials()->request($plain, Client::unnamed())),
        );
        self::assertSame(
            $plain,
            Grant::clientCredentials()->allowingHttp()->request($plain, Client::unnamed())->url->expose(),
        );
        self::assertNull(
            self::kind(
                static fn() => Grant::clientCredentials()->request('http://localhost:1/token', Client::unnamed()),
            ),
        );
    }
}
