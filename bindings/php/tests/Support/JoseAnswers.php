<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Claims;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\Jws;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Limits;
use RuntimeException;
use stdClass;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `jwk-set/`, `jwk-write/`, `jws/`,
 * `claims/` and `jwt/`, as the crate's own runner answers them: each member of a set is read or passed over,
 * and a member passed over that names itself is one the set skips; every token a case that is not
 * checked accepts is its key's signature, which is checked too.
 */
final class JoseAnswers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['jwk-set/', 'jwk-write/', 'jws/', 'claims/', 'jwt/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'jwk-set/') => self::set($input),
            str_starts_with($case, 'jwk-write/') => JwkSet::of(array_map(
                static fn(mixed $key): Jwk => Jwk::read(self::json($key)),
                $input->list('keys'),
            ))->toJson(),
            str_starts_with($case, 'jws/') => self::token($input),
            str_starts_with($case, 'claims/') => (object) Compact::read($input->text('token'))->unverifiedClaims(),
            str_starts_with($case, 'jwt/') => self::jwt($input),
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
     * The algorithm, the key and the payload of `jws/`'s token, checked as it says.
     *
     * @return array{algorithm: ?string, key: array{id: ?string, kind: string}, payload: string}
     */
    private static function token(Input $input): array
    {
        $checked = $input->any('verify') === true;
        $accepted = array_map(KeyAnswers::algorithm(...), $input->texts('accepted'));
        $keys = JwkSet::read(self::json($input->any('jwks')));
        $most = $input->has('most') ? $input->number('most') : Jws::MOST_COMPACT_BYTES;
        $token = Compact::read($input->text('token'), $most);
        $algorithm = $token->algorithm($accepted);
        $key = $token->key($keys, $algorithm);
        if ($checked) {
            $token->verify($algorithm, $key);
        } else {
            try {
                $token->verify($algorithm, $key);
            } catch (JwsError $refused) {
                throw new RuntimeException("the token is its key's signature: {$refused->kind()}");
            }
        }

        return [
            'algorithm' => $algorithm->jws(),
            'key' => ['id' => $key->id(), 'kind' => $key->kind()->value],
            'payload' => base64_encode($token->payload()),
        ];
    }

    /**
     * The header and the claims of `jwt/`, as they are written.
     *
     * @return array{header: ?string, claims: ?string}
     */
    private static function jwt(Input $input): array
    {
        $claims = new Claims();
        foreach ($input->list('claims') as $claim) {
            \assert(\is_array($claim) && \is_string($claim[0]) && (\is_string($claim[1]) || \is_int($claim[1])));
            [$name, $value] = $claim;
            $claims = \is_string($value) ? $claims->text($name, $value) : $claims->number($name, $value);
        }

        return [
            'header' => Jws::jwtHeader(
                KeyAnswers::algorithm($input->text('algorithm')),
                $input->maybe('key_id'),
                $input->maybe('typ'),
            ),
            'claims' => $claims->written()?->expose(),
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
