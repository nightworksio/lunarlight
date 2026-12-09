<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * YAML's events, from the scanner's tokens: the parser of `saphyr-parser` 0.4.1, which the Rust
 * crate reads with, written again here so that each text gives the same events at the same places,
 * its refusals included. Its licence is in `LICENSE-saphyr-parser.txt`.
 *
 * @internal
 */
final class Parser
{
    private readonly Scanner $scanner;

    /** @var list<State|Marker> the states to come back to, as collections close */
    private array $states = [];

    private State|Marker $state = State::StreamStart;

    private ?Token $token = null;

    /** @var array<string, int> each anchor's number, by its name: an anchor set again has a new one */
    private array $anchors = [];

    private int $anchorIdCount = 1;

    /** @var array<string, true> the handles the `%TAG` directives of the document declare */
    private array $tags = [];

    private bool $streamEndEmitted = false;

    /** @param list<string> $chars */
    public function __construct(#[SensitiveParameter] array $chars)
    {
        $this->scanner = new Scanner($chars);
    }

    /** The next event, or nothing once the stream has ended. */
    public function next(): ?Event
    {
        if ($this->streamEndEmitted) {
            return null;
        }
        $event = $this->stateMachine();
        $this->streamEndEmitted = $event->kind === EventKind::StreamEnd;

        return $event;
    }

    private function peekToken(): Token
    {
        return $this->token ??= $this->scanner->next();
    }

    private function fetchToken(): Token
    {
        $token = $this->peekToken();
        $this->token = null;

        return $token;
    }

    private function skip(): void
    {
        $this->token = null;
    }

    private function popState(): void
    {
        // Each state that is popped was pushed by the one that left it.
        $this->state = array_pop($this->states) ?? $this->state;
    }

    /** A scalar that says nothing, at `at`: a value written as nothing at all. */
    private static function empty(Marker $at): Event
    {
        return new Event(EventKind::Scalar, $at);
    }

    private function stateMachine(): Event
    {
        $state = $this->state;
        if ($state instanceof Marker) {
            $this->state = State::FlowSequenceEntry;

            return new Event(EventKind::MappingEnd, $state);
        }

        return match ($state) {
            State::StreamStart => $this->streamStart(),
            State::DocumentStart => $this->documentStart(),
            State::DocumentContent => $this->documentContent(),
            State::DocumentEnd => $this->documentEnd(),
            State::BlockNode => $this->parseNode(true, false),
            State::BlockMappingFirstKey => $this->blockMappingKey(true),
            State::BlockMappingKey => $this->blockMappingKey(false),
            State::BlockMappingValue => $this->blockMappingValue(),
            State::BlockSequenceFirstEntry => $this->blockSequenceEntry(true),
            State::BlockSequenceEntry => $this->blockSequenceEntry(false),
            State::FlowSequenceFirstEntry => $this->flowSequenceEntry(true),
            State::FlowSequenceEntry => $this->flowSequenceEntry(false),
            State::FlowMappingFirstKey => $this->flowMappingKey(true),
            State::FlowMappingKey => $this->flowMappingKey(false),
            State::FlowMappingValue => $this->flowMappingValue(false),
            State::IndentlessSequenceEntry => $this->indentlessSequenceEntry(),
            State::FlowSequenceEntryMappingKey => $this->flowSequenceEntryMappingKey(),
            State::FlowSequenceEntryMappingValue => $this->flowSequenceEntryMappingValue(),
            State::FlowMappingEmptyValue => $this->flowMappingValue(true),
        };
    }

    private function streamStart(): Event
    {
        // The scanner's first token is always the start of the stream.
        $token = $this->fetchToken();
        $this->state = State::DocumentStart;

        return new Event(EventKind::StreamStart, $token->start);
    }

    private function documentStart(): Event
    {
        while (\in_array($this->peekToken()->kind, [TokenKind::DocumentEnd, TokenKind::ByteOrderMark], true)) {
            $this->skip();
        }
        $token = $this->peekToken();
        switch ($token->kind) {
            case TokenKind::StreamEnd:
                // The parser is asked for nothing more.
                $this->skip();

                return new Event(EventKind::StreamEnd, $token->start);
            case TokenKind::VersionDirective:
            case TokenKind::TagDirective:
            case TokenKind::ReservedDirective:
            case TokenKind::DocumentStart:
                return $this->explicitDocumentStart();
            default:
                // Only a document that starts the stream or follows `...` may start without
                // `---`: the end of any other is refused unless `---` or the end follows it.
                $this->processDirectives();
                $this->states[] = State::DocumentEnd;
                $this->state = State::BlockNode;

                return new Event(EventKind::DocumentStart, $token->start);
        }
    }

    private function processDirectives(): void
    {
        $version = false;
        $tags = [];
        for (;;) {
            $token = $this->peekToken();
            if ($token->kind === TokenKind::VersionDirective) {
                if ($version) {
                    throw new ScanError($token->start, 'duplicate version directive');
                }
                $version = true;
            } elseif ($token->kind === TokenKind::TagDirective) {
                if (isset($tags[$token->text])) {
                    throw new ScanError(
                        $token->start,
                        'the TAG directive must only be given at most once per handle in the same document',
                    );
                }
                $tags[$token->text] = true;
            } elseif ($token->kind !== TokenKind::ReservedDirective) {
                break;
            }
            $this->skip();
        }
        $this->tags = [...$this->tags, ...$tags];
    }

    private function explicitDocumentStart(): Event
    {
        $this->processDirectives();
        $token = $this->peekToken();
        if ($token->kind === TokenKind::DocumentStart) {
            $this->states[] = State::DocumentEnd;
            $this->state = State::DocumentContent;
            $this->skip();

            return new Event(EventKind::DocumentStart, $token->start);
        }
        throw new ScanError(
            $token->start,
            $token->kind === TokenKind::ByteOrderMark
                ? 'a byte order mark must not appear inside a document'
                : 'did not find expected <document start>',
        );
    }

    private function documentContent(): Event
    {
        $token = $this->peekToken();
        switch ($token->kind) {
            case TokenKind::VersionDirective:
            case TokenKind::TagDirective:
            case TokenKind::ReservedDirective:
            case TokenKind::DocumentStart:
            case TokenKind::DocumentEnd:
            case TokenKind::ByteOrderMark:
            case TokenKind::StreamEnd:
                $this->popState();

                return self::empty($token->start);
            default:
                return $this->parseNode(true, false);
        }
    }

    private function documentEnd(): Event
    {
        // A byte order mark ends the document, and only more of them, comments, or document
        // markers may follow it.
        $first = $this->peekToken();
        if ($first->kind === TokenKind::ByteOrderMark) {
            while ($this->peekToken()->kind === TokenKind::ByteOrderMark) {
                $this->skip();
            }
            if (!\in_array(
                $this->peekToken()->kind,
                [TokenKind::DocumentStart, TokenKind::DocumentEnd, TokenKind::StreamEnd],
                true,
            )) {
                throw new ScanError($first->start, 'a byte order mark must not appear inside a document');
            }
        }
        $token = $this->peekToken();
        $explicitEnd = $token->kind === TokenKind::DocumentEnd;
        if ($explicitEnd) {
            $this->skip();
        }
        $this->tags = [];
        $this->state = State::DocumentStart;
        if (!$explicitEnd) {
            $next = $this->peekToken();
            if (\in_array(
                $next->kind,
                [TokenKind::VersionDirective, TokenKind::TagDirective, TokenKind::ReservedDirective],
                true,
            )) {
                throw new ScanError($next->start, 'missing explicit document end marker before directive');
            }
            if ($next->kind !== TokenKind::DocumentStart && $next->kind !== TokenKind::StreamEnd) {
                // Trailing content is refused here rather than in the next document.
                throw new ScanError($next->start, 'did not find expected <document start>');
            }
        }

        return new Event(EventKind::DocumentEnd, $token->start);
    }

    private function registerAnchor(#[SensitiveParameter] string $name): int
    {
        $id = $this->anchorIdCount++;
        $this->anchors[$name] = $id;

        return $id;
    }

    private function parseNode(bool $block, bool $indentlessSequence): Event
    {
        $anchor = 0;
        $tagged = false;
        $first = $this->peekToken();
        $start = $first->start;
        if ($first->kind === TokenKind::Alias) {
            $this->popState();
            $this->fetchToken();
            $id = $this->anchors[$first->text]
                ?? throw new ScanError($first->start, 'while parsing node, found unknown anchor');

            return new Event(EventKind::Alias, $start, $id, end: $first->end);
        }
        // Where the last property ends, which a scalar written as nothing after them ends at.
        $properties = $start;
        if ($first->kind === TokenKind::Anchor) {
            $this->fetchToken();
            $anchor = $this->registerAnchor($first->text);
            $properties = $first->end;
            $tag = $this->peekToken();
            if ($tag->kind === TokenKind::Tag) {
                $this->fetchToken();
                $this->resolveTag($first, $tag);
                $tagged = true;
                $properties = $tag->end;
            }
        } elseif ($first->kind === TokenKind::Tag) {
            $this->fetchToken();
            $this->resolveTag($first, $first);
            $tagged = true;
            $properties = $first->end;
            $named = $this->peekToken();
            if ($named->kind === TokenKind::Anchor) {
                $this->fetchToken();
                $anchor = $this->registerAnchor($named->text);
                $properties = $named->end;
            }
        }
        $token = $this->peekToken();
        $kind = $token->kind;
        if ($kind === TokenKind::BlockEntry && $indentlessSequence) {
            $this->state = State::IndentlessSequenceEntry;

            return new Event(EventKind::SequenceStart, $start, $anchor, $tagged, end: $token->end);
        }
        if ($kind === TokenKind::Scalar) {
            $this->popState();
            $this->fetchToken();

            return new Event(EventKind::Scalar, $start, $anchor, $tagged, $token->text, $token->style, $token->end);
        }
        if ($kind === TokenKind::FlowSequenceStart) {
            $this->state = State::FlowSequenceFirstEntry;

            return new Event(EventKind::SequenceStart, $start, $anchor, $tagged, end: $token->end);
        }
        if ($kind === TokenKind::FlowMappingStart) {
            $this->state = State::FlowMappingFirstKey;

            return new Event(EventKind::MappingStart, $start, $anchor, $tagged, end: $token->end);
        }
        if ($kind === TokenKind::BlockSequenceStart && $block) {
            $this->state = State::BlockSequenceFirstEntry;

            return new Event(EventKind::SequenceStart, $start, $anchor, $tagged, end: $token->end);
        }
        if ($kind === TokenKind::BlockMappingStart && $block) {
            $this->state = State::BlockMappingFirstKey;

            return new Event(EventKind::MappingStart, $start, $anchor, $tagged, end: $token->end);
        }
        if ($tagged || $anchor > 0) {
            // An empty scalar may follow a tag or an anchor.
            $this->popState();

            return new Event(EventKind::Scalar, $start, $anchor, $tagged, end: $properties);
        }
        throw new ScanError($token->start, 'while parsing a node, did not find expected node content');
    }

    private function blockMappingKey(bool $first): Event
    {
        if ($first) {
            $this->fetchToken();
        }
        $token = $this->peekToken();
        switch ($token->kind) {
            case TokenKind::Key:
                $this->skip();
                $next = $this->peekToken();
                if (\in_array($next->kind, [TokenKind::Key, TokenKind::Value, TokenKind::BlockEnd], true)) {
                    $this->state = State::BlockMappingValue;

                    return self::empty($next->start);
                }
                $this->states[] = State::BlockMappingValue;

                return $this->parseNode(true, true);
            case TokenKind::Value:
                $this->state = State::BlockMappingValue;

                return self::empty($token->start);
            case TokenKind::BlockEnd:
                $this->popState();
                $this->skip();

                return new Event(EventKind::MappingEnd, $token->start);
            default:
                throw new ScanError($token->start, 'while parsing a block mapping, did not find expected key');
        }
    }

    private function blockMappingValue(): Event
    {
        $token = $this->peekToken();
        if ($token->kind === TokenKind::Value) {
            $this->skip();
            if (!\in_array($this->peekToken()->kind, [TokenKind::Key, TokenKind::Value, TokenKind::BlockEnd], true)) {
                $this->states[] = State::BlockMappingKey;

                return $this->parseNode(true, true);
            }
        }
        $this->state = State::BlockMappingKey;

        return self::empty($token->start);
    }

    private function flowMappingKey(bool $first): Event
    {
        if ($first) {
            $this->fetchToken();
        }
        $token = $this->peekToken();
        if ($token->kind !== TokenKind::FlowMappingEnd) {
            if (!$first) {
                if ($token->kind !== TokenKind::FlowEntry) {
                    throw new ScanError(
                        $token->start,
                        "while parsing a flow mapping, did not find expected ',' or '}'",
                    );
                }
                $this->skip();
            }
            $next = $this->peekToken();
            if ($next->kind === TokenKind::Key) {
                $this->skip();
                $after = $this->peekToken();
                if (\in_array(
                    $after->kind,
                    [TokenKind::Value, TokenKind::FlowEntry, TokenKind::FlowMappingEnd],
                    true,
                )) {
                    $this->state = State::FlowMappingValue;

                    return self::empty($after->start);
                }
                $this->states[] = State::FlowMappingValue;

                return $this->parseNode(false, false);
            }
            if ($next->kind === TokenKind::Value) {
                $this->state = State::FlowMappingValue;

                return self::empty($next->start);
            }
            if ($next->kind !== TokenKind::FlowMappingEnd) {
                $this->states[] = State::FlowMappingEmptyValue;

                return $this->parseNode(false, false);
            }
        }
        $this->popState();
        $this->skip();

        return new Event(EventKind::MappingEnd, $token->start, end: $token->end);
    }

    private function flowMappingValue(bool $isEmpty): Event
    {
        $token = $this->peekToken();
        if ($isEmpty) {
            $this->state = State::FlowMappingKey;

            return self::empty($token->start);
        }
        if ($token->kind === TokenKind::Value) {
            $this->skip();
            $kind = $this->peekToken()->kind;
            if ($kind !== TokenKind::FlowEntry && $kind !== TokenKind::FlowMappingEnd) {
                $this->states[] = State::FlowMappingKey;

                return $this->parseNode(false, false);
            }
        }
        $this->state = State::FlowMappingKey;

        return self::empty($token->start);
    }

    private function flowSequenceEntry(bool $first): Event
    {
        if ($first) {
            $this->fetchToken();
        }
        $token = $this->peekToken();
        if ($token->kind === TokenKind::FlowSequenceEnd) {
            $this->popState();
            $this->skip();

            return new Event(EventKind::SequenceEnd, $token->start, end: $token->end);
        }
        if (!$first) {
            if ($token->kind !== TokenKind::FlowEntry) {
                throw new ScanError($token->start, "while parsing a flow sequence, expected ',' or ']'");
            }
            $this->skip();
        }
        $next = $this->peekToken();
        if ($next->kind === TokenKind::FlowSequenceEnd) {
            $this->popState();
            $this->skip();

            return new Event(EventKind::SequenceEnd, $next->start, end: $next->end);
        }
        if ($next->kind === TokenKind::Key) {
            $this->state = State::FlowSequenceEntryMappingKey;
            $this->skip();

            return new Event(EventKind::MappingStart, $next->start);
        }
        $this->states[] = State::FlowSequenceEntry;

        return $this->parseNode(false, false);
    }

    private function indentlessSequenceEntry(): Event
    {
        $token = $this->peekToken();
        if ($token->kind !== TokenKind::BlockEntry) {
            $this->popState();

            return new Event(EventKind::SequenceEnd, $token->start);
        }
        $this->skip();
        if (\in_array(
            $this->peekToken()->kind,
            [TokenKind::BlockEntry, TokenKind::Key, TokenKind::Value, TokenKind::BlockEnd],
            true,
        )) {
            $this->state = State::IndentlessSequenceEntry;

            return self::empty($token->start);
        }
        $this->states[] = State::IndentlessSequenceEntry;

        return $this->parseNode(true, false);
    }

    private function blockSequenceEntry(bool $first): Event
    {
        if ($first) {
            $this->fetchToken();
        }
        $token = $this->peekToken();
        if ($token->kind === TokenKind::BlockEnd) {
            $this->popState();
            $this->skip();

            return new Event(EventKind::SequenceEnd, $token->start);
        }
        if ($token->kind !== TokenKind::BlockEntry) {
            throw new ScanError($token->start, "while parsing a block collection, did not find expected '-' indicator");
        }
        $this->skip();
        $kind = $this->peekToken()->kind;
        if ($kind === TokenKind::BlockEntry || $kind === TokenKind::BlockEnd) {
            $this->state = State::BlockSequenceEntry;

            return self::empty($token->start);
        }
        $this->states[] = State::BlockSequenceEntry;

        return $this->parseNode(true, false);
    }

    private function flowSequenceEntryMappingKey(): Event
    {
        $token = $this->peekToken();
        if (\in_array($token->kind, [TokenKind::Value, TokenKind::FlowEntry, TokenKind::FlowSequenceEnd], true)) {
            $this->skip();
            $this->state = State::FlowSequenceEntryMappingValue;

            return self::empty($token->start);
        }
        $this->states[] = State::FlowSequenceEntryMappingValue;

        return $this->parseNode(false, false);
    }

    private function flowSequenceEntryMappingValue(): Event
    {
        $token = $this->peekToken();
        if ($token->kind !== TokenKind::Value) {
            $this->state = $token->end;

            return self::empty($token->start);
        }
        $this->skip();
        $next = $this->peekToken();
        if ($next->kind === TokenKind::FlowEntry || $next->kind === TokenKind::FlowSequenceEnd) {
            $this->state = $next->end;

            return self::empty($next->start);
        }
        $this->states[] = $next->end;

        return $this->parseNode(false, false);
    }

    /**
     * Refuses a tag whose handle no directive declares. What the tag names is not needed: the
     * reader refuses every tag that is declared.
     *
     * @param Token $at the first token of the node, where a refusal is
     */
    private function resolveTag(Token $at, Token $tag): void
    {
        $handle = $tag->text;
        if ($handle === '!!' || ($handle === '' && $tag->suffix === '!') || isset($this->tags[$handle])) {
            return;
        }
        if (\strlen($handle) >= 2 && str_starts_with($handle, '!') && str_ends_with($handle, '!')) {
            throw new ScanError($at->start, "the handle wasn't declared");
        }
    }
}
