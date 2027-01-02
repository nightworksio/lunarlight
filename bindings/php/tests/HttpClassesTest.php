<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use BackedEnum;
use DateTimeImmutable;
use Error;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Http\`, for what the vectors do not ask: the crate's bounds, names and
 * kinds, headers given and taken, a position past PHP's integers, a jar told the time by its clock,
 * and that only the extension makes a value or a refusal.
 */
final class HttpClassesTest extends TestCase
{
    /** The lists of the tables the extension has no name for, by the table each is in. */
    private const array ASKED = [
        'CACHING' => ['CONTRADICTIONS', 'DIRECTIVES'],
        'CONDITIONAL' => ['FIELDS', 'OF_A_BODY'],
        'DATE' => ['MONTHS', 'WEEKDAYS'],
        'PROXY' => ['END_TO_END', 'HOP_BY_HOP'],
        'SHOWN' => ['STANDARD'],
        'WITHHELD' => [
            'ADDRESSES',
            'ADDRESS_LAST_WORDS',
            'HEADERS',
            'NAMED',
            'OPEN_ENDS',
            'OPEN_KEYS',
            'OPEN_WORDS',
            'PROTOCOL_NAMES',
            'SCHEMES',
            'WORDS',
        ],
    ];

    public function testTheBoundsAndTheNamesAreTheCrates(): void
    {
        $tables = Tables::of('http');
        self::assertSame(
            [
                'AUTHORIZATION' => [
                    'MOST_BYTES' => Http\Authorization::MOST_BYTES,
                    'MOST_PARAMETERS' => Http\Authorization::MOST_PARAMETERS,
                ],
                'BASE' => ['LED' => Http\Base::LED],
                'CACHING' => ['MOST_SECONDS' => Http\CacheControl::MOST_SECONDS],
                'CALL' => ['MOST_SAID' => Http\CallError::MOST_SAID],
                'CODING' => [
                    'ACCEPT_ENCODING' => Http\ContentCoding::ACCEPT_ENCODING,
                    'GZIP' => Http\ContentCoding::GZIP,
                    'IDENTITY' => Http\ContentCoding::IDENTITY,
                    'MOST_CODINGS' => Http\ContentCoding::MOST_CODINGS,
                ],
                'COOKIE' => [
                    'MOST_BYTES' => Http\SetCookie::MOST_BYTES,
                    'MOST_HEADER_BYTES' => Http\Cookies::MOST_HEADER_BYTES,
                    'MOST_MAX_AGE' => Http\SetCookie::MOST_MAX_AGE,
                ],
                'FORM' => [
                    'LIMITS' => [
                        'bytes' => new Http\FormLimits()->mostBytes,
                        'fields' => new Http\FormLimits()->mostFields,
                    ],
                ],
                'HOST' => [
                    'MOST_BYTES' => Http\HostName::MOST_BYTES,
                    'MOST_LABEL_BYTES' => Http\HostName::MOST_LABEL_BYTES,
                ],
                'IDEMPOTENCY' => [
                    'HEADER' => Http\IdempotencyKey::HEADER,
                    'MOST_BYTES' => Http\IdempotencyKey::MOST_BYTES,
                ],
                'JAR' => ['PER_KEY' => Http\Jar::PER_KEY, 'TOTAL' => Http\Jar::TOTAL],
                'LINK' => [
                    'MOST_BYTES' => Http\Link::MOST_BYTES,
                    'MOST_LINKS' => Http\Link::MOST_LINKS,
                    'MOST_PARAMETERS' => Http\Link::MOST_PARAMETERS,
                ],
                'MEDIA' => [
                    'FORM' => Http\MediaType::FORM,
                    'HTML' => Http\MediaType::HTML,
                    'JSON' => Http\MediaType::JSON,
                    'MOST_BYTES' => Http\MediaType::MOST_BYTES,
                    'MOST_NAME_BYTES' => Http\MediaType::MOST_NAME_BYTES,
                    'MOST_PARAMETERS' => Http\MediaType::MOST_PARAMETERS,
                    'OCTET_STREAM' => Http\MediaType::OCTET_STREAM,
                    'PROBLEM' => Http\MediaType::PROBLEM,
                    'TEXT' => Http\MediaType::TEXT,
                    'XML' => Http\MediaType::XML,
                ],
                'MULTIPART' => [
                    'LIMITS' => [
                        'bytes' => Http\MultipartLimits::BYTES,
                        'header_bytes' => Http\MultipartLimits::HEADER_BYTES,
                        'name_bytes' => Http\MultipartLimits::NAME_BYTES,
                        'part_bytes' => Http\MultipartLimits::PART_BYTES,
                        'parts' => Http\MultipartLimits::PARTS,
                    ],
                    'MEDIA' => Http\Multipart::MEDIA,
                    'MOST_BOUNDARY_BYTES' => Http\Boundary::MOST_BYTES,
                ],
                'QUOTA' => [
                    'DRAFT' => Http\Quota::DRAFT,
                    'LIMIT' => Http\Quota::LIMIT,
                    'POLICY' => Http\Quota::POLICY,
                ],
                'RANGE' => ['MOST_RANGES' => Http\ByteRanges::MOST_RANGES],
                'REQUEST' => ['MOST' => Http\Request::MOST],
                'SECURITY' => ['HSTS_SECONDS' => Http\SecurityHeaders::HSTS_SECONDS],
                'SESSION' => ['HANDED' => Http\Session::HANDED, 'SIGNED_OUT' => Http\Session::SIGNED_OUT],
                'STRUCTURED' => ['MOST_INTEGER' => Http\Structured::MOST_INTEGER],
                'TARGET' => ['MOST_BYTES' => Http\Target::MOST_BYTES],
                'TEMPLATE' => ['MOST_BYTES' => Http\PathTemplate::MOST_BYTES],
            ],
            self::bounds($tables),
        );
    }

    public function testEachKindAndEachCaseHasTheCratesName(): void
    {
        $tables = Tables::of('http');
        self::assertSame(
            [
                'BASE' => [
                    'AUTHORITY_KINDS' => self::names(Http\AuthorityFault::class),
                    'KINDS' => self::names(Http\BaseFault::class),
                ],
                'CACHING' => ['KINDS' => self::names(Http\CacheControlFault::class)],
                'CALL' => ['KINDS' => self::names(Http\CallKind::class)],
                'CONDITIONAL' => ['WEIGHED' => self::names(Http\Weighed::class)],
                'COOKIE' => [
                    'KINDS' => self::names(Http\CookieKind::class),
                    'SAME_SITE' => self::names(Http\SameSite::class),
                ],
                'CREDENTIAL_KINDS' => self::names(Http\CredentialKind::class),
                'FORM_KINDS' => self::names(Http\FormKind::class),
                'FORWARDING' => self::names(Http\Forwarding::class),
                'HEADER_KINDS' => self::names(Http\HeaderKind::class),
                'HOST' => ['KINDS' => self::names(Http\HostNameFault::class)],
                'IDEMPOTENCY' => ['KINDS' => self::names(Http\IdempotencyKeyKind::class)],
                'JAR' => ['KINDS' => self::names(Http\JarKind::class), 'SCOPES' => self::names(Http\Scope::class)],
                'LINK' => ['KINDS' => self::names(Http\LinkFault::class)],
                'METHODS' => self::names(Http\Method::class),
                'MULTIPART' => ['KINDS' => self::names(Http\MultipartKind::class)],
                'NEXT_PAGE' => [
                    'KINDS' => self::names(Http\NextPageFault::class),
                    'UNTAKEN' => self::names(Http\Untaken::class),
                ],
                'NOT_HERE_KINDS' => self::names(Http\NotHereKind::class),
                'PERCENT_KINDS' => self::names(Http\PercentKind::class),
                'RANGE' => [
                    'KINDS' => self::names(Http\ByteRangeKind::class),
                    'PART_KINDS' => self::names(Http\PartKind::class),
                ],
                'REFUSALS' => self::names(Http\Refusal::class),
                'RETIREMENT_KINDS' => self::names(Http\RetirementFault::class),
                'SECURITY' => [
                    'DIRECTIVES' => self::names(Http\CspDirective::class),
                    'OPENERS' => self::names(Http\OpenerPolicy::class),
                    'PARTS' => self::names(Http\SecurityPart::class),
                    'REFERRERS' => self::names(Http\Referrer::class),
                    'RESOURCES' => self::names(Http\ResourcePolicy::class),
                ],
                'SESSION' => ['KINDS' => self::names(Http\SessionKind::class)],
                'SHOWN' => ['KINDS' => self::names(Http\ShownHeadersFault::class)],
                'STRUCTURED' => ['KINDS' => self::names(Http\StructuredFault::class)],
                'TARGET' => [
                    'KINDS' => self::names(Http\TargetKind::class),
                    'QUERY_READINGS' => self::names(Http\QueryReading::class),
                ],
                'TEMPLATE' => [
                    'FILL_KINDS' => self::names(Http\FillFault::class),
                    'KINDS' => self::names(Http\TemplateFault::class),
                ],
                'UNANSWERED_KINDS' => self::names(Http\UnansweredKind::class),
                'UNCONNECTED_KINDS' => self::names(Http\UnconnectedKind::class),
            ],
            self::kinds($tables),
        );
    }

    public function testHeadersAreHeldInOrderAndEachValueIsASecret(): void
    {
        $headers = new Http\Headers([['Accept', 'application/json']])
            ->with('Authorization', new Secret('token', 'API_TOKEN'))
            ->with('accept', SecretText::of('text/plain'));

        self::assertCount(3, $headers);
        self::assertSame('application/json', $headers->get('ACCEPT')?->expose());
        self::assertSame(
            ['application/json', 'text/plain'],
            array_map(static fn(SecretText $value): string => $value->expose(), $headers->all('accept')),
        );
        self::assertSame('[REDACTED:API_TOKEN]', $headers->get('authorization')?->redacted());
        self::assertSame(
            ['text/xml'],
            array_map(
                static fn(SecretText $value): string => $value->expose(),
                $headers->replacing('Accept', 'text/xml')->all('Accept'),
            ),
        );
        self::assertNull($headers->unsendable());
    }

    public function testATextIsHeldAsAReceivedValueIs(): void
    {
        $headers = new Http\Headers([['Content-Type', 'text/html'], ['X-Api-Key', 'key']])
            ->with('Authorization', 'Bearer token');

        self::assertSame('text/html', $headers->get('content-type')?->redacted());
        $key = $headers->get('x-api-key');
        $authorization = $headers->get('authorization');
        self::assertInstanceOf(SecretText::class, $key);
        self::assertInstanceOf(SecretText::class, $authorization);
        self::assertSame('key', $key->expose());
        self::assertStringNotContainsString('key', $key->redacted());
        self::assertStringNotContainsString('token', $authorization->redacted());
    }

    public function testTheHeadersThatAreShownAreTheCratesUnlessOneIsAddedOrTakenAway(): void
    {
        $shown = new Http\ShownHeaders();
        $tables = Tables::of('http')['SHOWN'] ?? null;
        self::assertIsArray($tables);
        self::assertSame($tables['STANDARD'] ?? null, $shown->names);

        $named = Http\ShownHeaders::none()->with('X-Served-By')->with('server');
        self::assertSame(['x-served-by', 'server'], $named->names);
        self::assertSame(['server'], $named->without('X-SERVED-BY')->names);
        self::assertTrue($named->shows('Server'));
        self::assertFalse($named->shows('Date'));
        self::assertSame([], Http\ShownHeaders::none()->names);
    }

    public function testAValueIsShownByTheSetItsHeadersAreReceivedBy(): void
    {
        $shown = new Http\ShownHeaders()->with('X-Served-By')->without('Date');
        $pairs = [['X-Served-By', 'edge-3'], ['Date', 'today']];
        $redacted = static fn(Http\Headers $headers): array => array_map(
            static fn(array $pair): string => $pair[1]->redacted(),
            $headers->pairs(),
        );

        self::assertSame(['edge-3', '[REDACTED]'], $redacted(Http\Headers::received($pairs, $shown)));
        self::assertSame(['edge-3', '[REDACTED]'], $redacted(Http\Headers::receivedBytes($pairs, $shown)));
        self::assertSame(['[REDACTED]', 'today'], $redacted(Http\Headers::received($pairs)));
        self::assertSame(['[REDACTED]', 'today'], $redacted(Http\Headers::receivedBytes($pairs)));
    }

    public function testAHeaderThatCarriesACredentialIsNotAddedToThoseThatAreShown(): void
    {
        try {
            new Http\ShownHeaders()->with('Set-Cookie');
            self::fail('a cookie is shown');
        } catch (Http\ShownHeadersError $refused) {
            self::assertSame(Http\ShownHeadersFault::Credential, $refused->reason);
            self::assertSame('a header that carries a credential by its name is never shown', $refused->getMessage());
        }
        $this->expectException(Http\ShownHeadersError::class);
        new Http\ShownHeaders()->without('Date:');
    }

    public function testAHeaderThatCannotBeWrittenIsNotHeldAndIsNamed(): void
    {
        $headers = new Http\Headers()->with('X-Token', SecretText::of('a ')->andSecret(new Secret("b\n", 'TOKEN')));
        $refused = $headers->unsendable();

        self::assertCount(0, $headers);
        self::assertInstanceOf(Http\HeaderError::class, $refused);
        self::assertSame(Http\HeaderKind::Value, $refused->reason);
        self::assertSame('value', $refused->kind());
        self::assertSame(3, $refused->at);
        self::assertSame('TOKEN', $refused->secret);
        self::assertNull($refused->said(), 'the crate says what is wrong with a header in words alone');
        self::assertNull(Http\Headers::unwritable('X-Ok', 'fine'));
        self::assertSame('name', Http\Headers::malformed('a b', 'c')?->kind());
    }

    public function testARefusedHostNameSaysItsFaultAndWhereByTheirMessages(): void
    {
        try {
            Http\HostName::of('');
            self::fail('an empty text is a host name');
        } catch (Http\HostNameError $refused) {
            self::assertSame(
                [
                    'id' => 'said.joined.at_byte',
                    'arguments' => ['what' => ['id' => 'idna.host.empty', 'arguments' => []], 'at' => 0],
                ],
                $refused->said(),
            );
        }
    }

    public function testAPositionPastPhpsIntegersIsItsDigits(): void
    {
        $range = Http\ByteRange::startingAt('18446744073709551615');

        self::assertSame('18446744073709551615', $range->first);
        self::assertSame('18446744073709551615-', $range->written);
        self::assertSame('20', Http\ByteRange::suffix(20)?->suffix);
    }

    /** @return iterable<string, array{int|string}> */
    public static function noPositions(): iterable
    {
        yield 'a number below zero' => [-1];
        yield 'no digits' => [''];
        yield 'digits after a sign' => ['+5'];
        yield 'digits before a letter' => ['5a'];
    }

    #[DataProvider('noPositions')]
    public function testAPositionIsAWholeNumberFromZeroOrItsDigitsAlone(int|string $given): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a position is a whole number from 0, up to 2^64 - 1');

        Http\ByteRange::startingAt($given);
    }

    public function testAJarIsToldTheTimeByItsClock(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $jar = new Http\Jar($clock);
        $jar->set('https://api.example/', Http\SetCookie::parse('a=1; Max-Age=60') ?? self::fail('a cookie'));

        self::assertSame('a=1', $jar->header('https://api.example/')?->expose());
        $clock->set(new DateTimeImmutable('@61'));
        self::assertNull($jar->header('https://api.example/'));
        self::assertSame(0, $jar->count());
    }

    public function testAJarTakesNoClockThatIsNone(): void
    {
        $this->expectException(TypeError::class);

        // @phpstan-ignore argument.type (a clock that is none, on purpose, to be refused)
        new Http\Jar(new stdClass());
    }

    public function testOnlyTheExtensionMakesAValueOrARefusal(): void
    {
        foreach ([Http\HostName::class, Http\HostNameError::class, Http\Authorization::class] as $class) {
            try {
                // Made from outside on purpose, to be refused.
                // @phpstan-ignore new.privateConstructor, new.privateConstructor, new.privateConstructor
                new $class();
                self::fail("{$class} is made");
            } catch (Error $refused) {
                self::assertStringContainsString('private', $refused->getMessage(), $class);
            }
        }
    }

    /**
     * The tables' bounds and names, the defaults under `LIMITS` among them, without the lists of
     * kinds and cases.
     *
     * @param array<string, mixed> $tables
     *
     * @return array<string, mixed>
     */
    private static function bounds(array $tables): array
    {
        $kept = [];
        foreach ($tables as $key => $value) {
            if (\is_array($value) && !array_is_list($value)) {
                $within = array_filter(
                    $value,
                    static fn(mixed $inner, int|string $name): bool => $name === 'LIMITS' || !\is_array($inner),
                    \ARRAY_FILTER_USE_BOTH,
                );
                if ($within !== []) {
                    $kept[$key] = $within;
                }
            }
        }

        return $kept;
    }

    /**
     * The tables' lists of kinds and cases, without the bounds, the defaults under `LIMITS` among
     * them, and the lists the extension asks the crate about and has no name for.
     *
     * @param array<string, mixed> $tables
     *
     * @return array<string, mixed>
     */
    private static function kinds(array $tables): array
    {
        $kept = [];
        foreach ($tables as $key => $value) {
            if (\is_array($value) && array_is_list($value)) {
                $kept[$key] = $value;
            } elseif (\is_array($value)) {
                $asked = array_flip(['LIMITS', ...self::ASKED[$key] ?? []]);
                $within = array_diff_key(array_filter($value, \is_array(...)), $asked);
                if ($within !== []) {
                    $kept[$key] = $within;
                }
            }
        }

        return $kept;
    }

    /**
     * @param class-string<BackedEnum> $enum
     *
     * @return list<int|string> the value of each case of `enum`, in order
     */
    private static function names(string $enum): array
    {
        return array_map(static fn(BackedEnum $case): int|string => $case->value, $enum::cases());
    }
}
