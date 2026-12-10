<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * The XML of a CAMT message, read an event at a time. A document type is refused where it stands,
 * and a reference resolves only where it is one of the five XML itself defines or a character by
 * its number, so nothing a document declares is ever expanded and nothing outside it is ever
 * named.
 *
 * An event is an {@see XmlElement} that starts, {@see Xml::END}, an {@see XmlText}, {@see Xml::EOF},
 * or {@see Xml::OTHER}: a declaration, an instruction, a comment, or the space around the root.
 *
 * @internal
 */
final class Xml
{
    public const string END = 'end';

    public const string EOF = 'eof';

    public const string OTHER = 'other';

    /** The characters XML does not allow. */
    private const string UNALLOWED = '/[^\t\n\r\x{20}-\x{D7FF}\x{E000}-\x{FFFD}\x{10000}-\x{10FFFF}]/u';

    /** A name, read where it starts: the characters of names that a CAMT message can hold. */
    private const string NAME = '/\G[A-Za-z_:\x{C0}-\x{D7FF}\x{F900}-\x{FFFD}\x{10000}-\x{10FFFF}]'
        . '[-A-Za-z0-9_:.\x{B7}\x{C0}-\x{D7FF}\x{F900}-\x{FFFD}\x{10000}-\x{10FFFF}]*/u';

    private const array NAMED = ['amp' => '&', 'lt' => '<', 'gt' => '>', 'quot' => '"', 'apos' => "'"];

    private int $at = 0;

    /** @var list<string> the names of the elements that are open */
    private array $open = [];

    private bool $rooted = false;

    private bool $closing = false;

    /** Where the first character XML does not allow is, if anywhere. */
    private readonly int $unallowed;

