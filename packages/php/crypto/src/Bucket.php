<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;
use ValueError;

/**
 * A stable bucket for a subject in an experiment, and a percentage rollout, the same as the Rust
 * crate's and the TypeScript package's for the same names, with no modulo bias.
 *
 * The bucket is read from the digest of the experiment's name and the subject, framed
 * {@see Framing::BigEndian} under the tag `lunarlight-crypto/bucket/1`, so it is the same every
 * time it is asked, on the server and at the edge, with nothing kept. A rollout's place is read
 * the same way under `lunarlight-crypto/rollout/1`, so a rollout and an experiment that share a
 * name are independent. Variants of different weights are buckets of their total weight, each
 * variant the run of buckets its weight is.
 */
final class Bucket
{
    private const string BUCKET_TAG = 'lunarlight-crypto/bucket/1';

    private const string ROLLOUT_TAG = 'lunarlight-crypto/rollout/1';

    /** The bucket of `subject` in `experiment`, from 0 to `count` - 1, `count` from 1 to 2^32 - 1. */
    public static function of(
        #[SensitiveParameter]
        string $experiment,
        #[SensitiveParameter]
        string $subject,
        int $count,
    ): int {
        return new Parts(Framing::BigEndian, self::BUCKET_TAG)
            ->part($experiment)
            ->part($subject)
            ->digest()
            ->bucket($count);
    }

    /**
     * Whether `subject` is among the `percent` of subjects the rollout `name` reaches: none at 0,
     * every one at 100 and above. A subject that is in at one share is in at every share above it.
     */
    public static function rollout(string $name, #[SensitiveParameter] string $subject, int $percent): bool
    {
        if ($percent < 0) {
            throw new ValueError("a share is a percent from 0, not {$percent}");
        }
        $place = new Parts(Framing::BigEndian, self::ROLLOUT_TAG)
            ->part($name)
            ->part($subject)
            ->digest()
            ->bucket(100);

        return $place < $percent;
    }
}
