<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Forge\Internal\Content;
use Lunarlight\Forge\Internal\Read;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Percent;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * The flow that reads a file on a branch: it, or null where there is no such file, branch or
 * repository, or none the token is shown.
 *
 * Where GitHub's answer holds none of the file's bytes, as it holds none of a file past 1 MB, they
 * are asked of its blob, by the sha that answer gave, so they are the bytes of that sha and of no
 * later write.
 *
 * @implements Flow<?File>
 */
final class ReadFile implements Flow
{
    /** What GitHub answers a blob's bytes as, raw. */
    private const string GITHUB_RAW = 'application/vnd.github.raw+json';

    /**
     * The sha and the size of the blob whose bytes were asked for, where they were.
     *
     * @var ?array{string, int}
     */
    private ?array $blob = null;

    /** @internal */
    public function __construct(
        private readonly Repository $repository,
        #[SensitiveParameter]
        private readonly string $path,
        private readonly Request $request,
    ) {}

    public function start(): Request
    {
        $this->blob = null;

        return $this->request;
    }

    /**
     * @throws ForgeError where the forge refuses, answers what is too long or not a file's
     *                    contents, or holds other than a file at the path: {@see Kind::NotAFile}.
     *                    Forgejo answers none of the bytes of a file past its operator's
     *                    `[api] DEFAULT_MAX_BLOB_SIZE`, which is {@see Kind::TooLong}.
     */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        $forge = $this->repository->forge();
        if ($this->blob !== null) {
            [$sha, $size] = $this->blob;
            $this->blob = null;

            $content = Content::sized(Answer::checked($forge, $response), $size);

            return new Done(new File($this->path, $sha, new Revision($sha), $content));
        }
        if ($response->status === 404) {
            return new Done(null);
        }
        $body = Answer::checked($forge, $response);
        if ($forge === Forge::GitLab) {
            return new Done($this->lab($body));
        }
        $read = $this->hub($body);
        if ($read instanceof File) {
            return new Done($read);
        }
        [$sha, $size] = $read;
        if ($forge !== Forge::GitHub || $size > $this->repository->api()->readWithin()->mostAnswer()) {
            throw new ForgeError(Kind::TooLong);
        }
        $this->blob = $read;
        $blob = $this->repository->api()
            ->request('GET', "{$this->repository->url()}/git/blobs/" . Percent::encode($sha))
            ->replacing('Accept', SecretText::of(self::GITHUB_RAW));

        return new Send($blob);
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return ?File
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }

    /**
     * The file GitHub's or Forgejo's contents API answered with, or the sha and the size of one it
     * answered without its bytes.
     *
     * @return File|array{string, int}
     */
    private function hub(#[SensitiveParameter] string $body): File|array
    {
        $root = Read::root($body);
        if ($root->kind === 'array') {
            throw new ForgeError(Kind::NotAFile);
        }
        $members = Read::members($root, ['type', 'sha', 'size', 'content']);
        $type = Read::text($members, 'type');
        $sha = Read::text($members, 'sha');
        $size = Read::number($members, 'size');
        $text = Read::maybeText($members, 'content') ?? '';
        if ($type !== 'file') {
            throw new ForgeError(Kind::NotAFile);
        }
        if ($text === '' && $size > 0) {
            return [$sha, $size];
        }

        return new File($this->path, $sha, new Revision($sha), Content::decoded($text, $size));
    }

    /** The file GitLab's repository files API answered with. */
    private function lab(#[SensitiveParameter] string $body): File
    {
        $members = Read::members(
            Read::root($body),
            ['blob_id', 'last_commit_id', 'size', 'encoding', 'content'],
        );
        $sha = Read::text($members, 'blob_id');
        $revision = Read::text($members, 'last_commit_id');
        $size = Read::number($members, 'size');
        $encoding = Read::text($members, 'encoding');
        $content = Read::text($members, 'content');
        if ($encoding !== 'base64') {
            throw Read::malformed();
        }

        return new File($this->path, $sha, new Revision($revision), Content::decoded($content, $size));
    }
}
