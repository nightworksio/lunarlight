<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

/** Where in a dialogue a server answered, as an error names it. */
enum Stage: string
{
    /** The server's greeting, before anything was said. */
    case Greeting = 'greeting';

    /** `EHLO`. */
    case Hello = 'hello';

    /** `STARTTLS`. */
    case StartTls = 'starttls';

    /** `AUTH`, and each step of it. */
    case Auth = 'auth';

    /** `MAIL FROM`. */
    case Mail = 'mail';

    /** `RCPT TO`. */
    case Recipient = 'recipient';

    /** `DATA`. */
    case Data = 'data';

    /** The message, after `DATA`. */
    case Message = 'message';

    /** What was said, as a sentence names it. */
    public function said(): string
    {
        return match ($this) {
            self::Greeting => 'in its greeting',
            self::Hello => 'in its answer to EHLO',
            self::StartTls => 'in its answer to STARTTLS',
            self::Auth => 'in its answer to AUTH',
            self::Mail => 'in its answer to MAIL FROM',
            self::Recipient => 'in its answer to RCPT TO',
            self::Data => 'in its answer to DATA',
            self::Message => 'in its answer to the message',
        };
    }
}
