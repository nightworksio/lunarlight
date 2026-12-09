<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

/**
 * How soon a push service delivers a message (RFC 8030, section 5.3): a device that saves its
 * battery takes a message of low urgency later.
 */
enum Urgency: string
{
    /** On power and Wi-Fi: an advertisement. */
    case VeryLow = 'very-low';

    /** On power or Wi-Fi: a topic's update. */
    case Low = 'low';

    /** On neither, nor low on battery: a chat message. What a push service takes where none is said. */
    case Normal = 'normal';

    /** Even low on battery: an incoming call. */
    case High = 'high';

    /** Its name, as the `Urgency` header writes it. */
    public function name(): string
    {
        return $this->value;
    }
}
