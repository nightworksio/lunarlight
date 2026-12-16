<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Crypto\Bucket;
use Lunarlight\Crypto\Digest;
use Lunarlight\Crypto\Encoding;
use Lunarlight\Crypto\Framing;
use Lunarlight\Crypto\Hash;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Parts;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/crypto/` the extension carries, answered by its classes as the crate's
 * own runner answers it. A case's kind is the directories its path begins with; the shapes are
 * written at the head of `crates/lunarlight-crypto/tests/vectors.rs`. Bytes are base64 unless a
 * vector says hex, and a refusal is its kind's name.
 */
final class CryptoVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crypto';

    /** The kinds of case the classes of this build do not answer yet. */
    protected const array PASSED_OVER = [
        'agree/',
        'agreement-public/',
        'algorithm/',
        'box-open/',
        'box-public/',
        'box-seal/',
        'claims/',
        'coded-open/',
        'coded-read/',
        'coded-seal/',
        'cose-key/',
        'der/',
        'der-tag/',
        'der-write/',
        'drawn/',
        'ecdsa/',
        'jwk-set/',
        'jwk-write/',
        'jws/',
        'jwt/',
        'key/',
        'open/',
        'password/',
        'pem/',
        'pkcs12/',
        'push-open/',
        'push-seal/',
        'seal/',
        'sign/',
        'vapid/',
        'verify/',
        'x509/',
        'x5c/',
    ];

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'hash/') => self::hashed($input),
                str_starts_with($case, 'hmac/') => self::hmac($input),
                str_starts_with($case, 'hmac-holds/') => self::hmacHolds($input),
                str_starts_with($case, 'digest/') => self::written(self::digest($input)),
                str_starts_with($case, 'parts/') => self::written(self::parts($input)),
                str_starts_with($case, 'bucket/') => Bucket::of(
                    $input->text('experiment'),
                    $input->text('subject'),
                    $input->number('count'),
                ),
                str_starts_with($case, 'rollout/') => Bucket::rollout(
                    $input->text('name'),
                    $input->text('subject'),
                    $input->number('percent'),
                ),
                str_starts_with($case, 'base64/encode/') => Encoding::base64(self::unhex($input->text('hex'))),
                str_starts_with($case, 'base64/decode/') => self::hexOrNull(Encoding::fromBase64($input->text('text'))),
                str_starts_with($case, 'hex/encode/') => Encoding::hex(self::bytes($input->text('base64'))),
                str_starts_with($case, 'hex/decode/') => self::base64OrNull(Encoding::fromHex($input->text('text'))),
                str_starts_with($case, 'hex/lower/') => Encoding::isLowerHex($input->text('text')),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (KeyError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The digest of `hash/`, by the hash it names in its case alone, or null where none has the name. */
    private static function hashed(Input $input): ?string
    {
        $hash = Hash::tryFrom($input->text('hash'));
        $message = self::message($input);

        return $hash === null ? null : bin2hex($hash->digest($message));
    }

    /** The HMAC of `hmac/`, cut to `length` bytes where the vector says so. */
    private static function hmac(Input $input): string
    {
        [$hash, $key, $message] = self::keyed($input);
        $tag = $key->hmac($hash, $message);
        if (\strlen($tag) !== $hash->length()) {
            throw new RuntimeException("an HMAC over {$hash->value} is {$hash->length()} bytes");
        }
        $length = $input->any('length');

        return bin2hex(\is_int($length) ? substr($tag, 0, $length) : $tag);
    }

    /** Whether the tag of `hmac-holds/` is the HMAC. */
    private static function hmacHolds(Input $input): bool
    {
        $tag = self::unhex($input->text('tag'));
        [$hash, $key, $message] = self::keyed($input);

        return $key->hmacHolds($hash, $message, $tag);
    }

    /**
     * The hash, the key and the message of `hmac/` and `hmac-holds/`.
     *
     * @return array{Hash, SharedKey, string}
     */
    private static function keyed(Input $input): array
    {
        $hash = Hash::from($input->text('hash'));
        $message = self::message($input);

        return [$hash, new SharedKey(self::unhex($input->text('key'))), $message];
    }

    /** The digest of `digest/`, of bytes in hex or of a text's bytes. */
    private static function digest(Input $input): Digest
    {
        return Digest::of(self::message($input));
    }

    /** The digest of `parts/`, under its tag or none. */
    private static function parts(Input $input): Digest
    {
        $framing = Framing::from($input->text('framing'));
        $tag = $input->maybe('tag');
        $parts = $tag === null ? Parts::untagged($framing) : new Parts($framing, $tag);
        foreach ($input->texts('parts') as $part) {
            $parts->part($part);
        }

        return $parts->digest();
    }

    /**
     * A digest as `parts/` and `digest/` write one, whole and half.
     *
     * @return array{hex: string, half: string}
     */
    private static function written(Digest $digest): array
    {
        return ['hex' => $digest->hex(), 'half' => $digest->halfHex()];
    }

    /** The bytes a vector hands over: `hex`, or the bytes of `text`. */
    private static function message(Input $input): string
    {
        return $input->has('hex') ? self::unhex($input->text('hex')) : $input->text('text');
    }

    private static function hexOrNull(?string $bytes): ?string
    {
        return $bytes === null ? null : bin2hex($bytes);
    }

    private static function base64OrNull(?string $bytes): ?string
    {
        return $bytes === null ? null : base64_encode($bytes);
    }

    private static function unhex(string $hex): string
    {
        $bytes = hex2bin($hex);

        return $bytes === false ? throw new RuntimeException("{$hex} is no hex") : $bytes;
    }

    private static function bytes(string $base64): string
    {
        $bytes = base64_decode($base64, true);

        return $bytes === false ? throw new RuntimeException("{$base64} is no base64") : $bytes;
    }
}
