<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Crypto\Encoding;
use Lunarlight\Http\Percent;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/encoding/` the extension has a function for, answered by its classes
 * as the crate's own runner answers it. A case's kind is the two directories its path begins with;
 * the shapes are written at the head of `crates/lunarlight-encoding/tests/vectors.rs`. A reader that
 * refuses a text answers `null`.
 *
 * The extension writes and reads base64 in two spellings, the standard alphabet with padding and the
 * URL-safe one without, and hexadecimal written in lower case and read in either. A case that asks
 * for another spelling, bcrypt's own base64 among them, is the crate's to answer, and is passed over
 * by what it asks.
 */
final class EncodingVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'encoding';

    /**
     * The reading of base64 into a caller's buffer, which PHP has no form of: a string is a value,
     * not a buffer a caller lends. And the lenient reader, which the extension's own readers of a
     * text nobody here wrote call, and no class hands on.
     */
    protected const array PASSED_OVER = [
        'base64/decode-into/',
        'base64/lenient/',
    ];

    /** @return array<string, array{string}> */
    public static function vectors(): array
    {
        return array_filter(
            parent::vectors(),
            static fn(array $case): bool => self::carried(Vector::read($case[0])->input),
        );
    }

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return ['ok' => match (true) {
            str_starts_with($case, 'base64/encode/') => self::base64($input),
            str_starts_with($case, 'base64/decode/') => self::fromBase64($input),
            str_starts_with($case, 'hex/encode/') => self::hex($input),
            str_starts_with($case, 'hex/decode/') => self::fromHex($input),
            str_starts_with($case, 'percent/encode/') => Percent::encode(
                $input->text('text'),
                $input->maybe('kept') ?? '',
                $input->any('form') === true,
            ),
            str_starts_with($case, 'percent/form/') => Percent::form($input->text('text')),
            str_starts_with($case, 'percent/decode/') => self::octets(Percent::decode($input->text('text'))),
            default => throw new RuntimeException("{$case} is no kind of case this runner knows"),
        }];
    }

    /**
     * Whether the extension has a function for the spelling `input` asks for: base64 in the standard
     * alphabet with padding or in the URL-safe one without, and hexadecimal written in lower case
     * and read in either.
     */
    private static function carried(Input $input): bool
    {
        return ($input->any('url') === true) === ($input->any('unpadded') === true)
            && $input->any('bcrypt') !== true
            && $input->any('upper') !== true
            && $input->any('lower') !== true;
    }

    private static function base64(Input $input): string
    {
        $bytes = Decoded::hex($input->text('hex'));
        $input->any('unpadded');

        return $input->any('url') === true ? Encoding::base64url($bytes) : Encoding::base64($bytes);
    }

    private static function fromBase64(Input $input): ?string
    {
        $text = $input->text('text');
        $input->any('unpadded');
        $bytes = $input->any('url') === true ? Encoding::fromBase64url($text) : Encoding::fromBase64($text);

        return $bytes === null ? null : bin2hex($bytes);
    }

    private static function hex(Input $input): string
    {
        $input->any('upper');

        return Encoding::hex(Decoded::base64($input->text('base64')));
    }

    private static function fromHex(Input $input): ?string
    {
        $input->any('lower');
        $bytes = Encoding::fromHex($input->text('text'));

        return $bytes === null ? null : base64_encode($bytes);
    }

    /** @return list<mixed> each byte of `bytes`, as its number */
    private static function octets(string $bytes): array
    {
        $octets = unpack('C*', $bytes);

        return $octets === false ? [] : array_values($octets);
    }
}
