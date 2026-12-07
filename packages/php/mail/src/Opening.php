<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

/** How a connection to a server is secured. */
enum Opening
{
    /** TLS from the first byte, before the server greets. */
    case Tls;

    /** In the clear, upgraded in place by STARTTLS (RFC 3207), which the dialogue requires the server to offer. */
    case StartTls;

    /**
     * In the clear throughout, as a relay on the local network is reached. No credential is sent
     * over it unless the dialogue is told it may be.
     */
    case Plain;

    /**
     * The port a server takes it on where none is named: 465 for TLS from the first byte, 587 for
     * submission upgraded in place (RFC 8314 §3.3, RFC 6409 §3.1), and 25 for a plain session.
     */
    public function port(): int
    {
        return match ($this) {
            self::Tls => 465,
            self::StartTls => 587,
            self::Plain => 25,
        };
    }
}
