<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

/** What kind of {@see Step} a dialogue asks for. */
enum Next
{
    /** Read more of what the server sends, and hand it to {@see Dialogue::receive()}. */
    case Receive;

    /** Write {@see Step::$line}, then read what the server sends and hand it to {@see Dialogue::receive()}. */
    case Send;

    /**
     * Begin TLS on the connection, in place, checking the server's certificate for its host, and
     * then call {@see Dialogue::secured()}. Nothing more is read before TLS begins.
     */
    case StartTls;

    /**
     * The dialogue is over: write {@see Dialogue::QUIT}, read its reply if it is wanted, whatever
     * it is, and close the connection. It ends with the server's last reply to what was asked
     * ({@see Step::$reply}), or why it was refused ({@see Step::$error}).
     */
    case Quit;
}
