<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Range;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Each;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Http\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made holding a credential wherever it can hold one, printed
 * every way PHP prints an object and refused by `serialize`. A header's value, an `Authorization`,
 * a credential, a cookie, a jar, a form, a form in parts, a link's target and a URL with a login
 * show their redaction or their names alone; a host name, a media type and a range are no secret,
 * and show what they are. The credentials here are made up, and spelled in two halves so that no
 * scanner reads them as real ones.
 */
final class HttpPrintsNothingTest extends TestCase
{
    private const string SECRET = 'sk_live_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** {@see self::SHOWN} as Basic writes a password after `token:`, in base64. */
    private const string BASIC = 'dG9rZW46bjB0LWEtcmVhbC1vbmUtNHU=';

    /**
     * Every class of http the extension registers objects of, as each other component's `made()`
     * lists its own.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            // Headers hold each value as a secret, and a dump shows the names and the redactions.
            Http\Headers::class => [
                static fn(): object => new Http\Headers([['Authorization', 'Bearer ' . self::SECRET]]),
                self::SHOWN,
            ],
            Http\HeaderError::class => [
                static fn(): object => Http\Headers::unwritable('X-Token', self::SECRET . "\n") ?? self::none(),
                self::SHOWN,
            ],
            Http\ShownHeaders::class => [
                static fn(): object => Http\ShownHeaders::none()->with('X-Served-By'),
                self::SHOWN,
            ],
            Http\ShownHeadersError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Http\ShownHeaders()->with(self::SECRET . ' '),
                ),
                self::SHOWN,
            ],
            // A host name, a date and a media type are no secret.
            Http\HostName::class => [static fn(): object => Http\HostName::of('api.example'), self::SHOWN],
            Http\HostNameError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Http\HostName::of(self::SECRET . ' ')),
                self::SHOWN,
            ],
            Http\HttpDate::class => [null, self::SHOWN],
            // An `Authorization` and a credential hold a credential, and show its scheme alone.
            Http\Authorization::class => [
                static fn(): object => Http\Authorization::parse('Bearer ' . self::SECRET) ?? self::none(),
                self::SHOWN,
            ],
            Http\Credential::class => [
                static fn(): object => Http\Credential::of(new Secret(self::SECRET, 'API_TOKEN')),
                self::SHOWN,
            ],
            Http\CredentialError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Credential::of(new Secret(self::SECRET . "\x7f")),
                ),
                self::SHOWN,
            ],
            Http\Percent::class => [null, self::SHOWN],
            Http\PercentError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Percent::decodeText(self::SECRET . '%FF'),
                ),
                self::SHOWN,
            ],
            Http\ContentCoding::class => [null, self::SHOWN],
            Http\MediaType::class => [
                static fn(): object => Http\MediaType::parse('text/plain') ?? self::none(),
                self::SHOWN,
            ],
            // A structured field may carry a token, and a dump of a value shows its kind alone.
            Http\Structured::class => [null, self::SHOWN],
            Http\Item::class => [
                static fn(): object => Http\Structured::item('"' . self::SECRET . '";a=1'),
                self::SHOWN,
            ],
            Http\InnerList::class => [
                static fn(): object => Http\Structured::list('("' . self::SECRET . '");a=1')[0] ?? self::none(),
                self::SHOWN,
            ],
            Http\Bare::class => [
                static fn(): object => Http\Structured::item('"' . self::SECRET . '"')->bare,
                self::SHOWN,
            ],
            Http\StructuredError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Structured::item(self::SECRET . '"'),
                ),
                self::SHOWN,
            ],
            // A link's target may carry a token in its query, and shows its relations alone.
            Http\Link::class => [
                static fn(): object => Http\Link::parse('<https://api.example/?t=' . self::SECRET . '>; rel=next')[0]
                    ?? self::none(),
                self::SHOWN,
            ],
            Http\WrittenLink::class => [
                static fn(): object => Http\Link::parseAsWritten('</?t=' . self::SECRET . '>; rel=next')[0]
                    ?? self::none(),
                self::SHOWN,
            ],
            Http\LinkError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Http\Link::parse('<' . self::SECRET)),
                self::SHOWN,
            ],
            Http\Reference::class => [null, self::SHOWN],
            // A target's path and its query may carry a token, and so may an endpoint's query; a URL
            // with a login is refused, and never named in the
            // refusal.
            Http\Target::class => [
                static fn(): object => Http\Target::read('/keys/' . self::SECRET . '?access_token=' . self::SECRET),
                self::SHOWN,
            ],
            Http\TargetError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Http\Target::read(self::SECRET)),
                self::SHOWN,
            ],
            Http\Base::class => [
                static fn(): object => Http\Base::endpoint('https://api.example/v1/?token=' . self::SECRET),
                self::SHOWN,
            ],
            Http\BaseError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Base::new('https://token:' . self::SECRET . '@api.example/'),
                ),
                self::SHOWN,
            ],
            Http\AuthorityError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Base::hostAndPort(self::SECRET . ':x'),
                ),
                self::SHOWN,
            ],
            Http\IdempotencyKey::class => [static fn(): object => Http\IdempotencyKey::of('order-1'), self::SHOWN],
            Http\IdempotencyKeyError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\IdempotencyKey::of(self::SECRET . "\n"),
                ),
                self::SHOWN,
            ],
            // A form may carry a password, and shows its names alone.
            Http\FormLimits::class => [static fn(): object => new Http\FormLimits(), self::SHOWN],
            Http\Form::class => [static fn(): object => Http\Form::read('password=' . self::SECRET), self::SHOWN],
            Http\FormError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Form::read('a=' . self::SECRET, new Http\FormLimits(4)),
                ),
                self::SHOWN,
            ],
            // A form in parts may carry a password or a file, and shows its names alone.
            Http\MultipartLimits::class => [static fn(): object => new Http\MultipartLimits(), self::SHOWN],
            Http\Boundary::class => [static fn(): object => Http\Boundary::read('b') ?? self::none(), self::SHOWN],
            Http\Multipart::class => [static fn(): object => self::parts(), self::SHOWN],
            Http\FormPart::class => [
                static fn(): object => self::parts()->get('password') ?? self::none(),
                self::SHOWN,
            ],
            Http\MultipartError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => self::parts(new Http\MultipartLimits(4))),
                self::SHOWN,
            ],
            Http\PathTemplate::class => [static fn(): object => new Http\PathTemplate('/v1/{id}'), self::SHOWN],
            Http\TemplateError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Http\PathTemplate(self::SECRET)),
                self::SHOWN,
            ],
            Http\FillError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Http\PathTemplate('/v1/{id}/{key}')
                        ->fill(['id' => '..', 'key' => self::SECRET]),
                ),
                self::SHOWN,
            ],
            // A range is no secret.
            Http\ByteRange::class => [static fn(): object => Http\ByteRange::startingAt(5), self::SHOWN],
            Http\ByteRanges::class => [static fn(): object => Http\ByteRanges::read('bytes=0-4'), self::SHOWN],
            Http\Part::class => [static fn(): object => Http\Part::of(0, 4) ?? self::none(), self::SHOWN],
            Http\ContentRange::class => [static fn(): object => Http\ContentRange::read('bytes 0-4/10'), self::SHOWN],
            Http\RangeAnswer::class => [
                static fn(): object => Http\ByteRanges::read('bytes=0-4')->answer(10),
                self::SHOWN,
            ],
            Http\ByteRangeError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Http\ByteRanges::read(self::SECRET)),
                self::SHOWN,
            ],
            // Who a proxy names is no secret, and what admits a request holds none.
            Http\Proxy::class => [null, self::SHOWN],
            Http\Client::class => [
                static fn(): object => Http\Proxy::client(
                    Address::read('10.0.0.1'),
                    Http\Headers::received([['X-Forwarded-For', '192.0.2.7']]),
                    Http\Forwarding::XForwardedFor,
                    [Range::read('10.0.0.0/8')],
                ),
                self::SHOWN,
            ],
            Http\Listening::class => [static fn(): object => Http\Listening::here(8080), self::SHOWN],
            Http\NotHere::class => [
                static fn(): object => Printing::thrown(
                    static fn() => Http\Listening::here(8080)
                        ->admits(Http\Headers::received([['Host', self::SHOWN . '.example']])),
                ),
                self::SHOWN,
            ],
            // A cookie is a session: it shows its name and its attributes, and its value's redaction.
            Http\SetCookie::class => [
                static fn(): object => new Http\SetCookie('session', new Secret(self::SECRET, 'SESSION'))->secure(),
                self::SHOWN,
            ],
            Http\Cookies::class => [null, self::SHOWN],
            Http\CookieError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Http\SetCookie('session', new Secret(self::SECRET . ';')),
                ),
                self::SHOWN,
            ],
            // A jar holds sessions, and shows how it keeps them alone.
            Http\Jar::class => [static fn(): object => self::jar(), self::SHOWN],
            Http\JarError::class => [
                static fn(): object => Printing::thrown(
                    static fn() => self::jar()->set(
                        'http://api.example/',
                        Http\SetCookie::parse('__Host-' . self::SHOWN . '=' . self::SECRET) ?? self::none(),
                    ),
                ),
                self::SHOWN,
            ],
            // A request and a response carry tokens in a URL, a header and a body, and show their
            // names and lengths alone; what a client reads of them is withheld.
            Http\Request::class => [
                static fn(): object => new Http\Request(Http\Method::Post, new Secret(self::SECRET))
                    ->header('Authorization', 'Bearer ' . self::SECRET)
                    ->body(new Secret(self::SECRET, 'API_KEY')->onlyTo(['api.example'])),
                self::SHOWN,
            ],
            Http\Response::class => [static fn(): object => self::answered(), self::SHOWN],
            Http\HttpError::class => [
                static fn(): object => Http\HttpError::of(
                    Http\UnansweredKind::Broken,
                    SecretText::of('https://api.example/')->andSecret(new Secret(self::SECRET)),
                    'reset at https://api.example/' . self::SECRET,
                ),
                self::SHOWN,
            ],
            Http\CallError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Http\Response(401, null, '{"token":"' . self::SECRET . '"}')->jsonBody(),
                ),
                self::SHOWN,
            ],
            Http\NextPage::class => [
                static fn(): object => self::answered()->nextPageAsWritten('https://api.example/') ?? self::none(),
                self::SHOWN,
            ],
            Http\NextPageError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => self::answered()->nextPage('https://elsewhere.example/?t=' . self::SECRET),
                ),
                self::SHOWN,
            ],
            Http\PartError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => self::answered()->received(Http\ByteRange::startingAt(0)),
                ),
                self::SHOWN,
            ],
            // A policy and what a server writes of its limits and its routes hold no secret, and a
            // nonce shows its redaction, which no page of its reader is written with.
            Http\Csp::class => [static fn(): object => Http\Csp::strict(), self::SHOWN],
            Http\CspSource::class => [static fn(): object => Http\CspSource::ownOrigin(), self::SHOWN],
            Http\Nonce::class => [
                static fn(): object => Http\Nonce::fromRandom(substr(self::SHOWN, 0, 16)),
                self::SHOWN,
                base64_encode(substr(self::SHOWN, 0, 16)),
            ],
            Http\SecurityHeaders::class => [static fn(): object => Http\SecurityHeaders::strict(), self::SHOWN],
            Http\Quota::class => [static fn(): object => new Http\Quota('per-client', 5), self::SHOWN],
            Http\Retirement::class => [
                static fn(): object => Http\Retirement::read('2026-06-30T00:00:00Z'),
                self::SHOWN,
            ],
            Http\RetirementError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Http\Retirement::read(self::SECRET)),
                self::SHOWN,
            ],
            // What an answer says of being kept, and the version a server has, hold no secret; a
            // request's conditions hold its own headers, which show nothing of the others.
            Http\CacheDirective::class => [static fn(): object => Http\CacheDirective::public(), self::SHOWN],
            Http\CacheControl::class => [static fn(): object => Http\CacheControl::unkept(), self::SHOWN],
            Http\CacheControlError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Http\CacheControl::of([])),
                self::SHOWN,
            ],
            Http\EntityTag::class => [
                static fn(): object => Http\EntityTag::ofSha256(str_repeat("\0", 32)),
                self::SHOWN,
            ],
            Http\Revision::class => [static fn(): object => Http\Revision::untold(), self::SHOWN],
            Http\Conditions::class => [
                static fn(): object => Http\Conditions::read(
                    'GET',
                    Http\Headers::received([['If-Match', '"' . self::SECRET . '"']]),
                ),
                self::SHOWN,
            ],
            // A poll's ids may be a private feed's links, and show how many there are alone.
            Http\Validators::class => [static fn(): object => new Http\Validators('"v1"'), self::SHOWN],
            Http\Stamped::class => [
                static fn(): object => new Http\Stamped(self::SECRET, '2026-01-01T00:00:00Z'),
                self::SHOWN,
            ],
            Http\Cursor::class => [static fn(): object => new Http\Cursor(null, null, [self::SECRET]), self::SHOWN],
            Http\ReadBack::class => [
                static function (): object {
                    $read = new Http\ReadBack(new Http\Cursor(), 4);
                    $read->page(self::answered(), [new Http\Stamped(self::SECRET)]);

                    return $read;
                },
                self::SHOWN,
            ],
            // A step and a session hold what a flow found and the token a session rides in.
            Http\Step::class => [static fn(): object => Http\Step::done(self::SECRET), self::SHOWN],
            Http\Session::class => [
                static function (): object {
                    $session = Http\Session::handed(new Http\Jar(), 'X-Session');
                    $answers = [
                        new Http\Response(409, Http\Headers::received([['X-Session', self::SECRET]])),
                        new Http\Response(200),
                    ];
                    $session->run(
                        new Each(['https://api.example/']),
                        static function () use (&$answers): Http\Response {
                            return array_shift($answers) ?? self::none();
                        },
                    );

                    return $session;
                },
                self::SHOWN,
            ],
            Http\SessionError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Http\Session::signingIn(
                        new Http\Jar(),
                        new Http\Request(Http\Method::Post, 'https://api.example/login'),
                    )->run(
                        new Each(['https://api.example/']),
                        static fn(): Http\Response => new Http\Response(
                            403,
                            Http\Headers::received([['Set-Cookie', 'session=' . self::SECRET]]),
                        ),
                    ),
                ),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    public function testWhatACredentialHandsOverIsASecretThatPrintsNothing(): void
    {
        $basic = Http\Authorization::basicHeader('token', new Secret(self::SHOWN, 'PASSWORD'))
            ?? throw new RuntimeException('a basic header');
        $read = Http\Authorization::read(new Http\Headers([['Authorization', $basic]]));
        $handed = [
            $basic,
            $read?->basic()[1] ?? null,
            Http\Credential::of(new Secret(self::SECRET))->under('Bearer'),
            Http\Cookies::read('session=' . self::SECRET)[0][1],
            Http\Form::read('password=' . self::SECRET)->get('password'),
            self::parts()->get('password')?->content(),
            self::jar()->header('https://api.example/'),
        ];

        self::assertSame('Basic ' . self::BASIC, $basic->expose());
        foreach ($handed as $at => $secret) {
            self::assertIsObject($secret, "handed {$at}");
            foreach (Printing::printed($secret) as $printer => $printed) {
                self::assertStringNotContainsString(self::SHOWN, $printed, "handed {$at}, {$printer}");
                self::assertStringNotContainsString(self::BASIC, $printed, "handed {$at}, {$printer}");
            }
        }
    }

    /**
     * A response that carries a token in a header, in its body and in the link to its next page,
     * which is at its origin.
     */
    private static function answered(): Http\Response
    {
        return new Http\Response(
            200,
            Http\Headers::received([
                ['Set-Cookie', 'session=' . self::SECRET],
                ['Link', '<https://api.example/?t=' . self::SECRET . '>; rel=next'],
            ]),
            '{"access_token":"' . self::SECRET . '"}',
        );
    }

    /** A jar that keeps a session cookie for `https://api.example/`. */
    private static function jar(): Http\Jar
    {
        $jar = new Http\Jar(new StoppedClock(new DateTimeImmutable('@0')));
        $jar->set('https://api.example/', new Http\SetCookie('session', new Secret(self::SECRET)));

        return $jar;
    }

    /** A form in parts whose one part, `password`, holds the secret, read within `limits`. */
    private static function parts(?Http\MultipartLimits $limits = null): Http\Multipart
    {
        return Http\Multipart::read(
            "--b\r\nContent-Disposition: form-data; name=\"password\"\r\n\r\n" . self::SECRET . "\r\n--b--",
            Http\Boundary::read('b') ?? self::none(),
            $limits,
        );
    }

    private static function none(): never
    {
        throw new RuntimeException('the value is read');
    }
}
