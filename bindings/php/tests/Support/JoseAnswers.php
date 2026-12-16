<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Limits;
use RuntimeException;
use stdClass;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `jwk-set/` and `jwk-write/`, as
 * the crate's own runner answers them: each member of a set is read or passed over, and a member
 * passed over that names itself is one the set skips.
 */
final class JoseAnswers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['jwk-set/', 'jwk-write/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'jwk-set/') => self::set($input),
            str_starts_with($case, 'jwk-write/') => JwkSet::of(array_map(
                static fn(mixed $key): Jwk => Jwk::read(self::json($key)),
                $input->list('keys'),
            ))->toJson(),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * The keys of `jwk-set/`'s set that were read, and the id of each member passed over, or null
     * where it wrote none as text.
     *
     * @return array{keys: list<array{id: ?string, kind: string}>, skipped: list<?string>}
     */
    private static function set(Input $input): array
    {
        $set = $input->has('set') ? self::json($input->any('set')) : $input->text('text');
        $limits = null;
        if ($input->has('limits')) {
            $within = $input->object('limits');
            $limits = new Limits()->bytes($within->number('bytes'))->keys($within->number('keys'));
        }
        $read = JwkSet::read($set, $limits);
        $members = $input->has('set') ? self::members($input->any('set')) : [];
        $skipped = [];
        foreach ($members as $member) {
            $id = $member instanceof stdClass && \is_string($member->kid ?? null) ? $member->kid : null;
            try {
                Jwk::read(self::json($member));
            } catch (KeyError) {
                $skipped[] = $id;
                \assert($id === null || $read->find($id) !== null || $read->skips($id), "{$id} is skipped");
            }
        }
        \assert(\count($skipped) === $read->skipped(), 'each member is read or passed over');

        return [
            'keys' => array_map(
                static fn(Jwk $key): array => ['id' => $key->id(), 'kind' => $key->kind()->value],
                $read->keys(),
            ),
            'skipped' => $skipped,
        ];
    }

    /**
     * The members of a set's `keys`, where it is an object with a list of them.
     *
     * @return list<mixed>
     */
    private static function members(mixed $set): array
    {
        $keys = $set instanceof stdClass ? $set->keys ?? null : null;

        return \is_array($keys) ? array_values($keys) : [];
    }

    /** `value` as compact JSON, as the crate's runner writes it to be measured. */
    private static function json(mixed $value): string
    {
        return json_encode(
            $value,
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION,
        );
    }
}
