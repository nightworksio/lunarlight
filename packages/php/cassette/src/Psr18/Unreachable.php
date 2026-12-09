<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Psr18;

use Lunarlight\Http\HttpError;
use Lunarlight\Http\Unanswered;
use Psr\Http\Client\NetworkExceptionInterface;
use Psr\Http\Message\RequestInterface;
use RuntimeException;

/**
 * Nothing answered a request: the cassette holds no answer to it, or holds that nothing
 * answered. PSR-18 calls that a failure of the network, which is what the code under test
 * would have met.
 *
 * Its message is the reason of the {@see HttpError}, which says nothing of the request. What
 * came before that is not kept: where a recorder asked a real server, it may be that
 * client's own error, which quotes what it could not reach.
 */
final class Unreachable extends RuntimeException implements NetworkExceptionInterface
{
    /** How it failed, as the cassette holds it. */
    public readonly Unanswered $kind;

    public function __construct(private readonly RequestInterface $request, HttpError $error)
    {
        $this->kind = $error->unanswered;
        parent::__construct($error->reason);
    }

    public function getRequest(): RequestInterface
    {
        return $this->request;
    }
}
