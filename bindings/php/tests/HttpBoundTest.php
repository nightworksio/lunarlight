<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Http\Authorization;
use Lunarlight\Http\Base;
use Lunarlight\Http\Credential;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Carried;
use Lunarlight\Secret\MisdirectedKind;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use TypeError;

/**
 * A `Request` of `Lunarlight\Http\` held to the hosts its secrets are bound to, for what the
 * vectors do not ask: each place a secret is written in, what a sealed body keeps and what a plain
 * one lets go of, the error a request that would take a secret elsewhere is refused with, and
 * that nothing shows the value.
 */
final class HttpBoundTest extends TestCase
{
    private const string VALUE = 'specimen-' . 'value-1234';

    /** @return array<string, array{Closure(string): Request}> a request to a URL, by where it holds the key */
    public static function places(): array
    {
        return [
            'its URL' => [
                static fn(string $url): Request => new Request(
                    Method::Get,
                    SecretText::of("{$url}?key=")->andSecret(self::key()),
                ),
            ],
            'a header' => [
                static fn(string $url): Request => new Request(Method::Get, $url)->header('X-Api-Key', self::key()),
            ],
            'a header written from a text' => [
                static fn(string $url): Request => new Request(Method::Get, $url)
                    ->replacing('X-Api-Key', SecretText::of('key ')->andSecret(self::key())),
            ],
            'a bearer token' => [
                static fn(string $url): Request => new Request(Method::Get, $url)->bearer(Credential::of(self::key())),
            ],
            'basic credentials' => [
                static fn(string $url): Request => new Request(Method::Get, $url)
                    ->header('Authorization', self::present(Authorization::basicHeader('user', self::key()))),
            ],
            'a body that is the secret' => [
                static fn(string $url): Request => new Request(Method::Post, $url)->body(self::key()),
            ],
            'a sealed body' => [
                static fn(string $url): Request => new Request(Method::Post, $url)
                    ->sealedFrom(SecretText::of('key=')->andSecret(self::key())),
            ],
        ];
    }

    /** @param Closure(string): Request $request */
    #[DataProvider('places')]
    public function testASecretHoldsItsRequestToItsHostsWhereverItIsWritten(Closure $request): void
    {
        $sent = $request('https://API.example./v1');
        self::assertNull($sent->misdirected());
        self::assertNull($sent->unsendable());
        self::assertNull($sent->misdirectedTo('https://api.example/elsewhere'));

        $elsewhere = $request('https://evil.example/v1')->misdirected();
        self::assertSame(MisdirectedKind::Unlisted, $elsewhere?->reason);
        self::assertSame('API_KEY', $elsewhere->secret);
        self::assertSame('evil.example', $elsewhere->host);

        $plain = $request('http://api.example/v1')->misdirected();
        self::assertSame(MisdirectedKind::Plain, $plain?->reason);
        self::assertSame('api.example', $plain->host);

        $hostless = $request('ftp://api.example/v1')->misdirected();
        self::assertSame(MisdirectedKind::Hostless, $hostless?->reason);
        self::assertNull($hostless->host);

        $led = $sent->misdirectedTo(SecretText::of('https://cdn.example/v1'));
        self::assertSame('unlisted', $led?->kind());
        self::assertSame('cdn.example', $led->host);
        self::assertSame('cdn.example', $sent->misdirectedTo(new Secret('https://cdn.example/v1'))?->host);
        self::assertSame('plain', $sent->misdirectedTo('http://api.example/v1')?->kind());
    }

