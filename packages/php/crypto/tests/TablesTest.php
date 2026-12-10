<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\Limits;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/**
 * The limits a caller is given where it sets none, the length of an ML-DSA key and the largest DER
 * tag number are the Rust crate's, so the two cannot drift.
 */
final class TablesTest extends TestCase
{
    public function testTheDefaultLimitsAreTheRustCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('crypto')['JWK_LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'keys' => $limits->mostKeys()],
        );
    }

    public function testAnMlDsaKeyIsAsLongAndATagNumberAsLargeAsTheRustCrateReadsThem(): void
    {
        self::assertSame(
            Tables::of('crypto')['ML_DSA_LENGTHS'] ?? null,
            [
                'ml_dsa_44' => PublicKey::ML_DSA_44_LENGTH,
                'ml_dsa_65' => PublicKey::ML_DSA_65_LENGTH,
                'ml_dsa_87' => PublicKey::ML_DSA_87_LENGTH,
            ],
        );
        self::assertSame(Tables::of('crypto')['MOST_TAG_NUMBER'] ?? null, Der::MOST_TAG_NUMBER);
    }
}
