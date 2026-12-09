<?php

declare(strict_types=1);

namespace Lunarlight\Statement;

use Lunarlight\Native\Statement\Statement as NativeStatement;
use Lunarlight\Statement\Internal\Check;
use Lunarlight\Statement\Internal\Open;

/**
 * One statement of a file, as the model writes it in every language: the account, the period,
 * the balances, every entry and what the reader remarked. The vectors in `vectors/statement`
 * say what each field holds.
 */
final readonly class Statement
{
    /** @internal */
    public function __construct(private ?Open $own, private ?NativeStatement $native) {}

    /**
     * The statement with every key present, `null` where the file states nothing.
     *
     * @return array<string, mixed>
     */
    public function toArray(): array
    {
        if ($this->own !== null) {
            return $this->own->written();
        }
        /** @var array<string, mixed> */
        return $this->native()->toArray();
    }

    /**
     * The statement as JSON, as every language writes it. Unlike {@see self::toArray()}, it tells
     * the empty `raw` of an entry, an object, from an empty list.
     */
    public function toJson(): string
    {
        if ($this->own === null) {
            return $this->native()->toJson();
        }
        return json_encode(
            $this->own->written(true),
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS,
        );
    }

    /**
     * Whether the opening balance plus every entry is the closing balance: `'balanced'`,
     * `['unchecked' => <why>]` where there is nothing to check against, or `['unbalanced' =>
     * ['difference' => ['minor' => …, 'currency' => …]]]` where they do not add up, the difference
     * being what would have to be added to the entries. `<why>` is `no_opening`, `no_closing`,
     * `currencies` or `out_of_range`.
     *
     * Each entry counts for what the account moved by: its `settled` amount where it has one, and
     * otherwise its `amount`. A statement that does not add up is an answer and no failure: the
     * file was read whole, and one statement of it may be unbalanced beside others that are not.
     *
     * @return 'balanced'|array{unchecked: string}|array{
     *     unbalanced: array{difference: array{minor: int, currency: string}},
     * }
     */
    public function check(): string|array
    {
        if ($this->own !== null) {
            return Check::of($this->own);
        }
        /**
         * @var 'balanced'|array{unchecked: string}|array{
         *     unbalanced: array{difference: array{minor: int, currency: string}},
         * }
         */
        return $this->native()->check();
    }

    /** The extension's statement, which it is where the package read none. */
    private function native(): NativeStatement
    {
        \assert($this->native !== null, 'a statement is read by the package or by the extension');

        return $this->native;
    }
}