    /** @param Closure(string): Request $request */
    #[DataProvider('places')]
    public function testARequestThatWouldTakeASecretElsewhereIsRefusedAndNothingShowsTheValue(Closure $request): void
    {
        $elsewhere = $request('https://evil.example/v1');
        $refused = $elsewhere->unsendable();
        self::assertNotNull($refused);
        self::assertSame(UnansweredKind::Refused, $refused->unanswered);
        self::assertSame('refused', $refused->kind());
        self::assertSame(
            'a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY',
            $refused->reason,
        );
        self::assertSame((string) $elsewhere->misdirected(), (string) $refused->misdirected());
        self::assertSame('evil.example', $refused->misdirected()?->host);
        self::assertSame('API_KEY', $refused->after(3)->misdirected()?->secret);
        self::assertSame(3, $refused->after(3)->attempts);
        $shown = $elsewhere->shown() . $elsewhere->shown(true);
        foreach ([$elsewhere, $refused, self::present($refused->misdirected())] as $held) {
            $shown .= implode('', Printing::printed($held));
        }
        self::assertStringNotContainsString(self::VALUE, $shown);
        self::assertStringNotContainsString(base64_encode('user:' . self::VALUE), $shown);
    }

    public function testASealedBodyKeepsTheNameAndTheHostsOfEachBoundSecretInIt(): void
    {
        $other = Secret::named('OTHER_KEY', 'other-' . 'specimen')->onlyTo(['cdn.example']);
        $body = SecretText::of('key=')->andSecret(self::key())->and('&free=')->andSecret(Secret::of('free'))
            ->and('&other=')->andSecret($other);
        $request = new Request(Method::Post, 'https://api.example/v1')->sealedFrom($body);
        self::assertTrue($request->sealed);
        self::assertSame('key=' . self::VALUE . '&free=free&other=other-specimen', $request->payload()->expose());
        self::assertSame(
            ['API_KEY', 'OTHER_KEY'],
            array_map(static fn(Carried $one): ?string => $one->name, $request->carries()),
        );
        self::assertSame(['cdn.example'], $request->carries()[1]->bound()->hosts);
        self::assertSame('OTHER_KEY', $request->misdirected()?->secret);
        self::assertSame('API_KEY', $request->misdirectedTo('https://cdn.example/v1')?->secret);
        self::assertSame([], new Request(Method::Post, 'https://api.example/v1')->carries());
        self::assertSame([], $request->sealedFrom(SecretText::of('plain'))->carries());
        self::assertTrue($request->sealedFrom(SecretText::of('plain'))->sealed);
    }

    public function testABodyThatIsNoBoundSecretLetsGoOfWhatASealedOneKept(): void
    {
        $sealed = new Request(Method::Post, 'https://evil.example/v1')
            ->sealedFrom(SecretText::of('key=')->andSecret(self::key()));
        self::assertNotNull($sealed->misdirected());
        $bodies = [$sealed->body('plain'), $sealed->body(Secret::named('API_KEY', self::VALUE)), $sealed->json('{}')];
        foreach ($bodies as $request) {
            self::assertSame([], $request->carries());
            self::assertNull($request->misdirected());
            self::assertNull($request->unsendable());
        }
        self::assertCount(1, $sealed->header('Accept', 'text/plain')->atMost(8)->carries());
        self::assertSame('API_KEY', $sealed->body('plain')->body(self::key())->carries()[0]->name);
    }

    public function testADumpShowsTheNameAndTheHostsOfWhatTheBodyCarriesAndNeverAValue(): void
    {
        $plain = Secret::named('PLAIN_KEY', self::VALUE)->boundTo(Bound::of(['[2000::7]', 'cdn.example'])->overPlain());
        $body = SecretText::of('a=')->andSecret(self::key())->and('&b=')->andSecret(Secret::of(self::VALUE)->onlyTo([]))
            ->and('&c=')->andSecret($plain);
        $request = new Request(Method::Post, 'https://api.example/v1')->sealedFrom($body);
        self::assertSame(
            [
                ['name' => 'API_KEY', 'hosts' => ['api.example'], 'plain' => false],
                ['name' => null, 'hosts' => [], 'plain' => false],
                ['name' => 'PLAIN_KEY', 'hosts' => ['cdn.example', '[2000::7]'], 'plain' => true],
            ],
            $request->__debugInfo()['carries'] ?? null,
        );
        self::assertSame(
            [['name' => 'API_KEY', 'hosts' => ['api.example'], 'plain' => false]],
            new Request(Method::Post, 'https://api.example/v1')->body(self::key())->__debugInfo()['carries'] ?? null,
        );
        self::assertStringNotContainsString(self::VALUE, print_r($request, true));
        foreach ([$request->body('plain'), new Request(Method::Get, SecretText::of(self::key()))] as $none) {
            self::assertArrayNotHasKey('carries', $none->__debugInfo());
            self::assertSame(['method', 'url', 'headers', 'body'], array_keys($none->__debugInfo()));
        }
    }

