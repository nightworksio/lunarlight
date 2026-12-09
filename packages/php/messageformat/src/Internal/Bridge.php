<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\MessageFormat\Number;
use SensitiveParameter;
use Throwable;
use TypeError;
use ValueError;

/**
 * The application's functions, through its callable, which is given the name of the function
 * and what it is called with, and answers `null` where it has no function of that name, the
 * name of an error where the function refuses, and else what the function resolved to.
 *
 * What it throws is kept, and thrown once the message is written: the call is an unsupported
 * operation, and so is every call after it.
 *
 * @internal
 */
final class Bridge
{
    public ?Throwable $thrown = null;

    /** @param callable(string, array<string, mixed>): mixed $callable */
    public function __construct(#[SensitiveParameter] private readonly mixed $callable) {}

    /** @return ?string what the function resolved to, the kind of error, or nothing where there is no such function */
    public function call(string $name, Call $call): Resolved|string|null
    {
        if ($this->thrown !== null) {
            return 'unsupported_operation';
        }
        try {
            return $this->answer($name, $call);
        } catch (Throwable $thrown) {
            $this->thrown = $thrown;

            return 'unsupported_operation';
        }
    }

    private function answer(string $name, Call $call): Resolved|string|null
    {
        $asked = [
            'locale' => (string) $call->locale,
            'operand' => $call->operand === null ? null : self::resolved($call->operand),
            'options' => $call->options,
            'variable' => $call->variable,
        ];
        $answer = ($this->callable)($name, $asked);
        if ($answer === null) {
            return null;
        }
        if (\is_string($answer) && Utf8::is($answer)) {
            return self::kind($answer);
        }
        if (!\is_array($answer)) {
            throw new TypeError('a function answers null, an error or what it resolved to');
        }

        return self::read($answer);
    }

    /** @return array<string, mixed> `resolved` as the functions are given it */
    private static function resolved(Resolved $resolved): array
    {
        $value = $resolved->value;

        return [
            'value' => $value instanceof Decimal ? Number::decimal($value) : $value,
            'options' => $resolved->options,
            'text' => $resolved->textError === null ? $resolved->text : null,
            'text_error' => $resolved->textError,
            'chooses' => $resolved->chooses,
            'direction' => $resolved->direction,
            'errors' => $resolved->errors,
        ];
    }

    /** The kind of error named `name`. */
    private static function kind(string $name): string
    {
        if (!\in_array($name, Mistake::KINDS, true)) {
            throw new ValueError("{$name} is no kind of error a function gives");
        }

        return $name;
    }

    /**
     * What a function resolved to, from what it answered: `value` and `text` at least, and
     * `text_error` in place of `text` where it cannot be written.
     *
     * @param array<mixed> $answer
     */
    private static function read(#[SensitiveParameter] array $answer): Resolved
    {
        $value = $answer['value'] ?? throw new TypeError('a function resolves to a value');
        $options = [];
        if (\is_array($answer['options'] ?? null)) {
            foreach ($answer['options'] as $option => $text) {
                $options[(string) $option] = self::text($text) ?? throw new TypeError('an option is text');
            }
            ksort($options, SORT_STRING);
        }
        $text = self::text($answer['text'] ?? null);
        $error = self::text($answer['text_error'] ?? null);
        if ($text === null && $error === null) {
            throw new TypeError('a function resolves to a text or a text_error');
        }
        $error = $text === null ? self::kind((string) $error) : null;
        $chooses = \is_array($answer['chooses'] ?? null) ? self::texts($answer['chooses']) : null;
        $direction = self::text($answer['direction'] ?? null);
        if ($direction !== null && $direction !== 'ltr' && $direction !== 'rtl') {
            throw new ValueError("{$direction} is no direction; it is ltr or rtl");
        }
        $errors = \is_array($answer['errors'] ?? null)
            ? Lists::map(self::kind(...), self::texts($answer['errors']))
            : [];

        // The value is read last, as the extension reads it, so that each says the same of an answer with two faults.
        return new Resolved(Given::value($value), $text ?? '', $error, $options, $chooses, $direction, $errors);
    }

    /** The text `value` is, where it is UTF-8 text. */
    private static function text(#[SensitiveParameter] mixed $value): ?string
    {
        return \is_string($value) && Utf8::is($value) ? $value : null;
    }

    /**
     * @param array<mixed> $list
     *
     * @return list<string>
     */
    private static function texts(#[SensitiveParameter] array $list): array
    {
        return array_values(Lists::map(
            static fn(
                #[SensitiveParameter]
                mixed $text,
            ): string => self::text($text)
                ?? throw new TypeError('a list of strings was expected'),
            $list,
        ));
    }
}
