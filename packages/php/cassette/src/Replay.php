<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Problem\Withholder;

/**
 * An {@see Http} that answers from a cassette.
 *
 * Each exchange answers once, and the first that matches and has not answered does, so a status
 * that is polled can change. A request that matches none is refused, and the code under test may
 * well carry on after that. So a test ends with {@see Replay::finish()}.
 */
final class Replay implements Http
{
    private Matching $matching;

    private bool $repeating = false;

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
     * Answers as the cassette says.
     *
     * @throws Unanswered where the cassette holds no answer to `request`, as {@see Failure::Refused},
     *                    or holds that nothing answered it
     */
    public function send(Sent $request): Received
    {
        $exchange = $this->answering($request) ?? throw new Unanswered(
            Failure::Refused,
            'the cassette holds no answer to it',
        );
        $answer = $exchange->answer;
        if ($answer instanceof Failure) {
            throw new Unanswered($answer, 'it was recorded as unanswered');
        }

        return new Received($answer->status, $answer->headers(), $answer->body()->bytes());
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
        if ($last === null) {
            $this->unmatched[] = "{$request->method} " . Withholder::standard()->withoutCredentials($request->url());
        }

        return $last;
    }
}