    public function testAUrlWrittenFromABoundSecretIsShownByItsOriginAndStaysBound(): void
    {
        $hook = Secret::named('HOOK_URL', 'https://hooks.example/T/s3cr3t')->onlyTo(['hooks.example']);
        $shown = Base::ledFrom($hook, $hook->expose());
        self::assertSame('https://hooks.example[REDACTED:a URL the service led to]', $shown->redacted());
        self::assertSame($hook->expose(), $shown->expose());
        self::assertSame(['hooks.example'], $shown->bound()?->hosts);
        self::assertSame('[REDACTED:HOOK]', Base::ledFrom($hook, 'no origin', 'HOOK')->redacted());
        self::assertSame(['hooks.example'], Base::ledFrom($hook, 'no origin', 'HOOK')->bound()?->hosts);
        $request = new Request(Method::Post, Base::ledFrom($hook, 'https://evil.example/T/s3cr3t'));
        self::assertSame('evil.example', $request->misdirected()?->host);
        self::assertNull(new Request(Method::Post, $shown)->misdirected());
        $free = Secret::named('HOOK_URL', "\xFF");
        self::assertNull(Base::ledFrom($free, 'https://hooks.example/T/s3cr3t')->bound());
        self::assertSame(
            Base::led('https://hooks.example/T/s3cr3t')->redacted(),
            Base::ledFrom($free, 'https://hooks.example/T/s3cr3t')->redacted(),
        );
    }

    public function testASecretBoundToNoHostsGoesAnywhere(): void
    {
        $free = Secret::named('API_KEY', self::VALUE);
        $request = new Request(Method::Get, 'http://evil.example/')
            ->header('X-Api-Key', $free)
            ->sealedFrom(SecretText::of($free));
        self::assertNull($request->misdirected());
        self::assertNull($request->misdirectedTo('ftp://nowhere/'));
        self::assertNull($request->unsendable());
        self::assertSame([], $request->carries());
    }

    public function testAHeaderThatCannotBeWrittenIsRefusedBeforeAMisdirectedSecret(): void
    {
        $request = new Request(Method::Get, 'https://evil.example/v1')
            ->header('X-Api-Key', self::key())
            ->header('X Test', 'a');
        self::assertNotNull($request->misdirected());
        $refused = $request->unsendable();
        self::assertSame(UnansweredKind::Unsendable, $refused?->unanswered);
        self::assertNull($refused->misdirected());
    }

    public function testAnErrorOfAnotherFailureHoldsNoRefusal(): void
    {
        $broken = HttpError::of(UnansweredKind::Refused, 'https://evil.example/', 'a policy refused the host');
        self::assertNull($broken->misdirected());
        self::assertNull($broken->after(2)->misdirected());
    }

    public function testAUrlToBeLedToIsATextOrASecret(): void
    {
        $request = new Request(Method::Get, 'https://api.example/')->header('X-Api-Key', self::key());
        try {
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            $request->misdirectedTo(7);
            self::fail('nothing was refused');
        } catch (TypeError $refused) {
            self::assertStringNotContainsString(self::VALUE, $refused->getMessage());
        }
    }

    /** A key of the value {@see self::VALUE}, bound to one host. */
    private static function key(): Secret
    {
        return Secret::named('API_KEY', self::VALUE)->onlyTo(['api.example']);
    }

    /**
     * `object`, which a test makes sure is there.
     *
     * @template T of object
     *
     * @param ?T $object
     *
     * @return T
     */
    private static function present(?object $object): object
    {
        self::assertNotNull($object);

        return $object;
    }
}