    public function __construct(#[SensitiveParameter] public readonly string $text, public readonly int $depth)
    {
        $this->unallowed = preg_match(self::UNALLOWED, $text, $found, PREG_OFFSET_CAPTURE) === 1
            ? $found[0][1]
            : \PHP_INT_MAX;
    }

    /**
     * The next event of the document.
     *
     * @throws XmlRefusal
     */
    public function read(): XmlElement|XmlText|string
    {
        $event = $this->step();
        if ($this->unallowed < $this->at) {
            throw new XmlRefusal('malformed', $this->unallowed);
        }

        return $event;
    }

    /**
     * `element`, which was just read, with everything in it, read to its end.
     *
     * @throws XmlRefusal
     */
    public function complete(XmlElement $element): XmlElement
    {
        $open = [$element];
        while ($open !== []) {
            $inner = $open[\count($open) - 1];
            $event = $this->read();
            if ($event instanceof XmlElement) {
                $inner->content[] = $event;
                $open[] = $event;
            } elseif ($event === self::END) {
                array_pop($open);
            } elseif ($event instanceof XmlText) {
                $inner->content[] = $event;
            }
        }

        return $element;
    }

    /** The name that starts `at` bytes into `text`, or nothing where none does. */
    public static function nameAt(#[SensitiveParameter] string $text, int $at): ?string
    {
        return $at <= \strlen($text) && preg_match(self::NAME, $text, $found, 0, $at) === 1 ? $found[0] : null;
    }

    /** @throws XmlRefusal */
    private function step(): XmlElement|XmlText|string
    {
        $text = $this->text;
        if ($this->closing) {
            $this->closing = false;
            array_pop($this->open);

            return self::END;
        }
        $at = $this->at;
        if ($at >= \strlen($text)) {
            if ($this->open !== []) {
                throw new XmlRefusal('malformed', \strlen($text));
            }
            if (!$this->rooted) {
                throw new XmlRefusal('no_root', \strlen($text));
            }

            return self::EOF;
        }
        if ($text[$at] !== '<') {
            return $this->characters($at);
        }
        if (self::startsAt($text, '<?', $at)) {
            $this->at = $this->past($at, 2, '?>');

            return self::OTHER;
        }
        if (self::startsAt($text, '<!--', $at)) {
            $this->at = $this->past($at, 4, '-->');

            return self::OTHER;
        }
        if (self::startsAt($text, '<![CDATA[', $at)) {
            $end = $this->past($at, 9, ']]>');
            if ($this->open === []) {
                throw new XmlRefusal('malformed', $at);
            }
            $this->at = $end;
            $said = (string) preg_replace('/\r\n?/', "\n", substr($text, $at + 9, $end - 3 - $at - 9));

            return new XmlText($said, $at);
        }
        if (self::startsAt($text, '<!DOCTYPE', $at)) {
            throw new XmlRefusal('doctype', $at);
        }
        if (self::startsAt($text, '</', $at)) {
            return $this->close($at);
        }

        return $this->opening($at);
    }

    /**
     * Where the first `close` ends that is past the `opened` bytes that open what starts at `at`.
     *
     * @throws XmlRefusal
     */
    private function past(int $at, int $opened, #[SensitiveParameter] string $close): int
    {
        $end = strpos($this->text, $close, $at + $opened);

        return $end === false ? throw new XmlRefusal('malformed', $at) : $end + \strlen($close);
    }

    /** @throws XmlRefusal */
    private function characters(int $at): XmlText|string
    {
        $text = $this->text;
        $next = strpos($text, '<', $at);
        $end = $next === false ? \strlen($text) : $next;
        $raw = substr($text, $at, $end - $at);
        if ($this->unallowed < $end) {
            throw new XmlRefusal('malformed', $this->unallowed);
        }
        $this->at = $end;
        if ($this->open === []) {
            $written = strspn($raw, " \t\n\r");
            if ($written < \strlen($raw)) {
                throw new XmlRefusal('malformed', $at + $written);
            }

            return self::OTHER;
        }
        $close = strpos($raw, ']]>');
        if ($close !== false) {
            throw new XmlRefusal('malformed', $at + $close);
        }

        return new XmlText(self::decoded($raw, $at, false), $at);
    }

    /** @throws XmlRefusal */
    private function close(int $at): string
    {
        $text = $this->text;
        $name = self::nameAt($text, $at + 2);
        $end = strpos($text, '>', $at);
        // Only white space stands between the name and the `>`, and a run of it stops there at the
        // latest, as no name holds a `>`.
        if (
            $name === null || $end === false
            || strspn($text, " \t\n\r", $at + 2 + \strlen($name)) !== $end - $at - 2 - \strlen($name)
        ) {
            throw new XmlRefusal('malformed', $at);
        }
        if ($this->open === [] || $this->open[\count($this->open) - 1] !== $name) {
            throw new XmlRefusal('malformed', $at);
        }
        array_pop($this->open);
        $this->at = $end + 1;

        return self::END;
    }

    /** @throws XmlRefusal */
    private function opening(int $at): XmlElement
    {
        $text = $this->text;
        if ($this->open === [] && $this->rooted) {
            throw new XmlRefusal('malformed', $at);
        }
        if (\count($this->open) >= $this->depth) {
            throw new XmlRefusal('too_deep', $at);
        }
        $name = self::nameAt($text, $at + 1) ?? throw new XmlRefusal('malformed', $at);
        $place = $at + 1 + \strlen($name);
        $attributes = [];
        $names = [];
        while (true) {
            $spaced = self::spaceAt($text, $place);
            $place += strspn($text, " \t\n\r", $place);
            if (self::startsAt($text, '/>', $place) || ($text[$place] ?? '') === '>') {
                break;
            }
            $attribute = $spaced ? self::nameAt($text, $place) : null;
            if ($attribute === null || isset($names[$attribute])) {
                throw new XmlRefusal('malformed', $place);
            }
            $names[$attribute] = true;
            $place += \strlen($attribute);
            $place += strspn($text, " \t\n\r", $place);
            if (($text[$place] ?? '') !== '=') {
                throw new XmlRefusal('malformed', $place);
            }
            ++$place;
            $place += strspn($text, " \t\n\r", $place);
            $quote = $text[$place] ?? '';
            $closing = $quote === '"' || $quote === "'" ? strpos($text, $quote, $place + 1) : false;
            $raw = $closing === false ? '<' : substr($text, $place + 1, $closing - $place - 1);
            if (str_contains($raw, '<')) {
                throw new XmlRefusal('malformed', $place);
            }
            $attributes[] = new XmlAttribute(self::local($attribute), self::decoded($raw, $place + 1, true));
            $place = (int) $closing + 1;
        }
        $empty = self::startsAt($text, '/>', $place);
        $this->at = $place + ($empty ? 2 : 1);
        $this->open[] = $name;
        $this->rooted = true;
        $this->closing = $empty;

        return new XmlElement(self::local($name), $attributes, $at);
    }

    /** Whether `text` goes on with `prefix` at `at`. */
    private static function startsAt(#[SensitiveParameter] string $text, string $prefix, int $at): bool
    {
        return substr($text, $at, \strlen($prefix)) === $prefix;
    }

    private static function spaceAt(#[SensitiveParameter] string $text, int $at): bool
    {
        return \in_array($text[$at] ?? '', [' ', "\t", "\n", "\r"], true);
    }

    /** The part of `name` after its prefix. */
    private static function local(string $name): string
    {
        $colon = strpos($name, ':');

        return $colon === false ? $name : substr($name, $colon + 1);
    }

    /**
     * What `raw`, which starts at `at`, says: its references resolved, and its line ends one `\n`.
     * In an attribute, a tab and a line end are a space, as XML normalises a value.
     *
     * @throws XmlRefusal
     */
    private static function decoded(#[SensitiveParameter] string $raw, int $at, bool $attribute): string
    {
        $said = '';
        $length = \strlen($raw);
        for ($place = 0; $place < $length;) {
            $plain = strcspn($raw, "\r&" . ($attribute ? "\n\t" : ''), $place);
            if ($plain > 0) {
                $said .= substr($raw, $place, $plain);
                $place += $plain;

                continue;
            }
            $glyph = $raw[$place];
            if ($glyph === "\r") {
                $said .= $attribute ? ' ' : "\n";
                $place += ($raw[$place + 1] ?? '') === "\n" ? 2 : 1;

                continue;
            }
            if ($glyph !== '&') {
                $said .= ' ';
                ++$place;

                continue;
            }
            $end = strpos($raw, ';', $place);
            $name = $end === false ? '' : substr($raw, $place + 1, $end - $place - 1);
            if (preg_match('/^#(?:[0-9]+|x[0-9A-Fa-f]+)$/D', $name) === 1) {
                $point = str_starts_with($name, '#x') ? hexdec(substr($name, 2)) : (float) substr($name, 1);
                $character = $point <= 0x10FFFF ? Utf8::chr((int) $point) : "\0";
                if (($point >= 0xD800 && $point < 0xE000) || preg_match(self::UNALLOWED, $character) === 1) {
                    throw new XmlRefusal('malformed', $at + $place);
                }
                $said .= $character;
            } elseif (isset(self::NAMED[$name])) {
                $said .= self::NAMED[$name];
            } elseif ($name !== '' && self::nameAt($name, 0) === $name) {
                throw new XmlRefusal('entity', $at + $place);
            } else {
                throw new XmlRefusal('malformed', $at + $place);
            }
            $place = (int) $end + 1;
        }

        return $said;
    }
}
