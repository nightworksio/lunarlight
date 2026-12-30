<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use RuntimeException;

/**
 * A client a component is handed as a callable: it answers the one request it was scripted to
 * answer, once, and refuses every other by throwing, as a request nothing answered; one scripted
 * to answer nothing refuses that one too, as a request that timed out. It keeps each request it is
 * sent, so a test sees whether anybody was asked, and what.
 */
final class Scripted
{
    /** @var list<Request> */
    public array $sent = [];

    private function __construct(
        private readonly ?Method $method,
        private readonly ?string $url,
        private ?Response $answer,
    ) {
    }

    /** A client that answers nothing it is sent. */
    public static function nothing(): self
    {
        return new self(null, null, null);
    }

    /** A client that answers `answer` to the first `method` of `url`, or nothing where it is `null`. */
    public static function answering(Method $method, string $url, ?Response $answer): self
    {
        return new self($method, $url, $answer);
    }

    /** The answer to `request`, which it keeps. */
    public function __invoke(Request $request): Response
    {
        $this->sent[] = $request;
        $answer = $this->answer;
        if ($answer === null || $request->method !== $this->method || $request->url()->expose() !== $this->url) {
            throw new RuntimeException("nothing answered a {$request->method->value}");
        }
        $this->answer = null;

        return $answer;
    }

    /** Whether it was sent anything. */
    public function asked(): bool
    {
        return $this->sent !== [];
    }
}
