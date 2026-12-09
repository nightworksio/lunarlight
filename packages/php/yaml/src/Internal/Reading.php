<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Document;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Reason;
use Lunarlight\Yaml\Style;
use Lunarlight\Yaml\YamlError;
use SensitiveParameter;

/**
 * A text being read: its characters, where each starts in bytes, and the bounds.
 *
 * @internal
 */
final class Reading
{
    /** A UTF-8 character, as RFC 3629 writes one. */
    private const string CHARACTER = '/\G(?:[\x00-\x7F]|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xED[\x80-\x9F][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})/';

    /** @var list<int> the byte each character starts at */
    private array $starts = [];

    private Spread $spent;

    private Building $document;

    public function __construct(#[SensitiveParameter] private readonly string $text, private readonly Options $options)
    {
        $this->spent = new Spread();
        $this->document = new Building();
    }

    /** The length of the text, in bytes. */
    public function length(): int
    {
        return \strlen($this->text);
    }

    public function error(Reason $reason, int $at): YamlError
    {
        $limit = match ($reason) {
            Reason::TooLarge, Reason::TooLong => $this->options->limits->mostBytes(),
            Reason::TooDeep => $this->options->limits->mostDepth(),
            Reason::TooMany => $this->options->values,
            default => null,
        };

        return new YamlError($reason, $this->text, $at, $limit);
    }

    /** The byte the character `index` starts at: the end of the text for one past it. */
    private function byte(int $index): int
    {
        return $this->starts[$index] ?? \strlen($this->text);
    }

    /**
     * Every document of the text, or, where `one` says so, its documents up to a second, which is
     * refused.
     *
     * @return list<Document>
     *
     * @throws YamlError
     */
    public function documents(bool $one): array
    {
        if (\strlen($this->text) > $this->options->limits->mostBytes()) {
            throw $this->error(Reason::TooLarge, $this->options->limits->mostBytes());
        }
        $documents = [];
        $parser = new Parser($this->characters());
        for (;;) {
            try {
                $event = $parser->next();
            } catch (ScanError $error) {
                throw $this->error(Reason::Syntax, $this->byte($error->mark->index));
            }
            if ($event === null) {
                return $documents;
            }
            $at = $this->byte($event->at->index);
            if ($event->kind === EventKind::DocumentStart && $one && $documents !== []) {
                throw $this->error(Reason::Documents, $at);
            }
            if ($event->kind === EventKind::DocumentEnd) {
                $documents[] = $this->document->finish();
                $this->document = new Building();
            }
            $refused = $this->take($event, $at);
            if ($refused !== null) {
                throw $this->error($refused, $at);
            }
        }
    }

    /**
     * The characters of the text, each with the byte it starts at kept. A text that is not UTF-8
     * is not YAML, which is a text of Unicode characters: it is refused at the first byte that is
     * no part of one.
     *
     * @return list<string>
     *
     * @throws YamlError
     */
    private function characters(): array
    {
        if (!mb_check_encoding($this->text, 'UTF-8')) {
            $at = 0;
            while (preg_match(self::CHARACTER, $this->text, $found, 0, $at) === 1) {
                $at += \strlen($found[0]);
            }
            throw $this->error(Reason::Syntax, $at);
        }
        $characters = mb_str_split($this->text, 1, 'UTF-8');
        $at = 0;
        foreach ($characters as $character) {
            $this->starts[] = $at;
            $at += \strlen($character);
        }

        return $characters;
    }

    /** Takes in one event of the parser, which is written at `at`. */
    private function take(Event $event, int $at): ?Reason
    {
        $document = $this->document;
        $mapping = $document->awaitingKey();
        switch ($event->kind) {
            case EventKind::Scalar:
            case EventKind::SequenceStart:
            case EventKind::MappingStart:
                if ($event->tagged && ($event->kind !== EventKind::Scalar || !$this->options->tags)) {
                    return Reason::Tag;
                }
                if ($event->kind === EventKind::Scalar) {
                    return $mapping === null
                        ? $this->scalar($event, $at)
                        : $this->key($mapping, $event, $at);
                }
                if ($mapping !== null) {
                    return Reason::Key;
                }

                return $this->open($event->anchor, $at, $event->kind === EventKind::SequenceStart);
            case EventKind::Alias:
                if ($mapping !== null) {
                    return Reason::Key;
                }
                $anchored = $document->anchored($event->anchor);
                if ($anchored instanceof Reason) {
                    return $anchored;
                }
                $refused = $this->reach($anchored->spread);
                if ($refused === null) {
                    $document->put($anchored->node);
                }

                return $refused;
            case EventKind::SequenceEnd:
            case EventKind::MappingEnd:
                // An end has the collection it ends open.
                $closed = array_pop($document->open);
                if ($closed !== null) {
                    $this->close($closed);
                }

                return null;
            default:
                return null;
        }
    }

    /** Counts a value of `spread` where the text stands, and refuses the first that passes a bound. */
    private function reach(Spread $spread): ?Reason
    {
        $this->spent = new Spread(
            $this->spent->values + $spread->values,
            $this->spent->bytes + $spread->bytes,
            $this->spent->levels,
        );
        $deepest = \count($this->document->open) + $spread->levels;
        $last = $this->document->innermost();
        if ($last !== null) {
            $last->deepest = max($last->deepest, $deepest);
        }
        if ($this->spent->values > $this->options->values) {
            return Reason::TooMany;
        }
        if ($this->spent->bytes > $this->options->limits->mostBytes()) {
            return Reason::TooLong;
        }

        return $deepest > $this->options->limits->mostDepth() ? Reason::TooDeep : null;
    }

    /** A scalar that is a key of `last`: the text it says, however it is written. */
    private function key(Open $last, Event $event, int $at): ?Reason
    {
        $text = $event->text;
        if ($event->style === Style::Plain && $text === '<<') {
            return Reason::MergeKey;
        }
        // Every key before this one has its member, its value read before this key.
        if (isset($last->members[$text])) {
            return Reason::DuplicateKey;
        }
        $spread = new Spread(1, \strlen($text));
        $refused = $this->reach($spread);
        if ($refused !== null) {
            return $refused;
        }
        if ($event->anchor !== 0) {
            // An alias to a key names the value the key's scalar is.
            $held = Scalar::held($text, $event->style);
            if ($held instanceof Reason) {
                return $held;
            }
            $node = $this->document->node($at, ...$held);
            self::written($node, $event);
            $this->document->anchors[$event->anchor] = new Anchored($node, $spread);
        }
        $last->key = $text;
        $last->keyAt = $at;
        $last->keyNext = false;

        return null;
    }

    /** A scalar that is a value. */
    private function scalar(Event $event, int $at): ?Reason
    {
        $spread = new Spread(1, \strlen($event->text));
        $refused = $this->reach($spread);
        if ($refused !== null) {
            return $refused;
        }
        // A tagged scalar is text, whatever its tag says.
        $held = $event->tagged ? ['string', $event->text] : Scalar::held($event->text, $event->style);
        if ($held instanceof Reason) {
            return $held;
        }
        $document = $this->document;
        $node = $document->node($at, ...$held);
        self::written($node, $event);
        // Its tag is as it is written, which white space and comments alone stand between and the
        // other properties.
        $node->tag = $event->tagged ? self::writtenTag($this->text, $at) : null;
        if ($event->anchor !== 0) {
            $document->anchors[$event->anchor] = new Anchored($node, $spread);
        }
        $document->put($node);

        return null;
    }

    /** A text `node` is says how `event` writes it, and whether it has an anchor. */
    private static function written(Stored $node, Event $event): void
    {
        if ($node->kind === 'string') {
            $node->style = $event->style;
            $node->anchored = $event->anchor !== 0;
        }
    }

    /**
     * The tag written among the properties that start at byte `at` of `text`: an anchor and a tag,
     * in either order, before the scalar, white space and comments between them. A tag is `!` and
     * what follows up to a space, a line end or a flow indicator, or a verbatim tag, `!<` up to its
     * `>`.
     */
    public static function writtenTag(#[SensitiveParameter] string $text, int $at): ?string
    {
        return self::properties($text, $at, PHP_INT_MAX)[0];
    }

    /**
     * The properties that start at byte `at` of `text`, an anchor and a tag in either order, white
     * space and comments between them, up to `most` of them: the tag among them as it is written,
     * and where the last of them ends, which is `at` where there are none.
     *
     * @return array{?string, int}
     */
    public static function properties(#[SensitiveParameter] string $text, int $at, int $most): array
    {
        $tag = null;
        $end = $at;
        $start = $at;
        for ($count = 0; $count < $most; $count++) {
            if (substr($text, $start, 2) === '!<') {
                $close = strpos($text, '>', $start);
                $past = $close === false ? \strlen($text) : $close + 1;
            } else {
                $past = $start + strcspn($text, " \t\n\r,[]{}", $start);
            }
            $property = substr($text, $start, $past - $start);
            if (str_starts_with($property, '!')) {
                $tag = $property;
            } elseif (!str_starts_with($property, '&')) {
                return [$tag, $end];
            }
            $end = $past;
            $start = self::blanks($text, $past);
        }

        return [$tag, $end];
    }

    /**
     * Where the scalar whose properties start at byte `at` starts itself: past them, and the white
     * space and the comments that may stand between them and it. A scalar with no properties
     * starts at `at`.
     */
    public static function own(#[SensitiveParameter] string $text, int $at): int
    {
        $end = self::properties($text, $at, PHP_INT_MAX)[1];

        return $end === $at ? $at : self::blanks($text, $end);
    }

    /** Byte `at` of `text` moved past white space, line ends and comments. */
    private static function blanks(#[SensitiveParameter] string $text, int $at): int
    {
        $at += strspn($text, " \t\n\r", $at);
        while (($text[$at] ?? '') === '#') {
            $at += strcspn($text, "\n\r", $at);
            $at += strspn($text, " \t\n\r", $at);
        }

        return $at;
    }

    /** A sequence or a mapping starts. */
    private function open(int $anchor, int $at, bool $sequence): ?Reason
    {
        $before = $this->spent;
        $refused = $this->reach(new Spread(1, 0, 1));
        if ($refused !== null) {
            return $refused;
        }
        $document = $this->document;
        // Its items and members are known when it closes.
        $node = $document->node($at, 'null', null);
        $document->open[] = new Open($node, $anchor, $before, $sequence, \count($document->open) + 1);

        return null;
    }

    /** The sequence or mapping `closed`, the innermost, ends. */
    private function close(Open $closed): void
    {
        $document = $this->document;
        $closed->node->kind = $closed->sequence ? 'sequence' : 'mapping';
        $closed->node->value = $closed->sequence ? $closed->items : $closed->members;
        $parent = $document->innermost();
        if ($parent !== null) {
            $parent->deepest = max($parent->deepest, $closed->deepest);
        }
        if ($closed->anchor !== 0) {
            $spread = new Spread(
                $this->spent->values - $closed->before->values,
                $this->spent->bytes - $closed->before->bytes,
                $closed->deepest - \count($document->open),
            );
            $document->anchors[$closed->anchor] = new Anchored($closed->node, $spread);
        }
        $document->put($closed->node);
    }
}
