<?php

declare(strict_types=1);

namespace Lunarlight\Token\Tests;

use Lunarlight\Token\Expect;
use Lunarlight\Token\Format;
use Lunarlight\Token\Hash;
use Lunarlight\Token\Keys;
use Lunarlight\Token\Kind;
use Lunarlight\Token\Token;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
    public function testTheBoundsOfTheFormAreTheCrates(): void
    {
        self::assertSame(
            [
                'ED25519_BYTES' => Format::ED25519_BYTES,
                'FEWEST_KEY_BYTES' => Keys::FEWEST_KEY_BYTES,
                'HASH_PREFIX' => Hash::PREFIX,
                'HMAC_BYTES' => Format::HMAC_BYTES,
                'LABEL' => Format::LABEL,
                'LEEWAY' => Expect::LEEWAY,
                'MOST_LIFE' => Format::MOST_LIFE,
                'MOST_NAME_BYTES' => Format::MOST_NAME_BYTES,
                'MOST_SECOND' => Format::MOST_SECOND,
                'MOST_SUBJECT_BYTES' => Format::MOST_SUBJECT_BYTES,
                'MOST_TOKEN_BYTES' => Format::MOST_TOKEN_BYTES,
                'NONCE_BYTES' => Format::NONCE_BYTES,
                'RANDOM_BYTES' => Token::RANDOM_BYTES,
                'VERSION' => Format::TOKEN_VERSION,
                'VERSION_PREFIX' => Format::VERSION_PREFIX,
            ],
            array_diff_key(Tables::of('token'), ['KINDS' => true]),
        );
    }

    /** Each kind in the order Rust declares them, saying word for word what it says, and refusing as it does. */
    public function testAKindHasTheSameNameSaysTheSameAndRefusesTheSame(): void
    {
        self::assertSame(
            Tables::of('token')['KINDS'] ?? null,
            array_map(static fn(Kind $kind): array => [$kind->value, $kind->says(), $kind->refused()], Kind::cases()),
        );
    }
}
