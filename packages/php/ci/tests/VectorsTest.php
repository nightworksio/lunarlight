<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Tests;

use LogicException;
use Lunarlight\Ci\Ask;
use Lunarlight\Ci\Asking;
use Lunarlight\Ci\IdToken;
use Lunarlight\Ci\IdTokenError;
use Lunarlight\Ci\Variables;
use Lunarlight\Ci\Workflow\ActionFile;
use Lunarlight\Ci\Workflow\Job;
use Lunarlight\Ci\Workflow\Permissions;
use Lunarlight\Ci\Workflow\Step;
use Lunarlight\Ci\Workflow\Trigger;
use Lunarlight\Ci\Workflow\Used;
use Lunarlight\Ci\Workflow\Uses;
use Lunarlight\Ci\Workflow\UsesError;
use Lunarlight\Ci\Workflow\Workflow;
use Lunarlight\Ci\Workflow\WorkflowError;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Lunarlight\Yaml\Options;
use Override;
use RuntimeException;

/**
 * The vectors of `vectors/ci/` this package carries, whose shapes are written at the head of
 * `crates/lunarlight-ci/tests/vectors.rs`: `id-token/`, `uses/`, `workflow/` and `action/`. What a job's
 * variables say of its run, the log and the summary, and the results service are the crate's.
 *
 * The request for an ID token a caller makes of a URL and a token it holds itself,
 * `id-token/held-by-the-caller/`, is passed over: this package does not make it, and the extension
 * carries no `ci`, so no PHP engine does. So are the requests whose token a header cannot carry as
 * it is written, which the crate refuses as `bad_token` and this package does not check.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ci';

    /** The directories this package answers. */
    private const array CARRIED = ['id-token/', 'uses/', 'workflow/', 'action/'];

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'id-token/azure-pipelines/access-token-unwritable-',
        'id-token/github-actions/request-token-unwritable-',
        'id-token/held-by-the-caller/',
    ];

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            parent::vectors(),
            static fn(string $case): bool => array_any(
                self::CARRIED,
                static fn(string $carried): bool => str_starts_with($case, $carried),
            ),
            ARRAY_FILTER_USE_KEY,
        );
    }

    public function testEveryKindCarriedIsAnswered(): void
    {
        $cases = array_keys(self::vectors());
        foreach (self::CARRIED as $part) {
            self::assertNotEmpty(
                array_filter($cases, static fn(string $case): bool => str_starts_with($case, $part)),
                $part,
            );
        }
    }

    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'id-token' => self::idToken($input),
            'uses' => self::uses($input->text('text')),
            'workflow' => self::workflow($input),
            'action' => self::action($input),
            default => throw new LogicException("no case of {$this->kind()} is answered here"),
        };
    }

    /** A case of a kind this package does not carry is refused, so a new kind is not answered as another. */
    public function testACaseOfAnotherKindIsRefused(): void
    {
        $this->expectException(LogicException::class);
        $this->answer(Input::of('input', (object) []));
    }

    /** @return array<string, mixed> */
    private static function idToken(Input $input): array
    {
        $written = [];
        foreach ((array) $input->any('variables') as $name => $value) {
            $written[(string) $name] = \is_string($value) ? $value : throw new RuntimeException('a variable is text');
        }
        $variables = new Variables($written);
        $asked = $input->object('ask');
        $ask = new Ask($asked->maybe('audience'), $asked->maybe('variable'), $asked->maybe('service_connection'));
        try {
            $found = IdToken::find($variables, $ask);
            if (!$found instanceof Asking) {
                return ['ok' => ['held' => $found->expose()]];
            }
            $shown = self::request($found->request);
            if (!$input->has('answer')) {
                return ['ok' => ['request' => $shown]];
            }

            $token = $found->read(self::response($input->object('answer')));

            return ['ok' => ['request' => $shown, 'token' => $token->expose()]];
        } catch (IdTokenError $error) {
            return ['error' => $error->kind];
        }
    }

    /** @return array{method: string, url: string, headers: list<string>, body: null} */
    private static function request(Request $request): array
    {
        return [
            'method' => $request->method,
            'url' => $request->url->expose(),
            'headers' => array_map(
                static fn(array $header): string => "{$header[0]}: {$header[1]->expose()}",
                $request->headers,
            ),
            'body' => $request->exposedBody() === null ? null : throw new RuntimeException('a body'),
        ];
    }

    private static function response(Input $answer): Response
    {
        $headers = array_map(
            static fn(mixed $pair): array => \is_array($pair)
                && \is_string($pair[0] ?? null)
                && \is_string($pair[1] ?? null)
                ? [$pair[0], $pair[1]]
                : throw new RuntimeException('a header is a name and a value'),
            $answer->list('headers'),
        );

        return new Response($answer->number('status'), $headers, $answer->maybe('body'));
    }

    /** @return array<string, mixed> */
    private static function uses(string $text): array
    {
        try {
            $uses = Uses::read($text);
        } catch (UsesError $error) {
            return ['error' => $error->kind];
        }

        return ['ok' => [
            'form' => $uses->form,
            'pinned' => $uses->pinned(),
            'owner' => $uses->owner,
            'repository' => $uses->repository,
            'path' => $uses->path,
            'reference' => $uses->reference,
            'image' => $uses->image,
            'digest' => $uses->digest(),
        ]];
    }

    private static function options(Input $input): Options
    {
        return $input->has('values') ? new Options(values: $input->number('values')) : new Options();
    }

    /** @return array<string, mixed> */
    private static function action(Input $input): array
    {
        try {
            $action = ActionFile::read($input->text('text'), self::options($input));
        } catch (WorkflowError $error) {
            return ['error' => $error->kind, 'line' => $error->textLine];
        }

        return ['ok' => [
            'name' => $action->name,
            'using' => $action->using,
            'steps' => array_map(self::step(...), $action->steps),
        ]];
    }

    /** @return array<string, mixed> */
    private static function workflow(Input $input): array
    {
        try {
            $workflow = Workflow::read($input->text('text'), self::options($input));
        } catch (WorkflowError $error) {
            return ['error' => $error->kind, 'line' => $error->textLine];
        }

        return ['ok' => [
            'name' => $workflow->name,
            'triggers' => array_map(
                static fn(Trigger $trigger): array => ['event' => $trigger->event, 'filters' => $trigger->filters],
                $workflow->triggers,
            ),
            'permissions' => self::permissions($workflow->permissions),
            'jobs' => array_map(self::job(...), $workflow->jobs),
        ]];
    }

    /** @return array<string, mixed> */
    private static function job(Job $job): array
    {
        return [
            'id' => $job->id,
            'line' => $job->line,
            'name' => $job->name,
            'if' => $job->condition,
            'needs' => $job->needs,
            'permissions' => self::permissions($job->permissions),
            'uses' => self::used($job->uses),
            'steps' => array_map(self::step(...), $job->steps),
        ];
    }

    /** @return array<string, mixed> */
    private static function step(Step $step): array
    {
        return [
            'line' => $step->line,
            'id' => $step->id,
            'name' => $step->name,
            'if' => $step->condition,
            'run' => $step->run,
            'uses' => self::used($step->uses),
        ];
    }

    /** @return string|list<array{string, string}>|null */
    private static function permissions(?Permissions $permissions): string|array|null
    {
        if ($permissions === null || $permissions->all !== null) {
            return $permissions?->all;
        }
        $scopes = [];
        foreach ($permissions->scopes as [$scope, $access]) {
            $scopes[] = [$scope, $access->value];
        }

        return $scopes;
    }

    /** @return ?array<string, mixed> */
    private static function used(?Used $used): ?array
    {
        return $used === null ? null : [
            'text' => $used->text,
            'line' => $used->line,
            'pinned' => $used->pinned(),
            'form' => $used->uses instanceof Uses ? $used->uses->form : null,
            'error' => $used->uses instanceof UsesError ? $used->uses->kind : null,
        ];
    }
}
