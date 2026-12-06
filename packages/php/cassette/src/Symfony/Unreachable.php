<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Symfony;

use Lunarlight\Cassette\Failure;
use Lunarlight\Cassette\Unanswered;
use Symfony\Component\HttpClient\Exception\TransportException;

/**
 * Nothing answered a request: the cassette holds no answer to it, or holds that nothing
 * answered. It is Symfony's `TransportException`, which is what the code under test would
 * have met.
 *
 * Its message is the one of {@see Unanswered}, which says nothing of the request. What
 * came before that is not kept: where a recorder asked a real server, it may be that
 * client's own error, which quotes what it could not reach.
 */
final class Unreachable extends TransportException
{
    /** How it failed, as the cassette holds it. */
    public readonly Failure $kind;

    public function __construct(Unanswered $unanswered)
    {
        $this->kind = $unanswered->kind;
        parent::__construct($unanswered->getMessage());
    }
}
