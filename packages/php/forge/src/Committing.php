<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Forge\Internal\Path;
use Lunarlight\Forge\Internal\Read;
use Lunarlight\Forge\Internal\Written;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Percent;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use Lunarlight\Json\Node;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * The flow that writes a {@see Change} on a branch as one commit: the forge's contents API for one
 * file on GitHub and Forgejo, GitLab's commits API, Forgejo's for several files, and GitHub's Git
 * data API for several, whose files are compared at the branch's head and whose commit moves the
 * branch on from that head alone.
 *
 * Its requests are not said to be repeatable: sent twice, a change that expects no file there is
 * refused the second time.
 *
 * Where a change written through GitHub's Git data API stands is a stage, each one request: the
 * branch's head read, each file compared at it, each blob made, then the tree, the commit, and the
 * branch moved on to it only where it is still at that head.
 *
 * @implements Flow<Committed>
 */
final class Committing implements Flow
{
    /** The mode of a plain file, which each file GitHub's Git data API writes is. */
    private const string PLAIN = '100644';

    /** The stage of the one request of a change the forge takes whole. */
    private const string WHOLE = 'whole';

    /** The stage at which the branch's head is read. */
    private const string BRANCH = 'branch';

    /** The stage at which the file of the index is compared with what it expects. */
    private const string COMPARED = 'compared';

    /** The stage at which the blob of the file of the index is made. */
    private const string BLOB = 'blob';

    /** The stage at which the tree is made. */
    private const string TREE = 'tree';

    /** The stage at which the commit is made. */
    private const string COMMIT = 'commit';

    /** The stage at which the branch is moved on to the commit. */
    private const string MOVED = 'moved';

    /** @var self::WHOLE|self::BRANCH|self::COMPARED|self::BLOB|self::TREE|self::COMMIT|self::MOVED */
    private string $stage = self::WHOLE;

    /** The index of the file the stage is of. */
    private int $at = 0;

    private string $head = '';

    private string $tree = '';

    /** The commit the branch is moved on to. */
    private string $commit = '';

    /** @var array<int, ?string> the sha of each file's blob by the file's index, where it was made */
    private array $blobs = [];

    /** @internal */
    public function __construct(
        private readonly Repository $repository,
        #[SensitiveParameter]
        private readonly string $branch,
        private readonly Change $change,
        private readonly Request $first,
    ) {}

    public function start(): Request
    {
        $files = $this->change->len();
        $this->stage = $this->repository->forge() === Forge::GitHub && $files >= 2 ? self::BRANCH : self::WHOLE;
        // The blobs of a run before are forgotten; where the flow stands is set as it goes.
        $this->blobs = [];

        return $this->request();
    }

