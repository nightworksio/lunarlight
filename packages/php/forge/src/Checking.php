<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use SensitiveParameter;

/**
 * The flow that reads every check of a commit: on GitHub its check runs and then its statuses, each
 * a listing of its own; elsewhere its statuses. It finds null where the forge has no such
 * repository or commit, or shows none to the token.
 *
 * @implements Flow<?Listed<Check>>
 */
final class Checking implements Flow
{
    private bool $onRuns = false;

    /** @var list<Check> */
    private array $found = [];

    private bool $whole = true;

    /**
     * @param ?Listing<Check> $runs GitHub's check runs, where they are listed
     * @param Listing<Check> $statuses
     *
     * @internal
     */
    public function __construct(private readonly ?Listing $runs, private readonly Listing $statuses) {}

    public function start(): Request
    {
        $this->found = [];
        $this->whole = true;
        $this->onRuns = $this->runs !== null;

        return ($this->runs ?? $this->statuses)->start();
    }

    /**
     * @throws ForgeError as each listing is refused: where the forge refuses a page, answers one
     *                    that is too long or not a listing, or names a next page that cannot be
     *                    read or is outside its API
     */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        $list = $this->onRuns && $this->runs !== null ? $this->runs : $this->statuses;
        $listed = $list->step($response);
        if ($listed instanceof Request) {
            return new Send($listed);
        }
        if ($listed === null) {
            // The first listing says whether there is such a commit; the statuses after GitHub's
            // check runs answering that there are none of it list nothing.
            if ($this->onRuns || $this->runs === null) {
                return new Done(null);
            }
        } else {
            $this->whole = $this->whole && $listed->whole();
            $this->found = [...$this->found, ...$listed->items()];
        }
        if ($this->onRuns) {
            $this->onRuns = false;

            return new Send($this->statuses->start());
        }

        return new Done(new Listed($this->found, $this->whole));
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return ?Listed<Check>
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }
}
