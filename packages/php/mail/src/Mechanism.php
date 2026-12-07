<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

/** A SASL mechanism the dialogue signs in by, as `AUTH` and `EHLO` name it. */
enum Mechanism: string
{
    /** `PLAIN` (RFC 4616), the user name and the password in the first line. */
    case Plain = 'PLAIN';

    /** `LOGIN`, the user name and the password each when the server asks. */
    case Login = 'LOGIN';

    /** `XOAUTH2`, the user name and an OAuth 2.0 access token, as Google's and Microsoft's servers take them. */
    case Xoauth2 = 'XOAUTH2';
}
