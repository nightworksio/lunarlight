<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\ByteRanges;
use Lunarlight\Http\CallError;
use Lunarlight\Http\ContentRange;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Link;
use Lunarlight\Http\LinkError;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Method;
use Lunarlight\Http\NextPageError;
use Lunarlight\Http\PartError;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Http\UnconnectedKind;
use Lunarlight\Http\WrittenLink;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Http\` answer the vectors of what a client reads of a response
 * and how a request goes: a wait a response asks for, the limit it names, the length it announces,
 * its links and the page after, a call to a JSON API, how a request went unanswered, and the part a
 * response sent, as the crate's own runner answers them.
 */
final class HttpAnswers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = [
        'announced/',
        'call/',
        'link/',
        'next/',
        'range/received/',
        'rate-limit/',
        'refusal/',
        'retry-after/',
        'unanswered/',
    ];

    /** Whether `case` is of one of {@see self::KINDS}. */
    public static function answers(string $case): bool
    {
        return array_filter(self::KINDS, static fn(string $kind): bool => str_starts_with($case, $kind)) !== [];
    }

    /**
     * What the case `case` of one of {@see self::KINDS} answers, as the vector holds it.
     *
     * @return array<string, mixed>
     */
    public static function answer(string $case, Input $input): array
    {
        return match (true) {
            str_starts_with($case, 'announced/') => ['ok' => self::number(self::response($input)->announcedLength())],
            str_starts_with($case, 'call/') => self::call($case, $input),
            str_starts_with($case, 'link/') => self::links($input),
            str_starts_with($case, 'next/') => self::next($input),
            str_starts_with($case, 'range/received/') => self::received($input),
            str_starts_with($case, 'rate-limit/') => self::rateLimit($input),
            str_starts_with($case, 'refusal/') => ['ok' => self::response($input)->refusal()?->value],
            str_starts_with($case, 'retry-after/') => ['ok' => self::response($input, 429)->retryAfter()],
            str_starts_with($case, 'unanswered/') => self::unanswered($case, $input),
            default => throw new RuntimeException("{$case} is no case answered here"),
        };
    }

    /**
     * `digits` as the case writes a length: a number where PHP's integers hold it, and its digits
     * past them.
     */
    private static function number(?string $digits): int|string|null
    {
        return $digits !== null && (string) (int) $digits === $digits ? (int) $digits : $digits;
    }

    /** The response of a case: its status, or `status` where it names none, and its headers. */
    private static function response(Input $input, int $status = 200): Response
    {
        return new Response($input->has('status') ? $input->number('status') : $status, self::headers($input));
    }

    /** @return array{ok: array{limited: bool, wait: ?int}} */
    private static function rateLimit(Input $input): array
    {
        $response = self::response($input);

        return ['ok' => ['limited' => $response->rateLimited(), 'wait' => $response->rateLimitWait()]];
    }

    /**
     * Each link of a response's `Link` fields, read as the case says.
     *
     * @return array<string, mixed>
     */
    private static function links(Input $input): array
    {
        $response = self::response($input);
        try {
            return ['ok' => match ($input->maybe('reading')) {
                null => array_map(self::link(...), $response->links()),
                'lenient' => array_map(self::link(...), $response->linksLenient()),
                'as_written' => array_map(self::link(...), $response->linksAsWritten()),
                default => throw new RuntimeException('no such reading of a link'),
            }];
        } catch (LinkError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** @return array<string, mixed> */
    private static function link(Link|WrittenLink $link): array
    {
        return [
            'target' => ($link instanceof Link ? $link->target() : $link->targetUnchecked())->expose(),
            'relations' => $link->relations,
            'parameters' => self::exposed($link->parameters()),
        ];
    }

    /**
     * The next page a response names, resolved against the page, or why it is not followed.
     *
     * @return array<string, mixed>
     */
    private static function next(Input $input): array
    {
        $response = self::response($input);
        $page = $input->text('page');
        if ($input->maybe('reading') === 'as_written') {
            try {
                $next = $response->nextPageAsWritten($page);
            } catch (LinkError $refused) {
                return ['error' => $refused->kind()];
            }
            $link = $next?->link();

            return ['ok' => $link === null ? $next?->url()?->expose() : [
                'untaken' => $next?->untaken?->value,
                'target' => $link->targetUnchecked()->expose(),
                'origin' => $next?->origin,
            ]];
        }
        try {
            return ['ok' => $response->nextPage($page)?->expose()];
        } catch (NextPageError $refused) {
            $origin = $refused->origin;

            return ['error' => $refused->kind(), ...($origin === null ? [] : ['origin' => $origin])];
        }
    }

    /**
     * The part a response sent, held to the one range the case asked for.
     *
     * @return array<string, mixed>
     */
    private static function received(Input $input): array
    {
        $asked = $input->maybe('asked');
        $range = $asked === null ? null : ByteRanges::read("bytes={$asked}")->ranges[0];
        try {
            $part = self::response($input)->received($range);
        } catch (PartError $refused) {
            return ['error' => $refused->kind()];
        }

        return ['ok' => $part === null ? 'whole' : self::content($part)];
    }

    /** @return array<string, ?string> */
    private static function content(ContentRange $range): array
    {
        return [
            'first' => $range->part?->first,
            'last' => $range->part?->last,
            'complete' => $range->complete,
            'written' => $range->written,
        ];
    }

    /**
     * What a case below `call/` asks: an answer's body read, a request made to send JSON, or one
     * refused for a header it was given.
     *
     * @return array<string, mixed>
     */
    private static function call(string $case, Input $input): array
    {
        if (str_starts_with($case, 'call/unsendable/')) {
            return self::unsendable($input);
        }
        if (str_starts_with($case, 'call/request/')) {
            $request = new Request(Method::Post, 'https://api.example/');
            foreach (self::pairs($input) as [$name, $value]) {
                $request = $request->header($name, SecretText::of($value));
            }
            $request = $request->json($input->text('body'));
            $refused = $request->headers()->unsendable();
            if ($refused !== null) {
                return ['error' => $refused->kind(), 'at' => $refused->at];
            }

            return ['ok' => [
                'headers' => self::exposed($request->headers()->pairs()),
                'body' => $request->payload()->expose(),
            ]];
        }
        $response = new Response(
            $input->number('status'),
            self::headers($input),
            $input->maybe('body'),
            $input->has('most_bytes') ? $input->number('most_bytes') : null,
        );
        try {
            $body = $response->jsonBody(MediaReading::from($input->maybe('reading') ?? 'strict'));
        } catch (CallError $refused) {
            return ['ok' => [
                'kind' => $refused->kind(),
                'status' => $refused->status,
                'said' => $refused->said,
                'most_bytes' => $refused->most,
            ]];
        }

        return ['ok' => ['body' => $body->expose()]];
    }

    /**
     * The refusal of the first header given that cannot be written, which names the secret the
     * fault is in, and the error the request goes unanswered with.
     *
     * @return array<string, mixed>
     */
    private static function unsendable(Input $input): array
    {
        $request = new Request(Method::Get, $input->text('url'));
        foreach (self::pairs($input) as [$name, $value]) {
            $request = $request->header($name, SecretText::of($value));
        }
        $name = $input->text('name');
        $before = $input->text('text');
        $value = $input->text('value');
        $named = $input->maybe('named');
        $secret = $named === null ? new Secret($value) : new Secret($value, $named);
        $request = $request->header($name, SecretText::of($before)->andSecret($secret));
        $fault = $request->headers()->unsendable();
        $error = $request->unsendable();
        if ($fault === null || $error === null) {
            return ['ok' => $fault === null && $error === null ? null : 'a fault and no error, or the other'];
        }

        return ['ok' => [
            'kind' => $fault->kind(),
            'at' => $fault->at,
            'secret' => $fault->secret,
            'says' => $fault->getMessage(),
            'reason' => $error->unanswered === UnansweredKind::Unsendable ? $error->reason : 'not unsendable',
        ]];
    }

    /**
     * What a way to go unanswered says, or the error it makes.
     *
     * @return array<string, mixed>
     */
    private static function unanswered(string $case, Input $input): array
    {
        $kind = UnansweredKind::from($input->text('kind'));
        if (str_starts_with($case, 'unanswered/kind/')) {
            return ['ok' => [
                'unsent' => $kind->unsent(),
                'refused_before_sending' => $kind->refusedBeforeSending(),
                'connected' => $kind->connected(),
            ]];
        }
        $url = $input->text('url');
        $reason = $input->text('reason');
        $why = $input->maybe('unconnected');
        $error = $why === null
            ? HttpError::of($kind, $url, $reason)
            : HttpError::unconnecting($url, UnconnectedKind::from($why), $reason);
        $error = $error->after($input->number('attempts'));

        return ['ok' => [
            'kind' => $error->kind(),
            'url' => $error->url,
            'reason' => $error->reason,
            'attempts' => $error->attempts,
            'connected' => $error->connected,
            'unconnected' => $error->unconnected()?->value,
        ]];
    }

    /** The headers of a case, received as a client reads them. */
    private static function headers(Input $input): Headers
    {
        return Headers::received(self::pairs($input));
    }

    /** @return list<array{string, string}> each name and value of the case's headers */
    private static function pairs(Input $input): array
    {
        return array_map(
            static fn(mixed $pair): array => \is_array($pair)
                && \is_string($pair[0] ?? null)
                && \is_string($pair[1] ?? null)
                ? [$pair[0], $pair[1]]
                : throw new RuntimeException('a pair of texts was expected'),
            $input->list('headers'),
        );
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
}
