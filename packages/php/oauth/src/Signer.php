<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Crypto\Algorithm;
use SensitiveParameter;

/**
 * What signs an {@see Assertion}: the port the Rust crate signs through, with the key held by the
 * signer, so that a key kept in a key store never has to reach this process.
 *
 * {@see JwkSigner} signs with a JWK this process holds.
 */
interface Signer
{
    /**
     * The signature of `input` under `algorithm`, as JWS writes it: for ECDSA its two numbers
     * side by side, each as long as the curve's order.
     *
     * @throws Unsigned where it does not sign; anything else it throws is answered the same
     */
    public function sign(Algorithm $algorithm, #[SensitiveParameter] string $input): string;
}
