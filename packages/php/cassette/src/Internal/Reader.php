<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Bytes\Base64;
use Lunarlight\Bytes\Lists;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Limits;
use Lunarlight\Cassette\Omission;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Unanswered;
use SensitiveParameter;
use stdClass;

/**
 * Reading a cassette, in the order the Rust crate reads it, so that a file with two faults is
 * refused for the same one.
 *
 * @internal
 */
final class Reader
{
    /** The highest version a file may say and be told apart by, as JavaScript reads a whole number. */
    private const int HIGHEST = 9_007_199_254_740_991;

    /** The last time the Rust reader takes, in whole seconds. */
    private const string LATEST = '9999-12-30T22:00:00Z';

    /**
     * The exchanges `json` holds, and when they were recorded, where it is within `limits`.
     * Fields it does not know are passed over, as the format asks.
     *
     * @return array{list<Exchange>, ?DateTimeImmutable}
     *
     * @throws ReadError where `json` is no cassette of {@see Cassette::VERSION}
     */
    public static function read(#[SensitiveParameter] string $json, Limits $limits): array
    {
        if (\strlen($json) > $limits->mostBytes()) {
            throw ReadError::tooLong($limits->mostBytes());
        }
        $document = Json::decoded($json) ?? throw ReadError::notJson();
        $value = $document[0];
        $version = $value instanceof stdClass && property_exists($value, 'version')
            ? At::whole($value->version, self::HIGHEST)
            : null;
        if ($version !== Cassette::VERSION) {
            throw ReadError::version($version);
        }
        $file = new At($value, '');
        $recordedAt = $file->optional('recorded_at')?->text('a time in UTC and whole seconds', self::time(...));

        return [$file->field('exchanges')->list(self::exchange(...)), $recordedAt];
    }

    /** `time` as the format writes it, in whole seconds of UTC. */
    public static function written(DateTimeImmutable $time): string
    {
        return $time->setTimezone(new DateTimeZone('UTC'))->format('Y-m-d\TH:i:s\Z');
    }

    /** Whether `url` is absolute, with a host, and without a login, a fragment or a space. */
    public static function isAddress(#[SensitiveParameter] string $url): bool
    {
        $rest = match (true) {
            str_starts_with($url, 'https://') => substr($url, 8),
            str_starts_with($url, 'http://') => substr($url, 7),
            default => '',
        };
        $host = substr($rest, 0, strcspn($rest, '/?'));

        return $host !== '' && !str_contains($host, '@') && preg_match('/[\x00-\x20#]/', $rest) !== 1;
    }

    /** The time `text` names, where it is written as the format writes one. */
    private static function time(#[SensitiveParameter] string $text): ?DateTimeImmutable
    {
        if (preg_match('/\A\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z\z/', $text) !== 1 || $text > self::LATEST) {
            return null;
        }
        $time = DateTimeImmutable::createFromFormat('!Y-m-d\TH:i:s\Z', $text, new DateTimeZone('UTC'));

        return $time !== false && self::written($time) === $text ? $time : null;
    }

    private static function exchange(At $at): Exchange
    {
        $request = $at->field('request');
        $response = $at->optional('response');
        $failure = $at->optional('failure');
        $answer = match (true) {
            $response !== null && $failure === null => self::answered($response),
            $response === null && $failure !== null => $failure->name('a kind of failure', Unanswered::class),
            default => $at->wrong('a request with either a response or a failure'),
        };
        [$headers, $body] = self::message($request);
        $method = $request->field('method')->text('a method', self::method(...));
        $url = $request->field('url')->text(
            'an absolute URL without a login or a fragment',
            static fn(#[SensitiveParameter] string $url): ?string => self::isAddress($url) ? $url : null,
        );
        $latency = $at->optional('latency_ms')?->number('a number of milliseconds', 0xFFFF_FFFF);

        return new Exchange(new Asked($method, $url, $headers, $body), $answer, $latency);
    }

    private static function answered(At $response): Answered
    {
        $status = $response->field('status');
        $code = $status->number('a status code', 0xFFFF);
        if ($code < 200 || $code > 999) {
            $status->wrong('a final status code');
        }
        [$headers, $body] = self::message($response);

        return new Answered($code, $headers, $body);
    }

    private static function method(#[SensitiveParameter] string $text): ?string
    {
        return preg_match('/\A[A-Z][A-Z-]*\z/', $text) === 1 ? $text : null;
    }

    /**
     * The headers and the body of a request or a response, which have to fit.
     *
     * @return array{list<array{string, string}>, Body}
     */
    private static function message(At $at): array
    {
        $headers = $at->field('headers');
        $lines = $headers->list(
            static fn(At $line): array => $line->text('a header, as `Name: value`', self::header(...)),
        );
        [$body, $text] = self::body($at->field('body'));
        $empty = $body->bytes() === '';
        if (self::has($lines, 'content-length') && !$empty) {
            $headers->wrong('without `Content-Length`, which an empty body alone has');
        }
        if (self::has($lines, 'content-encoding') && $text && !$empty) {
            $headers->wrong('without `Content-Encoding`, which a text has not');
        }

        return [$lines, $body];
    }

    /**
     * Whether one of `lines` is the header `wanted`, its name in any case.
     *
     * @param list<array{string, string}> $lines
     */
    private static function has(#[SensitiveParameter] array $lines, #[SensitiveParameter] string $wanted): bool
    {
        $named = static fn(#[SensitiveParameter] string $name): bool => Text::sameName($name, $wanted);

        return Lists::any(array_column($lines, 0), $named);
    }

    /**
     * A header, as `Name: value`, where it is one a request or a response can carry, as RFC 9110
     * says ({@see Headers::malformed()}), and is not the `Transfer-Encoding` of a connection, which a
     * cassette never keeps. A byte past ASCII is taken: a server may answer one, and a recording keep
     * it.
     *
     * @return array{string, string}|null
     */
    private static function header(#[SensitiveParameter] string $line): ?array
    {
        $at = strpos($line, ': ');
        if ($at === false) {
            return null;
        }
        $name = substr($line, 0, $at);
        $value = substr($line, $at + 2);

        return Headers::malformed($name, $value) === null && !Text::sameName($name, 'transfer-encoding')
            ? [$name, $value]
            : null;
    }

    /**
     * The body, and whether it was written as text.
     *
     * @return array{Body, bool}
     */
    private static function body(At $at): array
    {
        $flag = $at->optional('scrubbed');
        if ($flag !== null && $flag->value !== true) {
            $flag->wrong('`true`');
        }
        $scrubbed = $flag !== null;
        $given = array_values(Lists::filter(
            ['text', 'base64', 'omitted'],
            static fn(#[SensitiveParameter] string $form): bool => $at->optional($form) !== null,
        ));
        if (\count($given) !== 1) {
            $at->wrong('a body in one of its forms: `text`, `base64` or `omitted`');
        }
        $held = $at->field($given[0]);

        return match ($given[0]) {
            'text' => [Body::of(implode('', $held->list(self::piece(...))), $scrubbed), true],
            'base64' => [Body::of($held->text('bytes in base64', self::base64(...)), $scrubbed), false],
            default => [Body::omitted($held->name('a reason to leave a body out', Omission::class)), false],
        };
    }

    private static function piece(At $piece): string
    {
        return $piece->text('a piece of text', static fn(
            #[SensitiveParameter]
            string $text,
        ): ?string => $text === '' ? null : $text);
    }

    private static function base64(#[SensitiveParameter] string $text): ?string
    {
        $bytes = Base64::decoded($text);

        return $bytes === '' ? null : $bytes;
    }
}
