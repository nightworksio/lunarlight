<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\Authorization;
use Lunarlight\Http\Bare;
use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\CallError;
use Lunarlight\Http\CookieError;
use Lunarlight\Http\Cookies;
use Lunarlight\Http\HeaderError;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\IdempotencyKeyError;
use Lunarlight\Http\InnerList;
use Lunarlight\Http\Item;
use Lunarlight\Http\Jar;
use Lunarlight\Http\JarError;
use Lunarlight\Http\Link;
use Lunarlight\Http\LinkError;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\MediaType;
use Lunarlight\Http\Percent;
use Lunarlight\Http\PercentError;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Reference;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\SameSite;
use Lunarlight\Http\Scope;
use Lunarlight\Http\SetCookie;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use Lunarlight\Http\Target;
use Lunarlight\Http\TargetError;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;

/**
 * Each vector of `vectors/http/date/`, `retry-after/`, `structured/dictionary/`, `host/`,
 * `resolve/`, `base/`, `rate-limit/`, `link/`, `percent/`, `media/`, `cookie/`, `idempotency/`,
 * `unanswered/`, `call/`, `authorization/read/` and `target/`, answered as the Rust crate's
 * `tests/vectors.rs` describes them. The rest of the crate is Rust's alone, and so is
 * `authorization/write/`, the `Basic` value a client sends, which this package does not write.
 *
 * The links read leniently, `link/lenient/`, and as they are written, `link/as-written/`, are
 * passed over: this package reads links strictly alone, and the extension carries no `http`, so no
 * PHP engine does. So is a URL's host and port read alone, `base/authority/`, which this package
 * does not read apart from a base. So are the waits whose seconds only a reading exactly as they are
 * written answers, which this package reads through a float. So is the length a response announces
 * for its body, `announced/`, which this package does not read. So are a token or a key written
 * into a header, `credential/`, which this package writes as it is given, held only to the rule
 * every header is, and the next page of a listing, `next/`, which this package does not read: the
 * PHP forge resolves its own next page. So is the way to go unanswered no client sends a request,
 * `unanswered/error/unsendable`, which this package's `Unanswered` does not name: the extension
 * takes its place. So is what each way to go unanswered says, `unanswered/kind/`, which asks
 * whether a request was refused before it left, a question this package does not answer.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'http';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'link/lenient/',
        'link/as-written/',
        'base/authority/',
        'rate-limit/reset-fraction-as-written',
        'rate-limit/429-reset-a-double-would-hold-a-millisecond-short',
        'retry-after/a-part-of-a-nanosecond-is-a-whole-one',
        'retry-after/a-fraction-a-double-would-hold-a-millisecond-short',
        'retry-after/the-longest-a-millisecond-can-count',
        'announced/',
        'credential/',
        'next/',
        'unanswered/kind/',
        'unanswered/error/unsendable',
    ];

    /** The vector that is answered, which says what kind of answer a host name's or a base's case wants. */
    private string $case = '';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            parent::vectors(),
            static fn(string $case): bool => str_starts_with($case, 'date/')
                || str_starts_with($case, 'retry-after/')
                || str_starts_with($case, 'structured/dictionary/')
                || str_starts_with($case, 'host/')
                || str_starts_with($case, 'resolve/')
                || str_starts_with($case, 'base/')
                || str_starts_with($case, 'rate-limit/')
                || str_starts_with($case, 'link/')
                || str_starts_with($case, 'percent/')
                || str_starts_with($case, 'media/')
                || str_starts_with($case, 'cookie/')
                || str_starts_with($case, 'idempotency/')
                || str_starts_with($case, 'unanswered/')
                || str_starts_with($case, 'call/')
                || str_starts_with($case, 'authorization/read/')
                || str_starts_with($case, 'target/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = $path;
        parent::testTheVectorIsAnswered($path);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        if (str_contains($this->case, '/http/base/')) {
            return $this->base($input);
        }
        if (str_contains($this->case, '/http/rate-limit/')) {
            $response = new Response($input->number('status'), self::headers($input), '');
            $wait = $response->rateLimitWait();

            return ['ok' => ['limited' => $response->rateLimited(), 'wait' => self::millis($wait)]];
        }
        if (str_contains($this->case, '/http/link/')) {
            return self::links(new Response(200, self::headers($input), ''));
        }
        if (str_contains($this->case, '/http/target/')) {
            try {
                $target = Target::read($input->text('target'));
            } catch (TargetError $refused) {
                return ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]];
            }

            return ['ok' => [
                'path' => $target->path(),
                'query' => $target->query(),
                'segments' => $target->segments(),
                'pairs' => $target->pairs(),
            ]];
        }
        if (str_contains($this->case, '/http/authorization/')) {
            $read = Authorization::read(self::headers($input));
            $basic = $read?->basic();

            return ['ok' => $read === null ? null : [
                'scheme' => $read->scheme(),
                'token68' => $read->token68()?->expose(),
                'parameters' => array_map(
                    static fn(array $parameter): array => [$parameter[0], $parameter[1]->expose()],
                    $read->parameters(),
                ),
                'bearer' => $read->bearer()?->expose(),
                'basic' => $basic === null ? null : [$basic[0]->expose(), $basic[1]->expose()],
            ]];
        }
        if (str_contains($this->case, '/http/call/')) {
            return $this->call($input);
        }
        if (str_contains($this->case, '/http/unanswered/')) {
            $kind = Unanswered::from($input->text('kind'));
            if (str_contains($this->case, '/unanswered/kind/')) {
                return ['ok' => ['unsent' => $kind->unsent(), 'connected' => $kind->connected()]];
            }
            $error = new HttpError($kind, $input->text('url'), $input->text('reason'), $input->number('attempts'));

            return ['ok' => [
                'kind' => $error->kind,
                'url' => $error->url,
                'reason' => $error->reason,
                'attempts' => $error->attempts,
                'connected' => $error->connected(),
            ]];
        }
        if (str_contains($this->case, '/http/idempotency/')) {
            return $this->idempotency($input);
        }
        if (str_contains($this->case, '/http/cookie/')) {
            return $this->cookie($input);
        }
        if (str_contains($this->case, '/http/media/')) {
            $media = MediaType::read($input->text('text'), self::reading($input));

            return ['ok' => $media === null ? null : [
                'essence' => $media->essence(),
                'type' => $media->type(),
                'subtype' => $media->subtype(),
                'suffix' => $media->suffix(),
                'json' => $media->isJson(),
                'xml' => $media->isXml(),
                'parameters' => $media->parameters(),
                'written' => $media->written(),
            ]];
        }
        if (str_contains($this->case, '/http/percent/')) {
            return $this->percent($input);
        }
        if ($input->has('name')) {
            return $this->host($input);
        }
        if ($input->has('reference')) {
            return ['ok' => Reference::resolve($input->text('base'), $input->text('reference'))];
        }
        if ($input->has('text')) {
            return ['ok' => HttpDate::seconds($input->text('text'))];
        }
        if ($input->has('headers')) {
            return ['ok' => self::millis(Headers::retryAfter(self::headers($input)))];
        }
        try {
            $members = Structured::dictionary($input->text('field'));
        } catch (StructuredError $error) {
            return ['ok' => ['malformed' => $error->at]];
        }
        $shown = [];
        foreach ($members as $key => $member) {
            $shown[] = [(string) $key, self::member($member)];
        }

        return ['ok' => ['members' => $shown]];
    }

    /**
     * The answer to a vector below `host/`: what the name reads as, the fault it is refused for,
     * whether it names the same host as another, or which special-use name it is under.
     *
     * @return array<string, mixed>
     */
    private function host(Input $input): array
    {
        $text = $input->text('name');
        if (str_contains($this->case, '/host/special/')) {
            return ['ok' => [
                'special_use' => HostName::specialUseOf($text),
                'customary' => HostName::customaryOf($text),
            ]];
        }
        if (str_contains($this->case, '/host/same/')) {
            return ['ok' => HostName::of($text)->same(HostName::of($input->text('other')))];
        }
        try {
            $name = HostName::of($text);
        } catch (HostNameError $refused) {
            return str_contains($this->case, '/host/refused/')
                ? ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]]
                : ['error' => $refused->kind];
        }
        self::assertStringContainsString('/host/read/', $this->case);

        return ['ok' => ['folded' => $name->folded(), 'rooted' => $name->rooted(), 'labels' => $name->labels()]];
    }

    /**
     * The answer to a vector below `base/`: what a text reads as under a policy for plain `http`,
     * whether a URL is below a base, or how an origin is written.
     *
     * @return array<string, mixed>
     */
    private function base(Input $input): array
    {
        if (str_contains($this->case, '/base/origin/')) {
            return ['ok' => Base::originOf($input->text('url'))];
        }
        if (str_contains($this->case, '/base/below/')) {
            return ['ok' => Base::new($input->text('base'), Plain::Allowed)->holds($input->text('url'))];
        }
        self::assertStringContainsString('/base/read/', $this->case);
        $text = $input->text('text');
        $plain = match ($written = $input->text('plain')) {
            'refused' => Plain::Refused,
            'loopback' => Plain::Loopback,
            'allowed' => Plain::Allowed,
            default => self::fail("no such plain: {$written}"),
        };
        try {
            $base = $input->any('endpoint') === true ? Base::endpoint($text, $plain) : Base::new($text, $plain);
        } catch (BaseError $refused) {
            return ['error' => $refused->kind];
        }

        return ['ok' => ['origin' => $base->origin(), 'path' => $base->path(), 'query' => $base->query()]];
    }

    /**
     * The answer to a vector below `call/`: the body of an answer to a JSON call, or why it is
     * refused, or the headers of a request that sends JSON, or why a header it is given is refused.
     *
     * @return array<string, mixed>
     */
    private function call(Input $input): array
    {
        $headers = self::headers($input);
        if (str_contains($this->case, '/call/request/')) {
            $carried = array_map(
                static fn(array $header): array => [$header[0], SecretText::of($header[1])],
                $headers,
            );
            $body = $input->text('body');
            try {
                $request = (new Request('POST', 'https://api.example/', $carried))->json($body);
            } catch (HeaderError $refused) {
                return ['error' => $refused->kind, 'at' => $refused->at];
            }

            return ['ok' => [
                'headers' => array_map(
                    static fn(array $header): array => [$header[0], $header[1]->expose()],
                    $request->headers,
                ),
                'body' => $request->body(),
            ]];
        }
        self::assertStringContainsString('/call/answer/', $this->case);
        $body = $input->any('body');
        self::assertTrue($body === null || \is_string($body));
        try {
            $response = new Response($input->number('status'), $headers, $body);

            return ['ok' => ['body' => $response->jsonBody(self::reading($input))]];
        } catch (CallError $refused) {
            return ['ok' => ['kind' => $refused->kind, 'status' => $refused->status, 'said' => $refused->said]];
        }
    }

    /**
     * The answer to a vector below `idempotency/`: a key checked, made from random bytes, or read.
     *
     * @return array<string, mixed>
     */
    private function idempotency(Input $input): array
    {
        if (str_contains($this->case, '/idempotency/random/')) {
            return ['ok' => IdempotencyKey::fromRandom((string) hex2bin($input->text('hex')))->asString()];
        }
        if (str_contains($this->case, '/idempotency/read/')) {
            return ['ok' => IdempotencyKey::read(self::headers($input))?->asString()];
        }
        self::assertStringContainsString('/idempotency/new/', $this->case);
        try {
            return ['ok' => IdempotencyKey::new($input->text('key'))->asString()];
        } catch (IdempotencyKeyError $refused) {
            return ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]];
        }
    }

    /**
     * The answer to a vector below `cookie/`: a `Set-Cookie` read, a `Cookie` header read, a cookie
     * written or a `Cookie` header written.
     *
     * @return array<string, mixed>
     */
    private function cookie(Input $input): array
    {
        if (str_contains($this->case, '/cookie/jar/')) {
            return ['ok' => self::jar($input)];
        }
        if (str_contains($this->case, '/cookie/set/')) {
            $cookie = SetCookie::parse($input->text('text'));

            return ['ok' => $cookie === null ? null : [
                'name' => $cookie->name(),
                'value' => $cookie->value()->expose(),
                'expires' => $cookie->expiresAt(),
                'max_age' => $cookie->maxAgeSeconds(),
                'domain' => $cookie->domainNamed(),
                'path' => $cookie->pathNamed(),
                'secure' => $cookie->isSecure(),
                'http_only' => $cookie->isHttpOnly(),
                'same_site' => $cookie->sameSiteNamed()?->value,
            ]];
        }
        if (str_contains($this->case, '/cookie/header/')) {
            return ['ok' => array_map(
                static fn(array $pair): array => [$pair[0], $pair[1]->expose()],
                Cookies::read($input->text('text')),
            )];
        }
        try {
            if (str_contains($this->case, '/cookie/pairs/')) {
                $pairs = [];
                foreach ($input->list('pairs') as $pair) {
                    self::assertIsArray($pair);
                    [$name, $value] = $pair;
                    self::assertIsString($name);
                    self::assertIsString($value);
                    $pairs[] = [$name, Secret::of($value)];
                }

                return ['ok' => Cookies::header($pairs)->expose()];
            }
            self::assertStringContainsString('/cookie/write/', $this->case);

            return ['ok' => self::written($input)->header()->expose()];
        } catch (CookieError $refused) {
            return ['error' => $refused->kind];
        }
    }

    /**
     * What each step of a case below `cookie/jar/` came to: what was kept, or the header sent.
     *
     * @return list<mixed>
     */
    private static function jar(Input $input): array
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $jar = (new Jar($clock))
            ->scope(Scope::from($input->maybe('scope') ?? 'origin'))
            ->limits(
                $input->has('per_key') ? $input->number('per_key') : Jar::PER_KEY,
                $input->has('total') ? $input->number('total') : Jar::TOTAL,
            )
            ->publicSuffixes($input->texts('public_suffixes'));
        $answers = [];
        foreach ($input->objects('steps') as $step) {
            $clock->set(new DateTimeImmutable('@' . $step->number('at')));
            $url = $step->text('url');
            if (!$step->has('set')) {
                $answers[] = $jar->header($url)?->expose();
                continue;
            }
            $kept = [];
            foreach ($step->texts('set') as $text) {
                $cookie = SetCookie::parse($text);
                self::assertNotNull($cookie, 'each reads as a cookie');
                try {
                    $jar->set($url, $cookie);
                    $kept[] = 'kept';
                } catch (JarError $refused) {
                    $kept[] = $refused->kind;
                }
            }
            $answers[] = $kept;
        }

        return $answers;
    }

    /** The cookie a case of `cookie/write/` names. */
    private static function written(Input $input): SetCookie
    {
        $cookie = SetCookie::new($input->text('name'), Secret::of($input->text('value')));
        if ($input->has('expires')) {
            $cookie = $cookie->expires($input->number('expires'));
        }
        if ($input->has('max_age')) {
            $cookie = $cookie->maxAge($input->number('max_age'));
        }
        $domain = $input->maybe('domain');
        $cookie = $domain === null ? $cookie : $cookie->domain($domain);
        $path = $input->maybe('path');
        $cookie = $path === null ? $cookie : $cookie->path($path);
        $cookie = $input->has('secure') && $input->any('secure') === true ? $cookie->secure() : $cookie;
        $cookie = $input->has('http_only') && $input->any('http_only') === true ? $cookie->httpOnly() : $cookie;
        $sameSite = $input->maybe('same_site');

        return $sameSite === null ? $cookie : $cookie->sameSite(SameSite::from($sameSite));
    }

    /**
     * The answer to a vector below `percent/`: a text encoded, decoded leniently into its bytes, or
     * decoded strictly into text or refused.
     *
     * @return array<string, mixed>
     */
    private function percent(Input $input): array
    {
        $text = $input->text('text');
        if (str_contains($this->case, '/percent/encode/')) {
            $base = $input->has('form') && $input->any('form') === true ? Percent::FORM : Percent::UNRESERVED;

            return ['ok' => Percent::encode($text, $input->maybe('kept') ?? '', $base)];
        }
        if (str_contains($this->case, '/percent/form/')) {
            return ['ok' => Percent::form($text)];
        }
        if (str_contains($this->case, '/percent/decode/')) {
            return ['ok' => array_map(\ord(...), str_split(Percent::decode($text)))];
        }
        self::assertStringContainsString('/percent/text/', $this->case);
        try {
            return ['ok' => Percent::decodeText($text)];
        } catch (PercentError $refused) {
            return ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]];
        }
    }

    /**
     * The answer to a vector below `link/`: each link of the response, its target, its relations
     * and its parameters, or why they could not be read.
     *
     * @return array<string, mixed>
     */
    private static function links(Response $response): array
    {
        try {
            $links = $response->links();
        } catch (LinkError $refused) {
            return ['error' => $refused->kind];
        }

        return ['ok' => array_map(static fn(Link $link): array => [
            'target' => $link->target()->expose(),
            'relations' => $link->relations(),
            'parameters' => array_map(
                static fn(array $parameter): array => [$parameter[0], $parameter[1]->expose()],
                $link->parameters(),
            ),
        ], $links)];
    }

    /**
     * The headers of a vector, each name and value.
     *
     * @return list<array{string, string}>
     */
    private static function headers(Input $input): array
    {
        $headers = [];
        foreach ($input->list('headers') as $pair) {
            self::assertIsArray($pair);
            [$name, $value] = $pair;
            self::assertIsString($name);
            self::assertIsString($value);
            $headers[] = [$name, $value];
        }

        return $headers;
    }

    /** A wait in seconds as a vector holds it: its whole milliseconds, as Rust's `Duration` counts them. */
    private static function millis(?float $wait): ?int
    {
        return $wait === null ? null : (int) floor(round($wait * 1e9) / 1e6);
    }

    /** @return array<string, mixed> */
    private static function member(Item|InnerList $member): array
    {
        return $member instanceof Item
            ? self::item($member)
            : [
                'inner' => array_map(self::item(...), $member->items),
                'parameters' => self::parameters($member->parameters),
            ];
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
        $shown = [];
        foreach ($parameters as $key => $bare) {
            $shown[] = [(string) $key, self::bare($bare)];
        }

        return $shown;
    }

    /** @return array<string, mixed> */
    private static function bare(Bare $bare): array
    {
        if ($bare->kind === 'bytes') {
            self::assertIsString($bare->value());

            return ['bytes' => array_map(\ord(...), str_split($bare->value()))];
        }

        return [$bare->kind => $bare->value()];
    }

    /** How the vector says a media type is read: strictly where it says nothing. */
    private static function reading(Input $input): MediaReading
    {
        return MediaReading::from($input->maybe('reading') ?? 'strict');
    }
}
