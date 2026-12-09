<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use SensitiveParameter;

/**
 * What `uses:` names, read by the grammar the runner reads it with, as the Rust crate's `Uses`
 * reads it: an action or a reusable workflow in a repository at a ref, one in the workflow's own
 * repository, or a container image. Each part a form has not is null.
 */
final readonly class Uses
{
    /** How many hexadecimal digits name a commit in full. */
    private const int COMMIT_DIGITS = 40;

    /** How many hexadecimal digits a `sha256:` digest has. */
    private const int DIGEST_DIGITS = 64;

    private function __construct(
        /** The form: `action`, `local` or `docker`. */
        #[SensitiveParameter]
        public string $form,
        /** An action's repository's owner. */
        #[SensitiveParameter]
        public ?string $owner = null,
        /** An action's repository. */
        #[SensitiveParameter]
        public ?string $repository = null,
        /** An action's directory, or a reusable workflow's path, in its repository; a local one's path from `./`. */
        #[SensitiveParameter]
        public ?string $path = null,
        /** An action's ref: a tag, a branch or a commit id, as written. */
        #[SensitiveParameter]
        public ?string $reference = null,
        /** An image, as written after `docker://`. */
        #[SensitiveParameter]
        public ?string $image = null,
    ) {}

    /**
     * What `text` names, as a runner reads it: an expression is refused, as the runner reads
     * `uses:` before any is evaluated, and a name is read strictly, every part between its `/`s
     * there and its ref after its one `@`.
     *
     * @throws UsesError {@see UsesKind::Empty}, {@see UsesKind::Expression},
     *                   {@see UsesKind::NoReference} where a repository's action names no ref, and
     *                   {@see UsesKind::Malformed} where it holds white space or a control
     *                   character, or is none of the three forms
     */
    public static function read(#[SensitiveParameter] string $text): self
    {
        if ($text === '') {
            throw new UsesError(UsesKind::Empty);
        }
        if (str_contains($text, '${{')) {
            throw new UsesError(UsesKind::Expression);
        }
        // White space and controls as Rust's `char` names them; a text that is not UTF-8 matches nothing.
        if (preg_match('/\A[^\p{Z}\p{Cc}]*\z/u', $text) !== 1) {
            throw new UsesError(UsesKind::Malformed);
        }
        if (str_starts_with($text, 'docker://')) {
            $image = substr($text, \strlen('docker://'));

            return $image === '' ? throw new UsesError(UsesKind::Malformed) : new self('docker', image: $image);
        }
        if (str_starts_with($text, './')) {
            return new self('local', path: $text);
        }

        return self::action($text);
    }

    /**
     * Whether what it names cannot change under the workflow: a full commit, a digest, or the
     * workflow's own repository.
     */
    public function pinned(): bool
    {
        return match ($this->form) {
            'action' => self::lowerHex($this->reference ?? '', self::COMMIT_DIGITS),
            'docker' => $this->digest() !== null,
            default => true,
        };
    }

    /**
     * An image's digest, `sha256:` and sixty-four lower-case hexadecimal digits after its last `@`,
     * where it has one.
     */
    public function digest(): ?string
    {
        $at = strrpos($this->image ?? '', '@');
        $digest = $at === false ? '' : substr($this->image ?? '', $at + 1);

        return str_starts_with($digest, 'sha256:') && self::lowerHex(substr($digest, 7), self::DIGEST_DIGITS)
            ? $digest
            : null;
    }

    private static function action(#[SensitiveParameter] string $text): self
    {
        $at = strpos($text, '@');
        if ($at === false) {
            throw new UsesError(UsesKind::NoReference);
        }
        [$named, $reference] = [substr($text, 0, $at), substr($text, $at + 1)];
        if (str_contains($reference, '@')) {
            throw new UsesError(UsesKind::Malformed);
        }
        if ($reference === '') {
            throw new UsesError(UsesKind::NoReference);
        }
        $parts = explode('/', $named);
        if (\count($parts) < 2 || \in_array('', $parts, true) || str_contains($named, '\\')) {
            throw new UsesError(UsesKind::Malformed);
        }
        $path = \array_slice($parts, 2);

        return new self('action', $parts[0], $parts[1], $path === [] ? null : implode('/', $path), $reference);
    }

    private static function lowerHex(#[SensitiveParameter] string $text, int $digits): bool
    {
        return \strlen($text) === $digits && strspn($text, '0123456789abcdef') === $digits;
    }
}