    /**
     * @throws ForgeError {@see Kind::Conflict} where the branch holds other than the change
     *                    expects, or moved on while it was written; {@see Kind::Missing} where the
     *                    repository or the branch is not there; and as the forge refuses, or
     *                    answers what is not what it made
     */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        $forge = $this->repository->forge();
        $stage = $this->stage;
        $this->stage = self::WHOLE;
        switch ($stage) {
            case self::WHOLE:
                return new Done(self::committed($forge, Answer::written($forge, $response)));
            case self::BRANCH:
                $commit = Read::members(
                    Read::needed(Read::members(Read::root(Answer::written($forge, $response)), ['commit']), 'commit'),
                    ['sha', 'commit'],
                );
                $this->head = Read::text($commit, 'sha');
                $tree = Read::members(Read::needed(Read::members(Read::needed($commit, 'commit'), ['tree']), 'tree'), [
                    'sha',
                ]);
                $this->tree = Read::text($tree, 'sha');

                return $this->goTo(self::COMPARED, 0);
            case self::COMPARED:
                if (!$this->holds($this->at, $response)) {
                    throw new ForgeError(Kind::Conflict);
                }
                $next = $this->at + 1;

                return $next < $this->change->len() ? $this->goTo(self::COMPARED, $next) : $this->blobFrom(0);
            case self::BLOB:
                $this->blobs[$this->at] = self::sha(Answer::checked($forge, $response));

                return $this->blobFrom($this->at + 1);
            case self::TREE:
                $this->tree = self::sha(Answer::checked($forge, $response));

                return $this->go(self::COMMIT);
            case self::COMMIT:
                $this->commit = self::sha(Answer::checked($forge, $response));

                return $this->go(self::MOVED);
            default:
                Answer::written($forge, $response);

                return new Done(new Committed($this->commit));
        }
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return Committed
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }

    /**
     * The request of `stage`, of the file of index `at`, which is where the flow stands after it.
     *
     * @param self::COMPARED|self::BLOB $stage
     */
    private function goTo(#[SensitiveParameter] string $stage, int $at): Send
    {
        $this->at = $at;

        return $this->go($stage);
    }

    /**
     * The request of `stage`, which is where the flow stands after it.
     *
     * @param self::COMPARED|self::BLOB|self::TREE|self::COMMIT|self::MOVED $stage
     */
    private function go(#[SensitiveParameter] string $stage): Send
    {
        $this->stage = $stage;

        return new Send($this->request());
    }

    /** The stage of the first file from `at` on that writes a blob, or the tree where none is left. */
    private function blobFrom(int $at): Send
    {
        foreach (\array_slice($this->change->files(), $at, preserve_keys: true) as $index => [, , $content]) {
            if ($content !== null) {
                return $this->goTo(self::BLOB, $index);
            }
        }

        return $this->go(self::TREE);
    }

    /** The request the stage the flow stands at sends. */
    private function request(): Request
    {
        $files = $this->change->files();

        return match ($this->stage) {
            self::WHOLE => $this->first,
            self::BRANCH => $this->get('/branches/' . Percent::encode($this->branch)),
            self::COMPARED => $this->get(
                '/contents/' . Path::segments($files[$this->at][1] ?? '') . '?ref=' . Percent::encode($this->head),
            ),
            self::BLOB => $this->post(
                'POST',
                '/git/blobs',
                ['content' => base64_encode($files[$this->at][2] ?? ''), 'encoding' => 'base64'],
                sealed: true,
            ),
            self::TREE => $this->post('POST', '/git/trees', [
                'base_tree' => $this->tree,
                'tree' => $this->entries(),
            ]),
            self::COMMIT => $this->post('POST', '/git/commits', [
                'message' => $this->change->message(),
                'tree' => $this->tree,
                'parents' => [$this->head],
            ]),
            self::MOVED => $this->post('PATCH', '/git/refs/heads/' . Path::segments($this->branch), [
                'sha' => $this->commit,
                'force' => false,
            ]),
        };
    }

    /**
     * The tree's entry of each file the change writes: its blob, or none where it is removed.
     *
     * @return list<array{path: string, mode: string, type: string, sha: ?string}>
     */
    private function entries(): array
    {
        $entries = [];
        foreach ($this->change->files() as $index => [, $path]) {
            $blob = $this->blobs[$index] ?? null;
            $entries[] = ['path' => $path, 'mode' => self::PLAIN, 'type' => 'blob', 'sha' => $blob];
        }

        return $entries;
    }

    /** A request reading `tail` below the repository. */
    private function get(#[SensitiveParameter] string $tail): Request
    {
        return $this->repository->api()->request('GET', $this->repository->url() . $tail);
    }

    /**
     * A request sending `body` as JSON with `method` to `tail` below the repository, sealed where
     * it holds what a file holds.
     *
     * @param 'POST'|'PATCH' $method
     * @param array<string, mixed> $body
     */
    private function post(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $tail,
        #[SensitiveParameter]
        array $body,
        bool $sealed = false,
    ): Request {
        $written = Written::object($body);

        return $this->repository->api()->request(
            $method,
            $this->repository->url() . $tail,
            $sealed ? Secret::of($written) : $written,
        );
    }

    /**
     * Whether `response` shows the file of index `at` as the change expects it at the branch's
     * head: there at the revision it names, or not there where it names none.
     */
    private function holds(int $at, #[SensitiveParameter] Response $response): bool
    {
        $forge = $this->repository->forge();
        $expected = $this->change->files()[$at][3] ?? null;
        if ($response->status === 404) {
            return $expected === null;
        }
        $body = Answer::checked($forge, $response);
        if ($expected === null) {
            return false;
        }
        $root = Read::root($body);
        if ($root->kind !== 'object') {
            return false;
        }
        $members = Read::members($root, []);

        return self::says($members['type'] ?? null, 'file') && self::says($members['sha'] ?? null, $expected->asStr());
    }

    /** Whether `node` is the text `text`. */
    private static function says(?Node $node, #[SensitiveParameter] string $text): bool
    {
        return $node?->kind === 'string' && Read::textOf($node) === $text;
    }

    /** The sha of the object GitHub answered it made. */
    private static function sha(#[SensitiveParameter] string $body): string
    {
        return Read::text(Read::members(Read::root($body), ['sha']), 'sha');
    }

    /** The commit `forge` answered it made. */
    private static function committed(Forge $forge, #[SensitiveParameter] string $body): Committed
    {
        if ($forge === Forge::GitLab) {
            return new Committed(Read::text(Read::members(Read::root($body), ['id']), 'id'));
        }
        $commit = Read::needed(Read::members(Read::root($body), ['commit']), 'commit');

        return new Committed(Read::text(Read::members($commit, ['sha']), 'sha'));
    }
}
