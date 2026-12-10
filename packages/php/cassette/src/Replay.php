<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Withholder;

/**
 * An {@see Http} that answers from a cassette.
 *
 * Each exchange answers once, and the first that matches and has not answered does, so a status
 * that is polled can change. With {@see Replay::inOrder()} only the next exchange may. A request
 * that matches none is refused, and the code under test may well carry on after that. So a test
 * ends with {@see Replay::finish()}.
 */
final class Replay implements Http
{
    private Matching $matching;

    private bool $repeating = false;

    private bool $inOrder = false;

    /** @var list<bool> which exchanges answered, by their place in the cassette */
    private array $answered;

    /** @var list<string> */
    private array $unmatched = [];

    /** A replay of `cassette`, strict: each exchange answers once, and each has to be asked for. */
    public function __construct(private readonly Cassette $cassette)
    {
        $this->matching = new Matching();
        $this->answered = array_fill(0, \count($cassette->exchanges), false);
    }

    /** The replay, taking for the same what `matching` does. */
    public function matching(Matching $matching): self
    {
        $this->matching = $matching;

        return $this;
    }

    /**
     * The replay, not strict: the last exchange that matches answers again, and none has to be
     * asked for. For a server that stands in for the real one, which does not know what it will
     * be asked.
     */
    public function repeating(): self
    {
        $this->repeating = true;

        return $this;
    }

    /**
     * The replay, holding to the order the exchanges were recorded in: a request is answered only
     * by the first exchange that has not answered, and with {@see Replay::repeating()} also by the
     * last that has. A request asked out of turn is refused as one the cassette holds no answer
     * to, and the exchange it skipped still waits. For a flow whose order is part of what is tested.
     */
    public function inOrder(): self
    {
        $this->inOrder = true;

        return $this;
    }

    /**
     * Answers as the cassette says.
     *
     * @throws HttpError where the cassette holds no answer to `request`, as {@see Unanswered::Refused},
     *                   or holds that nothing answered it
     */
    public function send(Sent $request): Response
    {
        $exchange = $this->answering($request) ?? throw new HttpError(
            Unanswered::Refused,
            $request->url(),
            'the cassette holds no answer to it',
        );
        $answer = $exchange->answer;
        if ($answer instanceof Unanswered) {
            throw new HttpError($answer, $request->url(), 'it was recorded as unanswered');
        }

        return new Response($answer->status, $answer->headers(), $answer->body()->bytes());
    }

    /**
     * Whether each request was one the cassette holds, and each exchange was asked for.
     *
     * @throws Strayed with each request and each exchange that was not, without their credentials
     */
    public function finish(): void
    {
        $unused = [];
        foreach ($this->cassette->exchanges as $index => $exchange) {
            if (!$this->answered[$index] && !$this->repeating) {
                $unused[] = [$index, $exchange->request->shown()];
            }
        }
        if ($unused !== [] || $this->unmatched !== []) {
            throw new Strayed($this->unmatched, $unused);
        }
    }

    /** The exchange that answers `request`. */
    private function answering(Sent $request): ?Exchange
    {
        $found = $this->inOrder ? $this->next($request) : $this->any($request);
        if ($found === null) {
            $this->unmatched[] = "{$request->method} " . Withholder::standard()->withoutCredentials($request->url());
        }

        return $found;
    }

    /** The first exchange that matches and has not answered, or the last that matches when exchanges repeat. */
    private function any(Sent $request): ?Exchange
    {
        $last = null;
        foreach ($this->cassette->exchanges as $index => $exchange) {
            if (!$this->matching->matches($exchange->request, $request)) {
                continue;
            }
            if (!$this->answered[$index]) {
                $this->answered[$index] = true;

                return $exchange;
            }
            $last = $this->repeating ? $exchange : null;
        }

        return $last;
    }

    /**
     * The next exchange, if it matches, or the one before it when exchanges repeat. Exchanges
     * answer in turn, so the next is the first that has not answered.
     */
    private function next(Sent $request): ?Exchange
    {
        $before = null;
        foreach ($this->cassette->exchanges as $index => $exchange) {
            if ($this->answered[$index]) {
                $before = $exchange;

                continue;
            }
            if ($this->matching->matches($exchange->request, $request)) {
                $this->answered[$index] = true;

                return $exchange;
            }

            break;
        }

        return $this->repeating && $before !== null && $this->matching->matches($before->request, $request)
            ? $before
            : null;
    }
}
