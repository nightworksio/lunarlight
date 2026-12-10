<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Utf8;
use Lunarlight\MessageFormat\Internal\Checker;
use Lunarlight\MessageFormat\Internal\Mistake;
use Lunarlight\MessageFormat\Internal\Needs;
use Lunarlight\MessageFormat\Internal\Tree;
use Lunarlight\Native\MessageFormat\Message as NativeMessage;
use Lunarlight\Native\MessageFormat\Unreadable as NativeUnreadable;
use SensitiveParameter;
use ValueError;

/**
 * A translated message that was read, in ICU's MessageFormat 1 (`mf1`) or Unicode's
 * MessageFormat 2 (`mf2`), and has nothing wrong with it.
 *
 * A place is the first byte of the message in UTF-8, and the one after the last. Where
 * ext-lunarlight of this version is loaded, the message is the extension's, which answers each
 * question.
 */
final readonly class Message
{
    /** The longest message that is read, in bytes. */
    public const int MOST_BYTES = 65_536;

    /** How many messages within each other are read. */
    public const int MOST_DEPTH = 32;

    private function __construct(
        #[SensitiveParameter]
        private string $text,
        #[SensitiveParameter]
        private string $syntax,
        private ?Tree $tree,
        private ?NativeMessage $native,
    ) {}

    /**
     * The message `text` writes, in `syntax`: `mf1` or `mf2`.
     *
     * @throws Unreadable with every error, in the order they are written, where it has one
     * @throws ValueError for another syntax, and for a text that is not UTF-8
     */
    public static function parse(#[SensitiveParameter] string $text, #[SensitiveParameter] string $syntax = 'mf2'): self
    {
        if ($syntax !== 'mf1' && $syntax !== 'mf2') {
            throw new ValueError("{$syntax} is no syntax; it is mf1 or mf2");
        }
        if (!Utf8::is($text)) {
            throw new ValueError('the message is not UTF-8');
        }
        if (Extension::answers('messageformat')) {
            try {
                return new self($text, $syntax, null, NativeMessage::parse($text, $syntax));
            } catch (NativeUnreadable $unreadable) {
                throw self::unreadable($unreadable);
            }
        }
        $tree = Tree::parse($text, $syntax === 'mf2');
        if (\is_array($tree)) {
            throw new Unreadable(
                $tree[0]->getMessage(),
                array_map(static fn(Mistake $error): array => $error->written(), $tree),
            );
        }

        return new self($text, $syntax, $tree, null);
    }

    /** @internal The `Unreadable` the extension threw, as this package throws it. */
    public static function unreadable(NativeUnreadable $unreadable): Unreadable
    {
        /** @var list<array{end: int, kind: string, start: int}> */
        $errors = self::sorted($unreadable->errors);

        return new Unreadable($unreadable->getMessage(), $errors);
    }

    /**
     * Arrays by name the extension answers with, each by name in order.
     *
     * @return list<array<array-key, mixed>>
     */
    public static function sorted(#[SensitiveParameter] mixed $answered): array
    {
        $sorted = [];
        foreach (\is_array($answered) ? $answered : [] as $fields) {
            $fields = (array) $fields;
            ksort($fields, SORT_STRING);
            $sorted[] = $fields;
        }

        return $sorted;
    }

    /** How it is written: `mf1` or `mf2`. */
    public function syntax(): string
    {
        return $this->syntax;
    }

    /**
     * Its arguments, by name, in the order of their names: the kinds of value it takes each for
     * (`text`, `number` and `date_time`), and the first place it needs it.
     *
     * @return array<string, array{end: int, kinds: list<string>, start: int}>
     */
    public function arguments(): array
    {
        if ($this->native !== null) {
            /** @var array<string, array{end: int, kinds: list<string>, start: int}> */
            return array_combine(array_keys($this->native->arguments()), self::sorted($this->native->arguments()));
        }
        $arguments = [];
        foreach (Needs::of($this->tree()) as $argument) {
            $arguments[$argument['name']] = [
                'end' => $argument['end'],
                'kinds' => $argument['kinds'],
                'start' => $argument['start'],
            ];
        }

        return $arguments;
    }

    /**
     * What someone should look at in it, written for `locale`: a plural category the language
     * has and there is no variant for (`missing_category`), one it does not have
     * (`unused_category`), a key of a number that is neither a number nor a category
     * (`bad_variant_key`), and markup, or a tag in its text, that is not paired
     * (`unpaired_markup`). Each with the name it is about and its place, and `meant`: for a key
     * that is a slip of a plural category, the category it most likely meant, and otherwise null.
     *
     * @return list<array{end: int, kind: string, meant: ?string, name: string, start: int}>
     *
     * @throws ValueError where `locale` is no language tag
     */
    public function check(#[SensitiveParameter] string $locale): array
    {
        if ($this->native !== null) {
            Language::tag($locale);

            /** @var list<array{end: int, kind: string, meant: ?string, name: string, start: int}> */
            return self::sorted($this->native->check($locale));
        }

        return Checker::check($this->tree(), Language::tag($locale));
    }

    /**
     * What someone should look at in it, as a translation of `source`: an argument the source
     * needs and it does not (`missing_argument`), one it needs and the source does not
     * (`unknown_argument`), one it takes for something else (`other_argument_kind`), and the
     * same of markup (`missing_markup`, `unknown_markup`). Each with the name it is about and
     * its place.
     *
     * @return list<array{end: int, kind: string, meant: ?string, name: string, start: int}>
     */
    public function compare(self $source): array
    {
        if ($this->native !== null) {
            $native = $source->native ?? NativeMessage::parse($source->text, $source->syntax);

            /** @var list<array{end: int, kind: string, meant: ?string, name: string, start: int}> */
            return self::sorted($this->native->compare($native));
        }

        return Checker::compare($this->tree(), $source->tree());
    }

    /** @internal The message as the package's own engine reads it. */
    public function tree(): Tree
    {
        if ($this->tree !== null) {
            return $this->tree;
        }
        $tree = Tree::parse($this->text, $this->syntax === 'mf2');

        return $tree instanceof Tree ? $tree : throw new Unreadable('the message cannot be read', []);
    }

    /** @internal The message as the extension reads it. */
    public function native(): NativeMessage
    {
        return $this->native ?? NativeMessage::parse($this->text, $this->syntax);
    }
}
