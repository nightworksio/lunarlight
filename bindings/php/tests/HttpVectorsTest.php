<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\AuthorityError;
use Lunarlight\Http\Authorization;
use Lunarlight\Http\Bare;
use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\ByteRange;
use Lunarlight\Http\ByteRangeError;
use Lunarlight\Http\ByteRanges;
use Lunarlight\Http\ContentCoding;
use Lunarlight\Http\ContentRange;
use Lunarlight\Http\CookieError;
use Lunarlight\Http\Cookies;
use Lunarlight\Http\Credential;
use Lunarlight\Http\CredentialError;
use Lunarlight\Http\FillError;
use Lunarlight\Http\Form;
use Lunarlight\Http\FormError;
use Lunarlight\Http\FormLimits;
use Lunarlight\Http\Forwarding;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\IdempotencyKeyError;
use Lunarlight\Http\InnerList;
use Lunarlight\Http\Item;
use Lunarlight\Http\Jar;
use Lunarlight\Http\JarError;
use Lunarlight\Http\Listening;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\MediaType;
use Lunarlight\Http\Method;
use Lunarlight\Http\NotHere;
use Lunarlight\Http\Part;
use Lunarlight\Http\PathTemplate;
use Lunarlight\Http\Percent;
use Lunarlight\Http\PercentError;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Proxy;
use Lunarlight\Http\QueryReading;
use Lunarlight\Http\Reference;
use Lunarlight\Http\SameSite;
use Lunarlight\Http\Scope;
use Lunarlight\Http\SetCookie;
use Lunarlight\Http\ShownHeaders;
use Lunarlight\Http\ShownHeadersError;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use Lunarlight\Http\Target;
use Lunarlight\Http\TargetError;
use Lunarlight\Http\TemplateError;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Range;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\HttpAnswers;
use Lunarlight\Tests\Support\HttpBound;
use Lunarlight\Tests\Support\HttpFlows;
use Lunarlight\Tests\Support\HttpKept;
use Lunarlight\Tests\Support\HttpMultipart;
use Lunarlight\Tests\Support\HttpWritten;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/http/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is told by its first directory, and by its second below one
 * that has several; the shapes are written at the head of `crates/lunarlight-http/tests/vectors.rs`.
 * What a client reads of a response and how a request goes are answered by {@see HttpAnswers}, a
 * poll and a session by {@see HttpFlows}, a form posted in parts by {@see HttpMultipart}, what a
 * server writes beside a body by {@see HttpWritten}, how long an answer is kept and a request's
 * conditions by {@see HttpKept}, and a request held to the hosts its secrets are bound to by
 * {@see HttpBound}.
 */
