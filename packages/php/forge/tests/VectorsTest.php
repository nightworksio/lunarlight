<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Account;
use Lunarlight\Forge\Api;
use Lunarlight\Forge\Branch;
use Lunarlight\Forge\Change;
use Lunarlight\Forge\Check;
use Lunarlight\Forge\Comment;
use Lunarlight\Forge\Commit;
use Lunarlight\Forge\Committed;
use Lunarlight\Forge\Delivery;
use Lunarlight\Forge\Entry;
use Lunarlight\Forge\EventLimits;
use Lunarlight\Forge\File;
use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Issue;
use Lunarlight\Forge\Kept;
use Lunarlight\Forge\Limits;
use Lunarlight\Forge\Listed;
use Lunarlight\Forge\Moment;
use Lunarlight\Forge\NewIssue;
use Lunarlight\Forge\NewPull;
use Lunarlight\Forge\NewRelease;
use Lunarlight\Forge\On;
use Lunarlight\Forge\Person;
use Lunarlight\Forge\PullEvent;
use Lunarlight\Forge\PullRequest;
use Lunarlight\Forge\Push;
use Lunarlight\Forge\PushedCommit;
use Lunarlight\Forge\Release;
use Lunarlight\Forge\ReleaseEvent;
use Lunarlight\Forge\Repository;
use Lunarlight\Forge\Required;
use Lunarlight\Forge\Revision;
use Lunarlight\Forge\Token;
use Lunarlight\Forge\Which;
use Lunarlight\Forge\WorkflowRun;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\HeaderError;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector of `vectors/forge/`, whose shapes are written at the head of
 * `crates/lunarlight-forge/tests/vectors.rs`: the first directory of a case says what it does.
 *
 * The cases of `app/`, a GitHub App's JWT, installation and token, are passed over: this package
 * does not answer them, and the extension carries no `forge`, so no PHP engine does. So are the
 * requests whose token a header cannot carry as it is written, which the crate refuses as
 * `bad_token` and this package does not check. So are a next page whose link holds an encoded dot
 * segment and one at no origin, which the crate follows as http resolves them and this package
 * joins with a URL parser.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'forge';

    /** What a call may be named. */
    private const array CALLS = [
        'issues', 'pulls', 'commits', 'releases', 'issue', 'pull', 'commit', 'release', 'open_issue', 'open_pull',
        'publish', 'comment_on_issue', 'comment_on_pull', 'file', 'commit_files', 'branch', 'create_branch', 'tree',
        'checks', 'required_checks', 'keep_comment',
    ];

    /** What an input may hold. */
    private const array INPUTS = [
        'forge', 'api', 'http', 'path', 'project', 'repository', 'token', 'agent', 'page', 'items', 'pages', 'call',
        'status', 'headers', 'body', 'answers', 'bytes', 'commits', 'github_pushed',
    ];

    private string $case = '';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'app/',
        'request/token-unwritable-',
        'pages/link-with-encoded-dots',
        'pages/link-to-no-origin',
    ];

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = basename(\dirname($path));
        parent::testTheVectorIsAnswered($path);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->case) {
                'repository' => self::repositoryUrl($input),
                'request' => self::request($input),
                'answer' => self::answered($input),
                'pages' => self::pages($input),
                'flow' => self::flowed($input),
                'event' => self::event($input),
                default => throw new RuntimeException("no kind of case {$this->case}"),
            }];
        } catch (ForgeError|HeaderError $error) {
            // What a refusal before it was asked for leaves unread was known, as Rust reads it all.
            foreach (self::INPUTS as $name) {
                $input->any($name);
            }

            // A request whose agent cannot be written as one header is refused as http's vectors
            // write one: by its kind and its byte.
            return $error instanceof HeaderError
                ? ['error' => $error->kind, 'at' => $error->at]
                : ['error' => $error->kind()];
        }
    }

    private static function api(Input $input): Api
    {
        $forge = Forge::named($input->text('forge')) ?? throw new RuntimeException('no such forge');
        $base = $input->maybe('api');
        $plain = $input->any('http') === true;
        $api = match (true) {
            $base !== null && $plain => Api::atAllowingHttp($forge, $base),
            $base !== null => Api::at($forge, $base),
            $forge === Forge::GitHub => Api::github(),
            $forge === Forge::GitLab => Api::gitlab(),
            default => Api::codeberg(),
        };
        $limits = new Limits();
        if ($input->has('page')) {
            $limits = $limits->page($input->number('page'));
        }
        if ($input->has('items')) {
            $limits = $limits->items($input->number('items'));
        }
        if ($input->has('pages')) {
            $limits = $limits->pages($input->number('pages'));
        }
        $api = $api->limits($limits);
        $agent = $input->maybe('agent');
        if ($agent !== null) {
            $api = $api->identified($agent);
        }
        if ($input->has('token')) {
            $token = $input->object('token');
            $access = $token->maybe('access');
            $job = $token->maybe('job');
            $api = $api->token(
                $access !== null ? Token::access(Secret::of($access)) : Token::job(Secret::of($job ?? '')),
            );
        }

        return $api;
    }

    private static function repository(Input $input, string $named): Repository
    {
        $api = self::api($input);

        return $input->has('project')
            ? $api->project($input->number('project'))
            : $api->repository($input->maybe($named) ?? 'acme/app');
    }

    /** @return array{url: string} */
    private static function repositoryUrl(Input $input): array
    {
        return ['url' => self::repository($input, 'path')->url()];
    }

    /** @return array<string, mixed> */
    private static function request(Input $input): array
    {
        $request = self::flow(self::repository($input, 'repository'), $input->object('call'))->start();
        $body = $request->exposedBody();

        return [
            'method' => $request->method,
            'url' => $request->url->expose(),
            'headers' => array_map(
                static fn(array $header): string => "{$header[0]}: {$header[1]->expose()}",
                $request->headers,
            ),
            'body' => $body === null ? null : json_decode($body, flags: JSON_THROW_ON_ERROR),
        ];
    }

    private static function answered(Input $input): mixed
    {
        $repository = self::repository($input, 'repository');
        $headers = array_map(self::pair(...), $input->list('headers'));
        $response = new Response($input->number('status'), $headers, $input->maybe('body'));
        [$found] = self::driven(self::flow($repository, $input->object('call')), [$response]);

        return $found;
    }

    /** @return array<string, mixed> */
    private static function pages(Input $input): array
    {
        $repository = self::repository($input, 'repository');
        $responses = array_map(static function (Input $page): Response {
            $link = $page->maybe('link');

            return new Response($page->number('status'), $link === null ? [] : [['Link', $link]], $page->text('body'));
        }, $input->objects('answers'));
        [$found, $asked] = self::driven(self::flow($repository, $input->object('call')), $responses);
        $found ??= ['found' => null, 'whole' => null];
        if (!\is_array($found)) {
            throw new RuntimeException('a listing found no listing');
        }

        return [
            'found' => $found['found'] ?? null,
            'whole' => $found['whole'] ?? null,
            'asked' => array_map(static fn(Request $request): string => $request->url->expose(), $asked),
        ];
    }

    /** @return array{found: mixed, asked: list<array{method: string, url: string, body: mixed}>} */
    private static function flowed(Input $input): array
    {
        $repository = self::repository($input, 'repository');
        $responses = array_map(
            static fn(Input $page): Response => new Response(
                $page->number('status'),
                array_map(self::pair(...), $page->list('headers')),
                $page->maybe('body'),
            ),
            $input->objects('answers'),
        );
        [$found, $asked] = self::driven(self::flow($repository, $input->object('call')), $responses);

        return [
            'found' => $found,
            'asked' => array_map(static function (Request $request): array {
                $body = $request->exposedBody();

                return [
                    'method' => $request->method,
                    'url' => $request->url->expose(),
                    'body' => $body === null ? null : json_decode($body, flags: JSON_THROW_ON_ERROR),
                ];
            }, $asked),
        ];
    }

    /**
     * What a delivery's headers name, and its event read from its body.
     *
     * @return array<string, mixed>
     */
    private static function event(Input $input): array
    {
        $headers = [];
        foreach (array_map(self::pair(...), $input->list('headers')) as [$name, $value]) {
            $headers[$name][] = $value;
        }
        $named = $input->maybe('forge');
        $delivery = $named === null
            ? Delivery::fromHeaders($headers)
            : Delivery::fromForge(Forge::named($named) ?? throw new RuntimeException('no such forge'), $headers);
        $limits = new EventLimits();
        if ($input->has('bytes')) {
            $limits = $limits->bytes($input->number('bytes'));
        }
        if ($input->has('commits')) {
            $limits = $limits->commits($input->number('commits'));
        }
        if ($input->has('github_pushed')) {
            $limits = $limits->githubPushed($input->number('github_pushed'));
        }
        $found = $delivery->read($input->text('body'), $limits);

        return [
            'forge' => $delivery->forge()->name(),
            'name' => $delivery->name(),
            'kind' => $delivery->kind()->value,
            'event' => match (true) {
                $found === null => null,
                $found instanceof Push => self::pushed($found),
                $found instanceof ReleaseEvent => [
                    'repository' => $found->repository(), 'action' => $found->action()->value,
                    'said' => $found->said(), 'release' => self::release($found->release()),
                ],
                $found instanceof PullEvent => [
                    'repository' => $found->repository(), 'action' => $found->action()->value,
                    'said' => $found->said(), 'before' => $found->before(), 'pull' => self::pull($found->pull()),
                ],
                $found instanceof WorkflowRun => self::ran($found),
            },
        ];
    }

    /** @return array<string, mixed> */
    private static function pushed(Push $push): array
    {
        return [
            'repository' => $push->repository(), 'ref' => $push->reference(), 'branch' => $push->branch(),
            'tag' => $push->tag(), 'before' => $push->before(), 'after' => $push->after(),
            'created' => $push->created(), 'deleted' => $push->deleted(),
            'commits' => array_map(static fn(PushedCommit $pushed): array => [
                'commit' => self::commit($pushed->commit()), 'added' => $pushed->added(),
                'modified' => $pushed->modified(), 'removed' => $pushed->removed(),
            ], $push->commits()),
            'paths' => $push->paths(), 'total' => $push->total(), 'cut_short' => $push->cutShort(),
        ];
    }

    /** @return array<string, mixed> */
    private static function ran(WorkflowRun $run): array
    {
        return [
            'repository' => $run->repository(), 'id' => $run->id(), 'number' => $run->number(),
            'attempt' => $run->attempt(), 'workflow' => $run->workflow(), 'event' => $run->event(),
            'reference' => $run->reference(), 'sha' => $run->sha(), 'state' => $run->state()->value,
            'said' => $run->said(), 'url' => $run->url(), 'title' => $run->title(),
        ];
    }

    /** @return array{string, string} */
    private static function pair(mixed $pair): array
    {
        if (!\is_array($pair) || !\is_string($pair[0] ?? null) || !\is_string($pair[1] ?? null)) {
            throw new RuntimeException('a header is no pair of texts');
        }

        return [$pair[0], $pair[1]];
    }

    /**
     * What `flow` makes of `answers`, written as a vector writes it, and each request it asked for.
     *
     * @param Flow<mixed> $flow
     * @param list<Response> $answers
     *
     * @return array{mixed, list<Request>}
     */
    private static function driven(Flow $flow, array $answers): array
    {
        $asked = [$flow->start()];
        foreach ($answers as $response) {
            $step = $flow->answer($response);
            if ($step instanceof Done) {
                return [self::written($step->found), $asked];
            }
            \assert($step instanceof Send);
            $asked[] = $step->request;
        }
        throw new RuntimeException('the flow asked for more than was answered');
    }

    /** @return Flow<mixed> */
    private static function flow(Repository $repository, Input $call): Flow
    {
        $named = array_values(array_filter(self::CALLS, $call->has(...)));
        if (\count($named) !== 1) {
            throw new RuntimeException('a call is an object of one known key');
        }

        return match ($named[0]) {
            'issues' => self::issues($repository, $call->object('issues')),
            'pulls' => $repository->pulls(self::which($call->object('pulls'))),
            'commits' => $repository->commits($call->object('commits')->maybe('reference')),
            'releases' => self::releases($repository, $call->object('releases')),
            'issue' => $repository->issue($call->number('issue')),
            'pull' => $repository->pull($call->number('pull')),
            'commit' => $repository->commit($call->text('commit')),
            'release' => $repository->release($call->text('release')),
            'open_issue' => self::openIssue($repository, $call->object('open_issue')),
            'open_pull' => self::openPull($repository, $call->object('open_pull')),
            'publish' => self::publish($repository, $call->object('publish')),
            'comment_on_issue' => self::commented($repository, $call->object('comment_on_issue'), false),
            'comment_on_pull' => self::commented($repository, $call->object('comment_on_pull'), true),
            'file' => self::file($repository, $call->object('file')),
            'commit_files' => self::commitFiles($repository, $call->object('commit_files')),
            'branch' => $repository->branch($call->text('branch')),
            'create_branch' => self::createBranch($repository, $call->object('create_branch')),
            'tree' => self::tree($repository, $call->object('tree')),
            'checks' => $repository->checks($call->text('checks')),
            'required_checks' => $repository->requiredChecks($call->text('required_checks')),
            default => self::keepComment($repository, $call->object('keep_comment')),
        };
    }

    /** @return Flow<mixed> */
    private static function keepComment(Repository $repository, Input $keep): Flow
    {
        $issue = $keep->any('issue');
        $pull = $keep->any('pull');
        $on = match (true) {
            \is_int($issue) && $pull === null => On::issue($issue),
            $issue === null && \is_int($pull) => On::pull($pull),
            default => throw new RuntimeException('a comment is kept on an issue or a pull request'),
        };
        return $repository->keepComment($on, $keep->text('by'), $keep->text('marker'), $keep->text('body'));
    }

    /** @return Flow<mixed> */
    private static function file(Repository $repository, Input $placed): Flow
    {
        return $repository->file($placed->text('branch'), $placed->text('path'));
    }

    /** @return Flow<mixed> */
    private static function createBranch(Repository $repository, Input $made): Flow
    {
        return $repository->createBranch($made->text('name'), $made->text('from'));
    }

    /** @return Flow<mixed> */
    private static function tree(Repository $repository, Input $treed): Flow
    {
        return $repository->tree($treed->text('reference'), $treed->maybe('path'));
    }

    /** @return Flow<mixed> */
    private static function commitFiles(Repository $repository, Input $changing): Flow
    {
        $change = Change::new($changing->text('message'));
        foreach ($changing->objects('files') as $file) {
            $text = $file->maybe('content');
            $base64 = $file->maybe('base64');
            $bytes = $text ?? ($base64 === null ? '' : base64_decode($base64, true));
            if (!\is_string($bytes)) {
                throw new RuntimeException('a file holds no base64');
            }
            $revision = new Revision($file->maybe('revision') ?? '');
            $create = $file->maybe('create');
            $update = $file->maybe('update');
            $delete = $file->maybe('delete');
            $change = match (true) {
                $create !== null && $update === null && $delete === null => $change->create($create, $bytes),
                $create === null && $update !== null && $delete === null => $change->update($update, $bytes, $revision),
                $create === null && $update === null && $delete !== null => $change->delete($delete, $revision),
                default => throw new RuntimeException('a file is created, updated or deleted'),
            };
        }

        return $repository->commitFiles($changing->text('branch'), $change);
    }

    /** @return Flow<mixed> */
    private static function issues(Repository $repository, Input $listing): Flow
    {
        $issues = $repository->issues(self::which($listing));
        $since = $listing->maybe('since');

        return $since === null
            ? $issues
            : $issues->since(Moment::parse($since) ?? throw new RuntimeException('no moment'));
    }

    /** @return Flow<mixed> */
    private static function releases(Repository $repository, Input $listing): Flow
    {
        if ($listing->unread() !== []) {
            throw new RuntimeException('a listing of releases takes nothing');
        }

        return $repository->releases();
    }

    private static function which(Input $listing): Which
    {
        return match ($listing->maybe('which')) {
            'open' => Which::Open,
            null, 'all' => Which::All,
            default => throw new RuntimeException('no such which'),
        };
    }

    /** @return Flow<mixed> */
    private static function openIssue(Repository $repository, Input $opened): Flow
    {
        $issue = new NewIssue($opened->maybe('title') ?? '')
            ->labels($opened->texts('labels'))
            ->labelIds(
                array_map(
                    static fn(mixed $id): int => \is_int($id) ? $id : throw new RuntimeException('no id'),
                    $opened->list('label_ids'),
                ),
            );
        $body = $opened->maybe('body');

        return $repository->openIssue($body === null ? $issue : $issue->body($body));
    }

    /** @return Flow<mixed> */
    private static function openPull(Repository $repository, Input $opened): Flow
    {
        $pull = new NewPull($opened->maybe('title') ?? '', $opened->maybe('head') ?? '', $opened->maybe('base') ?? '');
        $body = $opened->maybe('body');
        $pull = $body === null ? $pull : $pull->body($body);

        return $repository->openPull($opened->any('draft') === true ? $pull->draft() : $pull);
    }

    /** @return Flow<mixed> */
    private static function publish(Repository $repository, Input $opened): Flow
    {
        $release = new NewRelease(
            $opened->maybe('tag') ?? '',
            $opened->maybe('target'),
            $opened->maybe('name'),
            $opened->maybe('body'),
            $opened->any('draft') === true,
            $opened->any('prerelease') === true,
        );

        return $repository->publish($release);
    }

    /** @return Flow<mixed> */
    private static function commented(Repository $repository, Input $said, bool $pull): Flow
    {
        return $pull
            ? $repository->commentOnPull($said->number('number'), $said->text('body'))
            : $repository->commentOnIssue($said->number('number'), $said->text('body'));
    }

    /** What a flow found, as a vector writes it. */
    private static function written(mixed $found): mixed
    {
        return match (true) {
            $found === null => null,
            $found instanceof Listed => self::listed($found),
            $found instanceof Issue => self::issue($found),
            $found instanceof PullRequest => self::pull($found),
            $found instanceof Commit => self::commit($found),
            $found instanceof Release => self::release($found),
            $found instanceof Comment => self::comment($found),
            $found instanceof File => [
                'path' => $found->path(), 'sha' => $found->sha(), 'revision' => $found->revision()->asStr(),
                'base64' => base64_encode($found->content()),
            ],
            $found instanceof Committed => ['commit' => $found->commit()],
            $found instanceof Required => ['checks' => $found->checks(), 'pipeline' => $found->pipeline()],
            $found instanceof Kept => ['kept' => $found->name(), 'comment' => self::comment($found->comment())],
            $found instanceof Branch => [
                'name' => $found->name(), 'sha' => $found->sha(), 'protected' => $found->protected(),
            ],
            default => throw new RuntimeException('a flow found what no vector writes'),
        };
    }

    /**
     * @param Listed<object> $listed
     *
     * @return array{found: list<int|string|array<string, string|bool|null>>, whole: bool}
     */
    private static function listed(Listed $listed): array
    {
        return [
            'found' => array_map(static fn(mixed $item): int|string|array => match (true) {
                $item instanceof Issue, $item instanceof PullRequest => $item->number(),
                $item instanceof Commit => $item->sha(),
                $item instanceof Release => $item->tag(),
                $item instanceof Check => [
                    'name' => $item->name(), 'kind' => $item->kind()->value, 'state' => $item->state()->value,
                    'said' => $item->said(), 'url' => $item->url(), 'description' => $item->description(),
                    'allowed_to_fail' => $item->allowedToFail(),
                ],
                $item instanceof Entry => [
                    'path' => $item->path(), 'sha' => $item->sha(), 'kind' => $item->kind()->value,
                ],
                default => throw new RuntimeException('an item no vector writes'),
            }, $listed->items()),
            'whole' => $listed->whole(),
        ];
    }

    private static function time(?Moment $at): ?string
    {
        return $at === null ? null : (string) $at;
    }

    /** @return ?array{login: string, bot: bool} */
    private static function account(?Account $account): ?array
    {
        return $account === null ? null : ['login' => $account->login(), 'bot' => $account->bot()];
    }

    /** @return ?array{name: string, email: string, at: ?string} */
    private static function person(?Person $person): ?array
    {
        return $person === null
            ? null
            : ['name' => $person->name(), 'email' => $person->email(), 'at' => self::time($person->at())];
    }

    /** @return array<string, mixed> */
    private static function issue(Issue $issue): array
    {
        return [
            'number' => $issue->number(), 'title' => $issue->title(), 'body' => $issue->body(),
            'state' => $issue->state()->name(), 'author' => self::account(
                $issue->author(),
            ), 'labels' => $issue->labels(),
            'url' => $issue->url(), 'created' => self::time(
                $issue->created(),
            ), 'updated' => self::time($issue->updated()),
            'closed' => self::time(
                $issue->closed(),
            ), 'confidential' => $issue->confidential(), 'reason' => $issue->reason(),
        ];
    }

    /** @return array<string, mixed> */
    private static function pull(PullRequest $pull): array
    {
        return [
            'number' => $pull->number(), 'title' => $pull->title(), 'body' => $pull->body(),
            'state' => $pull->state()->name(), 'draft' => $pull->draft(), 'author' => self::account($pull->author()),
            'base' => $pull->base(), 'head' => $pull->head(), 'head_sha' => $pull->headSha(),
            'merged_by' => self::account($pull->mergedBy()), 'labels' => $pull->labels(), 'url' => $pull->url(),
            'created' => self::time($pull->created()), 'updated' => self::time($pull->updated()),
            'merged' => self::time($pull->merged()), 'closed' => self::time($pull->closed()),
        ];
    }

    /** @return array<string, mixed> */
    private static function commit(Commit $commit): array
    {
        return [
            'sha' => $commit->sha(), 'message' => $commit->message(), 'author' => self::person($commit->author()),
            'committer' => self::person($commit->committer()), 'login' => $commit->login(),
            'parents' => $commit->parents(), 'url' => $commit->url(),
        ];
    }

    /** @return array<string, mixed> */
    private static function release(Release $release): array
    {
        return [
            'tag' => $release->tag(), 'name' => $release->name(), 'body' => $release->body(),
            'draft' => $release->draft(), 'prerelease' => $release->prerelease(), 'upcoming' => $release->upcoming(),
            'url' => $release->url(), 'created' => self::time($release->created()),
            'published' => self::time($release->published()),
        ];
    }

    /** @return array<string, mixed> */
    private static function comment(Comment $comment): array
    {
        return [
            'id' => $comment->id(), 'body' => $comment->body(), 'author' => self::account($comment->author()),
            'url' => $comment->url(), 'created' => self::time($comment->created()),
        ];
    }
}
