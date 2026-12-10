<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/** A public key read from a `COSE_Key`, with the algorithm it is for and the bytes it was read from. */
final readonly class CoseKey
{
    /**
     * @param PublicKey $key the key
     * @param Algorithm $algorithm the algorithm the key is for, which fits it
     * @param int $length the bytes the key was read from, from the start of what was handed
     *                    over: where what follows it begins
     */
    public function __construct(public PublicKey $key, public Algorithm $algorithm, public int $length) {}
}