final class HttpVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'http';

    #[Override]
    protected function wanted(mixed $expected): mixed
    {
        return HttpFlows::expected((string) $this->dataName(), $expected);
    }

    protected function answer(Input $input): array
    {
        $path = (string) $this->dataName();
        $kind = strstr($path, '/', true);
        if (HttpAnswers::answers($path)) {
            return HttpAnswers::answer($path, $input);
        }
        if (HttpFlows::answers($path)) {
            return HttpFlows::answer($path, $input);
        }
        if (HttpMultipart::answers($path)) {
            return HttpMultipart::answer($path, $input);
        }
        if (HttpWritten::answers($path)) {
            return HttpWritten::answer($path, $input);
        }
        if (HttpKept::answers($path)) {
            return HttpKept::answer($path, $input);
        }
        if (str_starts_with($path, HttpBound::KIND)) {
            return ['ok' => HttpBound::answer($input)];
        }

        try {
            return ['ok' => match ($kind) {
                'authorization' => self::authorization($path, $input),
                'base' => self::base($path, $input),
                'coding' => self::coding($path, $input),
                'cookie' => self::cookie($path, $input),
                'credential' => self::credential($input),
                'date' => self::seconds(HttpDate::read($input->text('text'))),
                'date-write' => HttpDate::write($input->number('seconds')),
                'form' => self::form($path, $input),
                'host' => self::host($path, $input),
                'idempotency' => self::idempotency($path, $input),
                'local' => str_starts_with($path, 'local/url/')
                    ? Listening::staysHere($input->text('url'))
                    : self::admits($path, $input),
                'mail-date' => self::seconds(HttpDate::mail($input->text('text'))),
                'media' => self::media($input),
                'percent' => self::percent($path, $input),
                'proxy' => self::proxy($path, $input),
                'range' => self::range($path, $input),
                'received' => self::received($input),
                'resolve' => Reference::resolve($input->text('base'), $input->text('reference')),
                'segment' => PathTemplate::isSegmentValue($input->text('text')),
                'structured' => self::dictionary($input->text('field')),
                'target' => self::target(
                    $input->text('target'),
                    QueryReading::from($input->maybe('query_reading') ?? 'strict'),
                ),
                'template' => self::template($path, $input),
                'token' => Headers::isToken($input->text('text')),
                default => throw new RuntimeException("no kind of case {$kind}"),
            }];
        } catch (ByteRangeError|CredentialError $refused) {
            return ['error' => $refused->kind(), 'at' => $refused->at];
        } catch (
            AuthorityError
            |BaseError
            |CookieError
            |FillError
            |FormError
            |HostNameError
            |NotHere
            |ShownHeadersError
            |TemplateError $refused
        ) {
            return ['error' => $refused->kind()];
        }
    }

    /** A date as the seconds since 1970 it names, or null where none was read. */
    private static function seconds(?DateTimeImmutable $date): ?int
    {
        return $date?->getTimestamp();
    }

    /** What a case below `authorization/` asks: an `Authorization` read, or a Basic one written. */
    /** @return array<string, mixed>|null */
    private static function authorization(string $path, Input $input): ?array
    {
        if (str_starts_with($path, 'authorization/write/')) {
            $password = self::secret($input->text('password'), $input->maybe('named'));
            $written = Authorization::basicHeader($input->text('user'), $password);

            return $written === null ? null : ['value' => $written->expose(), 'shown' => $written->redacted()];
        }
        $read = Authorization::read(self::headers($input));
        if ($read === null) {
            return null;
        }
        $basic = $read->basic();

        return [
            'scheme' => $read->scheme,
            'token68' => $read->token68()?->expose(),
            'parameters' => self::exposed($read->parameters()),
            'bearer' => $read->bearer()?->expose(),
            'basic' => $basic === null ? null : array_map(static fn(Secret $part): string => $part->expose(), $basic),
        ];
    }

    /**
     * A credential, under a scheme where the case names one, and how a dump shows it; or a header's
     * value as a dump shows it, where the case names the header; or whether each header it names is
     * withheld.
     *
     * @return array<string, mixed>|list<string>|list<bool>|string
     */
    private static function credential(Input $input): array|string
    {
        if ($input->has('texts') && !$input->has('name')) {
            // Each text is a header's name, whose value a dump withholds or shows as it is. An empty one
            // names no header, and a dump holds none.
            return array_map(static fn(string $name): bool => array_column(
                new Headers([[$name, new SecretText(['given'])]])->__debugInfo()['headers'],
                1,
            ) === ['[REDACTED]'], $input->texts('texts'));
        }
        if ($input->has('texts')) {
            $name = $input->text('name');

            return array_map(static fn(string $text): string => implode('', array_column(
                new Headers([[$name, new SecretText([$text])]])->__debugInfo()['headers'],
                1,
            )), $input->texts('texts'));
        }
        if ($input->has('lines')) {
            $name = $input->text('name');
            $lines = array_map(
                static fn(string $line): array => [$name, new SecretText([$line])],
                $input->texts('lines'),
            );

            return array_column(new Headers($lines)->__debugInfo()['headers'], 1);
        }
        if ($input->has('name')) {
            $value = new SecretText([
                $input->text('value'),
                ...$input->has('credential')
                    ? [self::secret($input->text('credential'), $input->maybe('named'))]
                    : [],
            ]);

            // The one header there is, shown by its value alone.
            $headers = new Headers([[$input->text('name'), $value]]);

            return implode('', array_column($headers->__debugInfo()['headers'], 1));
        }
        $scheme = $input->maybe('scheme');
        $credential = Credential::of(self::secret($input->text('credential'), $input->maybe('named')));
        $value = $scheme === null ? $credential->value() : $credential->under($scheme);

        return ['value' => $value->expose(), 'shown' => $value->redacted()];
    }

    /**
     * The headers of a message from elsewhere as a dump shows them, by the set of shown ones the case
     * makes where it makes one.
     *
     * @return list<array{string, string}>
     */
    private static function received(Input $input): array
    {
        $headers = self::textPairs($input->list('headers'));
        $made = $input->has('shown') ? $input->object('shown') : null;
        if ($made === null) {
            return Headers::received($headers)->__debugInfo()['headers'];
        }
        $shown = $made->any('none') === true ? ShownHeaders::none() : new ShownHeaders();
        foreach ($made->has('with') ? $made->texts('with') : [] as $name) {
            $shown = $shown->with($name);
        }
        foreach ($made->has('without') ? $made->texts('without') : [] as $name) {
            $shown = $shown->without($name);
        }

        return Headers::received($headers, $shown)->__debugInfo()['headers'];
    }

    /** `value` as a secret, under `name` where it has one. */
    private static function secret(string $value, ?string $name): Secret
    {
        return $name === null ? Secret::of($value) : Secret::named($name, $value);
    }

    /**
     * What a case below `base/` asks: how a text reads, whether a URL is below a base, an origin,
     * an authority's host and port, whether a URL carries a login and what it is without it, or
     * the GraphQL endpoint beside a REST API.
     */
    private static function base(string $path, Input $input): mixed
    {
        return match (true) {
            str_starts_with($path, 'base/authority/') => self::authority($input->text('authority')),
            str_starts_with($path, 'base/origin/') => Base::originOf($input->text('url')),
            str_starts_with($path, 'base/login/') => [
                'login' => Base::hasLogin($url = $input->text('url')),
                'without' => Base::withoutLogin($url),
            ],
            str_starts_with($path, 'base/graphql/') => Base::graphqlEndpoint(
                $input->text('base'),
                $input->text('version'),
            ),
            str_starts_with($path, 'base/below/') => Base::new($input->text('base'), Plain::Allowed)
                ->holds($input->text('url')),
            str_starts_with($path, 'base/read/') => self::read($input),
            default => throw new RuntimeException("{$path} is no case of a base"),
        };
    }

    /** @return array{host: string, port: ?int} */
    private static function authority(string $authority): array
    {
        [$host, $port] = Base::hostAndPort($authority);

        return ['host' => $host, 'port' => $port];
    }

    /** A base read, or an endpoint where the case says so, as its origin, path and query. */
    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $plain = Plain::from($input->text('plain'));
        $read = $input->any('endpoint') === true
            ? Base::endpoint($input->text('text'), $plain)
            : Base::new($input->text('text'), $plain);

        return ['origin' => $read->origin, 'path' => $read->path(), 'query' => $read->query()];
    }

    /** What a case below `cookie/` asks: a cookie or a `Cookie` header read or written, or a jar's steps. */
    private static function cookie(string $path, Input $input): mixed
    {
        return match (true) {
            str_starts_with($path, 'cookie/jar/') => self::jar($input),
            str_starts_with($path, 'cookie/set/') => self::set(SetCookie::parse($input->text('text'))),
            str_starts_with($path, 'cookie/header/') => self::exposed(Cookies::read($input->text('text'))),
            str_starts_with($path, 'cookie/pairs/') => Cookies::header(
                self::textPairs($input->list('pairs')),
            )->expose(),
            str_starts_with($path, 'cookie/write/') => self::written($input),
            default => throw new RuntimeException("{$path} is no case of a cookie"),
        };
    }

    /** @return ?array<string, mixed> */
    private static function set(?SetCookie $read): ?array
    {
        return $read === null ? null : [
            'name' => $read->name,
            'value' => $read->value()->expose(),
            'expires' => $read->expiresAt?->getTimestamp(),
            'max_age' => $read->maxAgeSeconds,
            'domain' => $read->domainNamed,
            'path' => $read->pathNamed,
            'secure' => $read->isSecure(),
            'http_only' => $read->isHttpOnly(),
            'same_site' => $read->sameSiteNamed?->value,
        ];
    }

    /** A cookie written with each attribute the case gives, as its `Set-Cookie`. */
    private static function written(Input $input): string
    {
        // Every attribute is read before any is set, as a refusal of one stops the rest.
        [$expires, $maxAge, $domain, $below, $secure, $httpOnly, $sameSite] = [
            $input->any('expires'),
            $input->any('max_age'),
            $input->maybe('domain'),
            $input->maybe('path'),
            $input->any('secure'),
            $input->any('http_only'),
            $input->maybe('same_site'),
        ];
        $written = new SetCookie($input->text('name'), Secret::of($input->text('value')));
        if (\is_int($expires)) {
            $written = $written->expires(new DateTimeImmutable("@{$expires}"));
        }
        if (\is_int($maxAge)) {
            $written = $written->maxAge($maxAge);
        }
        if ($domain !== null) {
            $written = $written->domain($domain);
        }
        if ($below !== null) {
            $written = $written->path($below);
        }
        if ($secure === true) {
            $written = $written->secure();
        }
        if ($httpOnly === true) {
            $written = $written->httpOnly();
        }
        if ($sameSite !== null) {
            $written = $written->sameSite(SameSite::from($sameSite));
        }

        return $written->header()->expose();
    }

    /**
     * What each step of a jar came to, told the time by a clock each step sets: what was kept of
     * each cookie set, or the `Cookie` header a request to the step's URL is sent with.
     *
     * @return list<mixed>
     */
    private static function jar(Input $input): array
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $jar = new Jar(
            $clock,
            Scope::from($input->maybe('scope') ?? Scope::Origin->value),
            $input->has('per_key') ? $input->number('per_key') : Jar::PER_KEY,
            $input->has('total') ? $input->number('total') : Jar::TOTAL,
            $input->texts('public_suffixes'),
            $input->any('public_suffix_list') === true,
        );

        return array_map(static function (Input $step) use ($clock, $jar): mixed {
            $clock->set(new DateTimeImmutable('@' . $step->number('at')));
            $url = $step->text('url');
            if (!$step->has('set')) {
                return $jar->header($url)?->expose();
            }

            return array_map(static function (string $text) use ($jar, $url): string {
                $cookie = SetCookie::parse($text) ?? throw new RuntimeException("{$text} is no cookie");
                try {
                    $jar->set($url, $cookie);

                    return 'kept';
                } catch (JarError $refused) {
                    return $refused->kind();
                }
            }, $step->texts('set'));
        }, $input->objects('steps'));
    }

    /** What a case below `form/` asks: each field of a form and the first name given twice, or a value. */
    private static function form(string $path, Input $input): mixed
    {
        $limits = new FormLimits(
            $input->has('most_bytes') ? $input->number('most_bytes') : null,
            $input->has('most_fields') ? $input->number('most_fields') : null,
        );
        $name = $input->maybe('name');
        $read = Form::read($input->text('text'), $limits);

        return match (true) {
            str_starts_with($path, 'form/get/') => $read->get($name ?? '')?->expose(),
            str_starts_with($path, 'form/read/') => [
                'fields' => self::exposed($read->fields()),
                'repeated' => $read->repeated,
            ],
            default => throw new RuntimeException("{$path} is no case of a form"),
        };
    }

    /**
     * What a host name below `host/` reads as, the fault it is refused for, whether it is another,
     * or which special-use name it is under.
     */
    private static function host(string $path, Input $input): mixed
    {
        if (str_starts_with($path, 'host/special/')) {
            $name = $input->text('name');

            return ['special_use' => HostName::specialUseOf($name), 'customary' => HostName::customaryOf($name)];
        }
        if (str_starts_with($path, 'host/same/')) {
            return HostName::of($input->text('name'))->same(HostName::of($input->text('other')));
        }
        if (str_starts_with($path, 'host/refused/')) {
            try {
                HostName::of($input->text('name'));
            } catch (HostNameError $refused) {
                return ['kind' => $refused->kind(), 'at' => $refused->at];
            }
            throw new RuntimeException("{$path} names a host name, which is no refusal");
        }
        $name = HostName::of($input->text('name'));

        return ['folded' => $name->folded, 'rooted' => $name->rooted, 'labels' => $name->labels];
    }

    /** What a case below `idempotency/` asks: a key checked, made from random bytes, or read. */
    private static function idempotency(string $path, Input $input): mixed
    {
        if (str_starts_with($path, 'idempotency/random/')) {
            return IdempotencyKey::fromRandom((string) hex2bin($input->text('hex')))->key;
        }
        if (str_starts_with($path, 'idempotency/read/')) {
            return IdempotencyKey::read(self::headers($input))?->key;
        }
        try {
            return IdempotencyKey::of($input->text('key'))->key;
        } catch (IdempotencyKeyError $refused) {
            return ['kind' => $refused->kind(), 'at' => $refused->at];
        }
    }

    /**
     * Whether the request of a case below `local/` is let through where its API listens: by its `Host` and its
     * `Origin`, or by the one of them its directory names.
     */
    private static function admits(string $path, Input $input): bool
    {
        $place = $input->object('listening');
        $listening = Listening::here($place->number('port'));
        if ($place->any('encrypted') === true) {
            $listening = $listening->encrypted();
        }
        if ($place->any('beyond') === true) {
            $listening = $listening->beyond();
        }
        if ($place->any('strictly') === true) {
            $listening = $listening->strictly();
        }
        foreach ($place->texts('names') as $name) {
            $listening = $listening->named(HostName::of($name));
        }
        $headers = self::headers($input);
        if (str_starts_with($path, 'local/host/')) {
            $listening->admitsHost($headers);
        } elseif (str_starts_with($path, 'local/origin/')) {
            $listening->admitsOrigin($headers);
        } else {
            $listening->admits($headers);
        }

        return true;
    }

    /** @return ?array<string, mixed> */
    private static function media(Input $input): ?array
    {
        $reading = MediaReading::from($input->maybe('reading') ?? MediaReading::Strict->value);
        $media = MediaType::read($input->text('text'), $reading);

        return $media === null ? null : [
            'essence' => $media->essence,
            'type' => $media->type,
            'subtype' => $media->subtype,
            'suffix' => $media->suffix,
            'json' => $media->isJson(),
            'xml' => $media->isXml(),
            'parameters' => $media->parameters,
            'written' => $media->written,
        ];
    }

    /** What a case below `coding/` asks: a coding chosen, a `Vary`, or an `ETag` of other bytes. */
    private static function coding(string $path, Input $input): ?string
    {
        return match (true) {
            str_starts_with($path, 'coding/choose/') => ContentCoding::choose(
                $input->texts('offered'),
                $input->maybe('field'),
            ),
            str_starts_with($path, 'coding/vary/') => ContentCoding::vary(
                $input->text('name'),
                $input->maybe('field'),
            ),
            str_starts_with($path, 'coding/weakened/') => ContentCoding::weakened($input->text('text')),
            default => throw new RuntimeException("{$path} is no case of a content coding"),
        };
    }

    /** What a case below `percent/text/` asks: a text decoded strictly, or where it is refused. */
    private static function percent(string $path, Input $input): mixed
    {
        $text = $input->text('text');

        return str_starts_with($path, 'percent/text/')
            ? self::decoded($text)
            : throw new RuntimeException("{$path} is no case of percent-encoding");
    }

    /** @return string|array{kind: string, at: int} */
    private static function decoded(string $text): string|array
    {
        try {
            return Percent::decodeText($text);
        } catch (PercentError $refused) {
            return ['kind' => $refused->kind(), 'at' => $refused->at];
        }
    }

    /**
     * What a case below `proxy/` answers: the client a request came from, as the proxies the caller
     * trusts name it, or the headers a proxy passes on.
     */
    /** @return array<mixed> */
    private static function proxy(string $path, Input $input): array
    {
        if (str_starts_with($path, 'proxy/end-to-end/')) {
            return self::pairs(Proxy::endToEnd(self::headers($input)));
        }
        $client = Proxy::client(
            Address::read($input->text('peer')),
            self::headers($input),
            Forwarding::from($input->text('field')),
            array_map(Range::read(...), $input->texts('trusted')),
        );

        return ['address' => (string) $client->address, 'proto' => $client->proto, 'host' => $client->host];
    }

    /**
     * What a case below `range/` answers: a `Range` or a `Content-Range` read, or how a whole
     * answers a request's. A position is its decimal digits.
     */
    /** @return array<string, mixed> */
    private static function range(string $path, Input $input): array
    {
        if (str_starts_with($path, 'range/read/')) {
            $ranges = ByteRanges::read($input->text('field'));

            return [
                'ranges' => array_map(static fn(ByteRange $range): array => [
                    'first' => $range->first,
                    'last' => $range->last,
                    'suffix' => $range->suffix,
                ], $ranges->ranges),
                'written' => $ranges->written,
            ];
        }
        if (str_starts_with($path, 'range/content/')) {
            return self::contentRange(ContentRange::read($input->text('field')));
        }
        if (!str_starts_with($path, 'range/answer/')) {
            throw new RuntimeException("{$path} is no case of a range");
        }
        $answer = ByteRanges::answering(
            Method::from($input->text('method')),
            self::headers($input),
            $input->text('length'),
        );
        $part = $answer->status === 206 ? $answer->contentRange?->part : null;

        return [
            'status' => $answer->status,
            'content_range' => $answer->contentRange?->written,
            'part' => $part === null ? null : [...self::part($part), 'length' => $part->length],
        ];
    }

    /** @return array<string, ?string> */
    private static function contentRange(ContentRange $range): array
    {
        return [...self::part($range->part), 'complete' => $range->complete, 'written' => $range->written];
    }

    /** @return array{first: ?string, last: ?string} */
    private static function part(?Part $part): array
    {
        return ['first' => $part?->first, 'last' => $part?->last];
    }

    /** @return array<string, mixed> */
    private static function dictionary(string $field): array
    {
        try {
            $members = Structured::dictionary($field);
        } catch (StructuredError $refused) {
            return ['malformed' => $refused->at];
        }
        $listed = [];
        foreach ($members as $key => $member) {
            $listed[] = [(string) $key, self::member($member)];
        }

        return ['members' => $listed];
    }

    /** @return array<string, mixed> */
    private static function member(Item|InnerList $member): array
    {
        return $member instanceof InnerList
            ? [
                'inner' => array_map(self::item(...), $member->items),
                'parameters' => self::parameters($member->parameters),
            ]
            : self::item($member);
    }

    /** @return array<string, mixed> */
    private static function item(Item $item): array
    {
        return ['item' => self::bare($item->bare), 'parameters' => self::parameters($item->parameters)];
    }

    /**
     * @param array<string, Bare> $parameters
     *
     * @return list<array{string, array<string, mixed>}>
     */
    private static function parameters(array $parameters): array
    {
        $listed = [];
        foreach ($parameters as $key => $bare) {
            $listed[] = [(string) $key, self::bare($bare)];
        }

        return $listed;
    }

    /** @return array<string, mixed> */
    private static function bare(Bare $bare): array
    {
        return [$bare->kind => match ($bare->kind) {
            'decimal' => $bare->thousandths(),
            'bytes' => self::octets($bare->value()),
            default => $bare->value(),
        }];
    }

    /** @return array<string, mixed> */
    private static function target(string $text, QueryReading $query): array
    {
        try {
            $target = Target::read($text, query: $query);
        } catch (TargetError $refused) {
            return ['kind' => $refused->kind(), 'at' => $refused->at];
        }

        return [
            'path' => $target->path(),
            'query' => $target->query()?->expose(),
            'segments' => $target->segments(),
            'pairs' => array_map(
                static fn(array $pair): array => [$pair[0], $pair[1]?->expose()],
                $target->pairs(),
            ),
        ];
    }

    /**
     * What a case below `template/` asks: a template's parameters, what each path matched, or the
     * path or URL a template fills.
     */
    private static function template(string $path, Input $input): mixed
    {
        // What a case gives beside the template is read before the template is, which may be refused.
        $paths = $input->texts('paths');
        $values = self::textMap($input->any('values'));
        $base = $input->maybe('base');
        $template = new PathTemplate($input->text('template'));

        return match (true) {
            str_starts_with($path, 'template/check/') => ['parameters' => $template->parameters],
            str_starts_with($path, 'template/match/') => array_map(
                static function (string $path) use ($template): ?stdClass {
                    $matched = $template->matches($path);

                    return $matched === null ? null : (object) $matched;
                },
                $paths,
            ),
            str_starts_with($path, 'template/fill/') => $base === null
                ? $template->fill($values)
                : $template->under($base, $values),
            default => throw new RuntimeException("{$path} is no case of a template"),
        };
    }

    /** The headers of a case, received as a client reads them. */
    private static function headers(Input $input): Headers
    {
        return Headers::received(self::textPairs($input->list('headers')));
    }

    /**
     * @param list<array{string, Secret|SecretText}> $pairs
     *
     * @return list<array{string, string}>
     */
    private static function exposed(array $pairs): array
    {
        return array_map(static fn(array $pair): array => [$pair[0], $pair[1]->expose()], $pairs);
    }

    /**
     * @param list<mixed> $pairs
     *
     * @return list<array{string, string}>
     */
    private static function textPairs(array $pairs): array
    {
        return array_map(
            static fn(mixed $pair): array => \is_array($pair)
                && \is_string($pair[0] ?? null)
                && \is_string($pair[1] ?? null)
                ? [$pair[0], $pair[1]]
                : throw new RuntimeException('a pair of texts was expected'),
            $pairs,
        );
    }

    /** @return array<string, string> */
    private static function textMap(mixed $values): array
    {
        $map = [];
        foreach (\is_array($values) || $values instanceof stdClass ? (array) $values : [] as $name => $value) {
            $map[(string) $name] = \is_string($value) ? $value : throw new RuntimeException('a text was expected');
        }

        return $map;
    }

    /** @return list<mixed> each byte of `bytes`, as its number */
    private static function octets(int|float|string|bool $bytes): array
    {
        $octets = \is_string($bytes) ? unpack('C*', $bytes) : false;

        return $octets === false ? [] : array_values($octets);
    }

    /** @return list<array{string, string}> */
    private static function pairs(Headers $headers): array
    {
        return self::exposed($headers->pairs());
    }
}
