<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Cassette\Cassette;
use Lunarlight\Redact\Redactor;
use SensitiveParameter;

/**
 * Takes the credentials out.
 *
 * A list of a thousand notes has the same names a thousand times, so what was made of a text is
 * remembered.
 *
 * @internal
 */
final class Redact implements Message
{
    /** @var array<string, string> what was made of each text, by the text after a `#` */
    private array $texts = [];

    /** @var array<string, bool> whether what is under a name is a credential, as far as the name says */
    private array $names = [];

    public function __construct(private readonly Redactor $redactor) {}

    /** A string may hold a document of its own. A marker is put into one as JSON, which text is not. */
    public function text(#[SensitiveParameter] string $text): string
    {
        return $this->texts["#{$text}"] ??= Document::rewritten($text, $this) ?? $this->redacted($text);
    }

    /**
     * The name is asked about first, because it alone says no of most. Where it says yes the
     * value may still say no: `"pass": "ok"` is no password.
     */
    public function takes(string $name, #[SensitiveParameter] string $raw): bool
    {
        return $this->announces($name) && $this->under($name, (Json::decoded($raw) ?? [null])[0]);
    }

    public function announces(string $name): bool
    {
        return $this->names["#{$name}"] ??= Credentials::carries($name) || $this->under($name, 'a value');
    }

    public function line(#[SensitiveParameter] string $text): string
    {
        return Marked::outside($text, fn(string $piece): string => $this->redactor->text($piece));
    }

    public function header(string $name, #[SensitiveParameter] string $value): string
    {
        if (Credentials::carries($name)) {
            return Credentials::masked($name, $value);
        }

        return !Marked::alone($value) && $this->takes($name, Json::quoted($value))
            ? Cassette::REDACTED
            : $this->line($value);
    }

    /** Whether `value` goes whole, for being under `name`. */
    private function under(string $name, #[SensitiveParameter] mixed $value): bool
    {
        $member = $this->redactor->value((object) [$name => $value]);

        return \in_array(Cassette::REDACTED, (array) $member, true);
    }

    /** `text`, which is no JSON document. A line of it may hold one, as in a stream of events. */
    private function redacted(#[SensitiveParameter] string $text): string
    {
        preg_match_all('/[^\n]*\n|[^\n]+\z/', $text, $lines);
        $written = '';
        foreach ($lines[0] as $line) {
            $at = strcspn($line, '{[');
            $document = Document::rewritten(substr($line, $at), $this);
            $written .= $document === null ? $line : substr($line, 0, $at) . $document;
        }

        return $this->redactor->text($written);
    }
}
