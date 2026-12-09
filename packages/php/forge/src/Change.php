<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/**
 * Files written on a branch as one commit, with its message: each made, replaced or removed only
 * where the branch holds what it expects.
 *
 * A dump shows each file's content by its length alone.
 */
final readonly class Change
{
    /**
     * The most files one change writes. Each is a request of its own on GitHub, which takes several
     * only through its Git data API, so a change stays one a person would review.
     */
    public const int MOST_CHANGED = 100;

    /**
     * @param list<array{string, string, ?string, ?Revision}> $files each file's word for what is done
     *                                                               to it, its path, its content
     *                                                               where it has one, and the
     *                                                               revision it expects where it
     *                                                               expects one
     */
    private function __construct(
        public string $message,
        #[SensitiveParameter]
        private array $files,
    ) {}

    /** A change of no files yet, to be committed with `message`. */
    public static function new(string $message): self
    {
        return new self($message, []);
    }

    /** The same change, making a file at `path` that holds `content`, where no file is. */
    public function create(#[SensitiveParameter] string $path, #[SensitiveParameter] string $content): self
    {
        return new self($this->message, [...$this->files, ['create', $path, $content, null]]);
    }

    /** The same change, replacing the file at `path` with `content`, where it is still at `revision`. */
    public function update(
        #[SensitiveParameter]
        string $path,
        #[SensitiveParameter]
        string $content,
        Revision $revision,
    ): self {
        return new self($this->message, [...$this->files, ['update', $path, $content, $revision]]);
    }

    /** The same change, removing the file at `path`, where it is still at `revision`. */
    public function delete(#[SensitiveParameter] string $path, Revision $revision): self
    {
        return new self($this->message, [...$this->files, ['delete', $path, null, $revision]]);
    }

    /** Its message. */
    public function message(): string
    {
        return $this->message;
    }

    /** How many files it writes. */
    public function len(): int
    {
        return \count($this->files);
    }

    /** Whether it writes no file. */
    public function isEmpty(): bool
    {
        return $this->files === [];
    }

    /**
     * Each file: the forges' word for what is done to it, its path, its content where it has one,
     * and the revision it expects where it expects one.
     *
     * @return list<array{string, string, ?string, ?Revision}>
     *
     * @internal
     */
    public function files(): array
    {
        return $this->files;
    }

    /** @return array{message: string, files: list<string>} */
    public function __debugInfo(): array
    {
        $files = [];
        foreach ($this->files as [$word, $path, $content, $revision]) {
            $files[] = $word . ' ' . $path
                . ($content === null ? '' : ', ' . \strlen($content) . ' bytes')
                . ($revision === null ? '' : ', at ' . $revision->asStr());
        }

        return ['message' => $this->message, 'files' => $files];
    }
}
