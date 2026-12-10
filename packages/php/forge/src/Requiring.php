<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Forge\Internal\Read;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use Lunarlight\Json\Node;
use SensitiveParameter;

/**
 * The flow that reads what a branch requires: null where the forge has no such repository or
 * branch, or shows none to the token.
 *
 * GitHub's branch protection is read with the branch, and its rulesets' rules after it, and the
 * checks either requires are together what is required. GitLab requires a pipeline to succeed,
 * where its project says so, of a merge request into any branch. Forgejo names the checks its
 * branch protection requires with the branch.
 *
 * @implements Flow<?Required>
 */
final class Requiring implements Flow
{
    /** The stage at which the branch is read. */
    private const string BRANCH = 'branch';

    /** The stage at which GitHub's rules of the branch are listed. */
    private const string RULES = 'rules';

    /** The stage at which GitLab's project is read. */
    private const string PROJECT = 'project';

    /** @var self::BRANCH|self::RULES|self::PROJECT */
    private string $stage = self::BRANCH;

    /** @var list<string> */
    private array $checks = [];

    /**
     * The names in {@see Requiring::$checks}, so that a name is looked up in time that does not
     * grow with how many a forge lists.
     *
     * @var array<array-key, string>
     */
    private array $seen = [];

    /**
     * @param Listing<string> $rules
     *
     * @internal
     */
    public function __construct(
        private readonly Repository $repository,
        private readonly Request $branch,
        private readonly Listing $rules,
    ) {}

    /**
     * The checks one page of GitHub's rules of a branch requires, and how many rules it lists.
     *
     * @return array{list<string>, int}
     *
     * @internal
     */
    public static function rules(Forge $forge, #[SensitiveParameter] string $body): array
    {
        unset($forge);
        $rules = Read::items(Read::root($body));
        $checks = [];
        foreach ($rules as $node) {
            $members = Read::members($node, ['type', 'parameters']);
            if (Read::text($members, 'type') !== 'required_status_checks') {
                continue;
            }
            $parameters = Read::needed($members, 'parameters');
            $named = Read::needed(Read::members($parameters, ['required_status_checks']), 'required_status_checks');
            foreach (Read::items($named) as $check) {
                $checks[] = Read::text(Read::members($check, ['context']), 'context');
            }
        }

        return [$checks, \count($rules)];
    }

    public function start(): Request
    {
        $this->stage = self::BRANCH;
        $this->checks = [];
        $this->seen = [];

        return $this->branch;
    }

    /**
     * @throws ForgeError where the forge refuses, or answers what is too long or not a branch, a
     *                    project or a listing of rules
     */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        $forge = $this->repository->forge();
        $stage = $this->stage;
        $this->stage = self::BRANCH;
        if ($stage === self::RULES) {
            $listed = $this->rules->step($response);
            if ($listed instanceof Request) {
                $this->stage = self::RULES;

                return new Send($listed);
            }
            // A GitHub that keeps no rulesets has no such listing.
            $this->add($listed?->items() ?? []);

            return $this->done(false);
        }
        if ($stage === self::PROJECT) {
            $members = Read::members(Read::root(Answer::checked($forge, $response)), [
                'only_allow_merge_if_pipeline_succeeds',
            ]);

            return $this->done(Read::flag($members, 'only_allow_merge_if_pipeline_succeeds'));
        }
        if ($response->status === 404) {
            return new Done(null);
        }
        $body = Answer::checked($forge, $response);

        return match ($forge) {
            Forge::GitHub => $this->protected(Read::root($body)),
            Forge::GitLab => $this->project(),
            Forge::Forgejo => $this->forgejo(Read::root($body)),
        };
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return ?Required
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }

    /**
     * The checks GitHub's branch protection of the branch `root` describes requires, and then the
     * request for its rules.
     */
    private function protected(Node $root): Send
    {
        $protection = Read::maybe(Read::members($root, ['protection']), 'protection');
        $required = $protection === null
            ? null
            : Read::maybe(Read::members($protection, ['required_status_checks']), 'required_status_checks');
        if ($required !== null) {
            $members = Read::members($required, ['contexts', 'checks']);
            $this->add(Read::texts($members, 'contexts'));
            foreach (Read::listed($members, 'checks') as $check) {
                $this->add([Read::text(Read::members($check, ['context']), 'context')]);
            }
        }
        $this->stage = self::RULES;

        return new Send($this->rules->start());
    }

    /** The request for GitLab's project, which says whether every pipeline must succeed. */
    private function project(): Send
    {
        $this->stage = self::PROJECT;

        return new Send($this->repository->api()->request('GET', $this->repository->url()));
    }

    /**
     * What Forgejo's branch protection of the branch `root` describes requires.
     *
     * @return Done<?Required>
     */
    private function forgejo(Node $root): Done
    {
        $members = Read::members($root, ['enable_status_check', 'status_check_contexts']);
        $contexts = Read::maybe($members, 'status_check_contexts');
        if (Read::flag($members, 'enable_status_check')) {
            $this->add($contexts === null ? [] : Read::texts($members, 'status_check_contexts'));
        } elseif ($contexts !== null) {
            Read::texts($members, 'status_check_contexts');
        }

        return $this->done(false);
    }

    /**
     * `names` added to what is required, each that is not there yet, in the order the forge named
     * them.
     *
     * @param list<string> $names
     */
    private function add(#[SensitiveParameter] array $names): void
    {
        foreach ($names as $name) {
            if (!isset($this->seen[$name])) {
                $this->seen[$name] = $name;
                $this->checks[] = $name;
            }
        }
    }

    /**
     * What was found, every pipeline required to succeed where `pipeline`.
     *
     * @return Done<?Required>
     */
    private function done(bool $pipeline): Done
    {
        $checks = $this->checks;
        $this->checks = [];
        $this->seen = [];

        return new Done(new Required($checks, $pipeline));
    }
}
