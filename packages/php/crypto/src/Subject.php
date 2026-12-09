<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/**
 * Whom a push service may contact about an application server: the `sub` of its VAPID token.
 *
 * RFC 8292 has it be a `mailto:` or an `https:` URI and lets a push service do without it, but
 * Apple's refuses a token without one, so a token always names it. It is held to the characters a
 * URI holds unencoded, so that the claims are the same bytes in every language.
 */
final readonly class Subject
{
    private function __construct(#[SensitiveParameter] public string $text) {}

    /**
     * The contact `text`: `mailto:` and a mailbox with an `@` that is neither first nor last, or
     * `https://` and a host, with no login, in at most {@see Vapid::MOST_SUBJECT_BYTES} bytes.
     *
     * @throws VapidError as `subject` where it is not one
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        $mailbox = str_starts_with($text, Vapid::MAILTO) ? substr($text, \strlen(Vapid::MAILTO)) : null;
        $at = $mailbox === null ? false : strpos($mailbox, '@');
        $addressed = $mailbox !== null && $at !== false && $at > 0 && $at + 1 < \strlen($mailbox);
        $site = str_starts_with($text, Vapid::HTTPS) && Vapid::host(substr($text, \strlen(Vapid::HTTPS))) !== null;
        if (\strlen($text) <= Vapid::MOST_SUBJECT_BYTES && Vapid::unencoded($text) && ($addressed || $site)) {
            return new self($text);
        }

        throw new VapidError(VapidReason::Subject);
    }
}
