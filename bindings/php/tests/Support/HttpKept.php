<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\CacheControl;
use Lunarlight\Http\CacheControlError;
use Lunarlight\Http\CacheDirective;
use Lunarlight\Http\Conditions;
use Lunarlight\Http\EntityTag;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Revision;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Http\` answer the vectors of how long an answer is kept, the
 * version a server has and a request's conditions, as the crate's own runner answers them.
 */
final class HttpKept
{
    /** The kinds of case answered here, by how a case's name starts. */
    private const array KINDS = ['cache-control/', 'entity-tag/', 'conditions/'];

    /** Whether `case` is of one of {@see self::KINDS}. */
    public static function answers(string $case): bool
    {
        return array_any(self::KINDS, static fn(string $kind): bool => str_starts_with($case, $kind));
    }

    /**
     * What the case `case` answers, as the vector holds it.
     *
     * @return array<string, mixed>
     */
    public static function answer(string $case, Input $input): array
    {
        try {
            return ['ok' => match (\dirname($case)) {
                'cache-control/write' => self::written($input),
                'cache-control/read' => CacheControl::read($input->text('value'))?->write(),
                'cache-control/unshared' => CacheControl::read($input->text('value'))?->unshared()->write(),
                'entity-tag/read' => self::tag($input->text('text')),
                'entity-tag/sha256' => EntityTag::ofSha256(self::bytes($input->text('hex')))->written,
                'conditions/weigh' => self::conditions($input)->weigh(self::revision($input))->value,
                'conditions/part' => self::conditions($input)->letsAPartOf(self::known($input)),
                'conditions/written' => self::known($input)->write(),
                'conditions/kept' => self::keeps($input),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (CacheControlError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The value of the `Cache-Control` of the directives a case writes. */
    private static function written(Input $input): string
    {
        return CacheControl::of(array_map(self::directive(...), $input->list('directives')))->write();
    }

    /** The directive a case writes: its name, or its name and its seconds. */
    private static function directive(mixed $written): CacheDirective
    {
        [$name, $seconds] = \is_array($written) ? array_values($written) + [null, null] : [$written, null];
        if (\is_int($seconds)) {
            return match ($name) {
                'max-age' => CacheDirective::maxAge($seconds),
                's-maxage' => CacheDirective::sharedMaxAge($seconds),
                'stale-while-revalidate' => CacheDirective::staleWhileRevalidate($seconds),
                'stale-if-error' => CacheDirective::staleIfError($seconds),
                default => throw new RuntimeException('no directive of a time is named so'),
            };
        }

        return match ($name) {
            'public' => CacheDirective::public(),
            'private' => CacheDirective::private(),
            'no-store' => CacheDirective::noStore(),
            'no-cache' => CacheDirective::noCache(),
            'no-transform' => CacheDirective::noTransform(),
            'must-revalidate' => CacheDirective::mustRevalidate(),
            'proxy-revalidate' => CacheDirective::proxyRevalidate(),
            'must-understand' => CacheDirective::mustUnderstand(),
            'immutable' => CacheDirective::immutable(),
            default => throw new RuntimeException('no directive is named so'),
        };
    }

    /** @return array{weak: bool, written: string}|null the tag `text` is */
    private static function tag(string $text): ?array
    {
        $tag = EntityTag::read($text);

        return $tag === null ? null : ['weak' => $tag->weak, 'written' => $tag->written];
    }

    /** The conditions of the request a case writes. */
    private static function conditions(Input $input): Conditions
    {
        $headers = array_map(
            static fn(mixed $pair): array => \is_array($pair) && \is_string($pair[0] ?? null)
                && \is_string($pair[1] ?? null)
                ? [$pair[0], $pair[1]]
                : throw new RuntimeException('a header is a name and a value'),
            $input->list('headers'),
        );

        return Conditions::read($input->text('method'), Headers::received($headers));
    }

    /** The version a case writes, or null where there is none. */
    private static function revision(Input $input): ?Revision
    {
        if ($input->any('revision') === null) {
            return null;
        }
        $written = $input->object('revision');
        $revision = Revision::untold();
        if ($written->has('tag')) {
            $tag = EntityTag::read($written->text('tag')) ?? throw new RuntimeException('a tag of a version');
            $revision = $revision->tagged($tag);
        }

        return $written->has('modified') ? $revision->modified($written->number('modified')) : $revision;
    }

    /** The version a case writes, which it does. */
    private static function known(Input $input): Revision
    {
        return self::revision($input) ?? throw new RuntimeException('the case writes a version');
    }

    /** @return list<string> the headers of a case's `200` that its `304` carries */
    private static function keeps(Input $input): array
    {
        $tagged = $input->any('tagged') === true;
        $kept = array_filter(
            $input->texts('names'),
            static fn(string $name): bool => Conditions::notModifiedKeeps($name, $tagged),
        );

        return array_values($kept);
    }

    /** The bytes the hexadecimal `text` writes. */
    private static function bytes(string $text): string
    {
        $bytes = hex2bin($text);

        return $bytes === false ? throw new RuntimeException('a digest in hexadecimal') : $bytes;
    }
}
