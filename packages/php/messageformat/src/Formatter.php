<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Closure;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Locale\Tag;
use Lunarlight\MessageFormat\Internal\Bridge;
use Lunarlight\MessageFormat\Internal\Given;
use Lunarlight\MessageFormat\Internal\Nfc;
use Lunarlight\MessageFormat\Internal\Writing;
use SensitiveParameter;
use Throwable;
use TypeError;
use ValueError;

/**
 * Writes messages for a locale.
 *
 * There is always an answer: what could not be written has its source in the place of it, in
 * braces, and what was wrong is in its errors.
 *
 * An application's own functions are one callable, given the name of the function and what it
 * is called with: `locale`, `operand` (what the function before it resolved to, or `null`),
 * `options` and `variable`, the names of the options whose value is a variable's. It answers
 * `null` where it has no function of that name, the name of an error where the function
 * refuses, and else what the function resolved to: `value` and `text` at least, and
 * `text_error` in place of `text` where it cannot be written, with `options`, `chooses` (the
 * keys of the variants it chooses, best first), `direction` and `errors` where it has them. A
 * number is a {@see Number}. An error it names is any kind but `syntax_error`, which is the
 * reader's alone, and `too_many_calls`, which is the formatter's: one that names either is
 * refused with a {@see ValueError}. Whatever the callable throws is thrown from `format` once the
 * message is written. Its names should have a namespace, as in `shop:price`.
 */
final readonly class Formatter
{
    /**
     * How many bytes of values are written before the rest are left out. A short message can use a
     * long value very often.
     */
    public const int MOST_BYTES = 1_048_576;

    /**
     * How many times one message calls the application's functions: a call past it is not made,
     * and is a `too_many_calls` error.
     */
    public const int MOST_CALLS = Writing::MOST_CALLS;

    private Tag $tag;

    /** @var ?Closure(string, array<string, mixed>): mixed */
    private ?Closure $functions;

    /**
     * A formatter for `locale`. With `isolate`, the characters are written that keep the
     * direction of a value from moving the text around it; where it is `null` they are, in MF2
     * and not in MF1. A page has its own way: the `dir` of an element.
     *
     * @param ?callable(string, array<string, mixed>): mixed $functions the application's own functions
     *
     * @throws ValueError where `locale` is no language tag
     */
    public function __construct(
        #[SensitiveParameter]
        string $locale,
        private ?bool $isolate = null,
        ?callable $functions = null,
    ) {
        $this->functions = $functions === null ? null : $functions(...);
        $this->tag = Language::tag($locale);
    }

    /**
     * Whether a number, a list and a date are written as the locale writes them, which needs
     * the data of ICU: this package carries none, so a number has plain digits, a list has
     * commas, and a date cannot be written.
     */
    public static function localizes(): bool
    {
        return false;
    }

    /**
     * `message`, written with `arguments`, its values by name: an `int`, a `float` or a
     * {@see Number} is a number, a string is text, and a list of strings is a list.
     *
     * @param array<array-key, mixed> $arguments
     *
     * @throws TypeError|ValueError where a value is none a message takes
     * @throws Throwable whatever the functions threw
     */
    public function format(Message $message, #[SensitiveParameter] array $arguments = []): Formatted
    {
        $given = [];
        foreach ($arguments as $name => $value) {
            $given[Nfc::normal(Utf8::lossy((string) $name))] = Given::value($value);
        }
        $bridge = $this->functions === null ? null : new Bridge($this->functions);
        $writing = Writing::format($message->tree(), $this->tag, $given, $this->isolate, $bridge);
        if ($bridge?->thrown !== null) {
            throw $bridge->thrown;
        }

        return Formatted::written($writing->text, $writing->parts, $writing->errors);
    }
}
