<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

/** What a vendor proved with a delivery. */
enum Proof: string
{
    /** The vendor signed the body: it wrote what the delivery says. */
    case Signed = 'signed';

    /**
     * A credential came with the delivery, and nothing signs its body. Anyone who has seen the
     * credential can say anything with it, so what the body says is asked of the vendor before
     * it is acted on.
     */
    case Presented = 'presented';
}
