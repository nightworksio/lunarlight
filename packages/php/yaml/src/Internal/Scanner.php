<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * YAML's syntax as tokens, read a character at a time: the scanner of `saphyr-parser` 0.4.1, which
 * the Rust crate reads with, written again here so that each text gives the same tokens at the
 * same places, its refusals included. Its licence is in `LICENSE-saphyr-parser.txt`.
 *
 * The scanner is the lexer. YAML's grammar needs some context to cut a text into tokens, an
 * indentation and whether a scalar may yet be a key among it, so it is not error-free: the parser
 * finds what it does not.
 *
 * @internal
 */
final class Scanner
{
    private readonly Cursor $cursor;

    /** @var list<Token> tokens read and not yet handed out: one may yet need a key in front of it */
    private array $tokens = [];

    private bool $streamStartProduced = false;

    /** Where a `:` may follow a key with no space, as JSON writes one: after a quote or a bracket. */
    private int $adjacentValueAllowedAt = 0;

    private bool $simpleKeyAllowed = true;

    /** The key that may be next at the level the scanner is at: the stream's, or a flow collection's. */
    private SimpleKey $simpleKey;

    /** @var list<SimpleKey> the keys of the levels the scanner is inside */
    private array $outerKeys = [];

    private int $indent = -1;

    /** @var list<Indent> */
    private array $indents = [];

    private int $flowLevel = 0;

    /** How many tokens were handed out. */
    private int $tokensParsed = 0;

    /** @var list<bool> for each flow collection, whether a mapping has started in it */
    private array $flowMappingStarted = [];

    /**
     * @var list<?bool> for each flow collection, whether a mapping without braces is inside it,
     *                  and null for a mapping, which none may be in
     */
    private array $implicitFlowMappingStates = [];

    /** Where a comment cut a plain scalar off, which a line that continues it is refused at. */
    private ?Marker $interruptedPlainByComment = null;

    /** @param list<string> $chars */
    public function __construct(#[SensitiveParameter] array $chars)
    {
        $this->cursor = new Cursor($chars);
        $this->simpleKey = SimpleKey::none();
    }

    /** The next token. The parser asks for none past the end of the stream, which is the last one. */
    public function next(): Token
    {
        $token = $this->fetchMoreTokens();
        array_shift($this->tokens);
        ++$this->tokensParsed;

        return $token;
    }

    /** @return list<SimpleKey> every key that may be next, from the outermost level */
    private function simpleKeys(): array
    {
        return [...$this->outerKeys, $this->simpleKey];
    }

    private function push(TokenKind $kind, Marker $start, ?Marker $end = null): void
    {
        $this->tokens[] = new Token($kind, $start, $end ?? $start);
    }

    private function fetchNextToken(): void
    {
        if (!$this->streamStartProduced) {
            $this->fetchStreamStart();

            return;
        }
        $this->skipToNextToken();
        $this->staleSimpleKeys();
        $this->unrollIndent($this->cursor->col);
        $input = $this->cursor->input;
        if ($input->nextIsZ()) {
            if ($input->peekOpt() === "\0") {
                throw new ScanError($this->cursor->mark(), 'found unprintable character');
            }
            $this->fetchStreamEnd();

            return;
        }
        // Only the parser knows whether a byte order mark at the start of a line is between
        // documents. Anywhere else, it is inside one.
        if ($input->peek() === Characters::BOM) {
            if ($this->cursor->col === 0 && $this->flowLevel === 0) {
                $this->fetchByteOrderMark();

                return;
            }
            throw new ScanError($this->cursor->mark(), 'a byte order mark must not appear inside a document');
        }
        if ($this->cursor->col === 0) {
            if ($input->peek() === '%') {
                $this->fetchDirective();

                return;
            }
            if ($input->nextIsDocumentStart()) {
                $this->fetchDocumentIndicator(TokenKind::DocumentStart);

                return;
            }
            if ($input->nextIsDocumentEnd()) {
                $this->fetchDocumentIndicator(TokenKind::DocumentEnd);
                $this->cursor->skipWsToEol(true);
                if (!$input->nextIsBreakz()) {
                    throw new ScanError($this->cursor->mark(), 'invalid content after document end marker');
                }

                return;
            }
        }
        if ($this->cursor->col < $this->indent) {
            throw new ScanError($this->cursor->mark(), 'invalid indentation');
        }
        $c = $input->peek();
        $nc = $input->peekNth(1);
        $ends = Characters::isBlankOrBreakz($nc);
        match (true) {
            $c === '[' => $this->fetchFlowCollectionStart(TokenKind::FlowSequenceStart),
            $c === '{' => $this->fetchFlowCollectionStart(TokenKind::FlowMappingStart),
            $c === ']' => $this->fetchFlowCollectionEnd(TokenKind::FlowSequenceEnd),
            $c === '}' => $this->fetchFlowCollectionEnd(TokenKind::FlowMappingEnd),
            $c === ',' => $this->fetchFlowEntry(),
            $c === '-' && $ends => $this->fetchBlockEntry(),
            $c === '?' && $ends => $this->fetchKey(),
            $c === ':' && $ends => $this->fetchValue(),
            $c === ':' && $this->flowLevel > 0
                && (Characters::isFlow($nc) || $this->cursor->index === $this->adjacentValueAllowedAt)
                => $this->fetchFlowValue(),
            $c === '*' || $c === '&' => $this->fetchAnchor($c === '*'),
            $c === '!' => $this->fetchTag(),
            ($c === '|' || $c === '>') && $this->flowLevel === 0 => $this->fetchBlockScalar($c === '|'),
            $c === "'" || $c === '"' => $this->fetchFlowScalar($c === "'"),
            $c === '%' || $c === '@'
                || $c === '`' => throw new ScanError($this->cursor->mark(), 'unexpected character'),
            default => $this->fetchPlainScalar(),
        };
    }

    /** Reads on until the first token held can be handed out, and gives it. */
    private function fetchMoreTokens(): Token
    {
        for (;;) {
            $first = $this->tokens[0] ?? null;
            if ($first !== null) {
                // A key whose line has ended is staled, and a token that may yet be a key waits.
                $this->staleSimpleKeys();
                $waits = array_any(
                    $this->simpleKeys(),
                    fn(SimpleKey $key): bool => $key->possible && $key->tokenNumber === $this->tokensParsed,
                );
                if (!$waits) {
                    return $first;
                }
            }
            $this->fetchNextToken();
        }
    }

    /** Marks each key whose line has ended, or that is too long, and refuses one that had to be. */
    private function staleSimpleKeys(): void
    {
        foreach ($this->simpleKeys() as $key) {
            // Outside a flow collection, a simple key is on one line, and short.
            if (
                $key->possible
                && $this->flowLevel === 0
                && ($key->mark->line < $this->cursor->line || $key->mark->index + 1024 < $this->cursor->index)
            ) {
                if ($key->required) {
                    throw new ScanError($this->cursor->mark(), "simple key expect ':'");
                }
                $key->possible = false;
            }
        }
    }

    /** Skips white space, line ends and comments up to the next token. */
    private function skipToNextToken(): void
    {
        $input = $this->cursor->input;
        for (;;) {
            $c = $input->peek();
            if (
                $c === "\t"
                && $this->isWithinBlock()
                && $this->cursor->leadingWhitespace
                && $this->cursor->col < $this->indent
            ) {
                // A tab is no indentation: a line that has one there holds nothing else.
                $this->cursor->skipWsToEol(true);
                if (!$input->nextIsBreakz()) {
                    throw new ScanError(
                        $this->cursor->mark(),
                        'tabs disallowed within this context (block indentation)',
                    );
                }
            } elseif ($c === "\t" || $c === ' ') {
                $this->cursor->skipBlank();
            } elseif ($c === "\n" || $c === "\r") {
                $this->cursor->skipLinebreak();
                if ($this->flowLevel === 0) {
                    $this->simpleKeyAllowed = true;
                }
            } elseif ($c === '#') {
                $this->cursor->moved($input->skipWhileNonBreakz());
            } else {
                break;
            }
        }
        // A plain scalar a comment cut off may not go on, in a block, on the very next line.
        $interrupted = $this->interruptedPlainByComment;
        $this->interruptedPlainByComment = null;
        if (
            $interrupted !== null
            && $this->flowLevel === 0
            && $this->cursor->line === $interrupted->line + 1
            && $this->cursor->col > $this->indent
            && !$input->nextIsZ()
            && !$input->nextIsDocumentIndicator()
            && $input->nextCanBePlainScalar(false)
        ) {
            throw new ScanError($interrupted, 'comment intercepting the multiline text');
        }
    }

    /** Skips spaces, line ends and comments, of which there must be one before what follows. */
    private function skipYamlWhitespace(): void
    {
        $needWhitespace = true;
        $input = $this->cursor->input;
        for (;;) {
            $c = $input->peek();
            if ($c === ' ') {
                $this->cursor->skipBlank();
                $needWhitespace = false;
            } elseif ($c === "\n" || $c === "\r") {
                // Only a key in a block is followed by white space read here.
                $this->cursor->skipLinebreak();
                $this->simpleKeyAllowed = true;
                $needWhitespace = false;
            } elseif ($c === '#') {
                $this->cursor->moved($input->skipWhileNonBreakz());
            } else {
                break;
            }
        }
        if ($needWhitespace && $input->peekOpt() !== null) {
            throw new ScanError($this->cursor->mark(), 'expected whitespace');
        }
    }

    private function fetchStreamStart(): void
    {
        $this->indent = -1;
        $this->streamStartProduced = true;
        $this->simpleKeyAllowed = true;
        $this->push(TokenKind::StreamStart, $this->cursor->mark());
        $this->simpleKey = SimpleKey::none();
    }

    private function fetchStreamEnd(): void
    {
        if ($this->cursor->col !== 0) {
            ++$this->cursor->line;
            $this->cursor->col = 0;
        }
        // No more context will come: a key that had to be one is an error, and every other is not.
        foreach ($this->simpleKeys() as $key) {
            if ($key->required && $key->possible) {
                throw new ScanError($this->cursor->mark(), 'simple key expected');
            }
            $key->possible = false;
        }
        $this->unrollIndent(-1);
        $this->removeSimpleKey();
        $this->simpleKeyAllowed = false;
        $this->push(TokenKind::StreamEnd, $this->cursor->mark());
    }

    private function fetchDirective(): void
    {
        $this->unrollIndent(-1);
        $this->removeSimpleKey();
        $this->simpleKeyAllowed = false;
        $this->tokens[] = Tags::scanDirective($this->cursor);
    }

    private function fetchTag(): void
    {
        $this->saveSimpleKey();
        $this->simpleKeyAllowed = false;
        $this->tokens[] = Tags::scanTag($this->cursor, $this->flowLevel > 0);
    }

    private function fetchAnchor(bool $alias): void
    {
        $this->saveSimpleKey();
        $this->simpleKeyAllowed = false;
        $this->tokens[] = Tags::scanAnchor($this->cursor, $alias);
    }

    private function fetchFlowCollectionStart(TokenKind $kind): void
    {
        // `[` and `{` may start a simple key.
        $this->saveSimpleKey();
        $this->rollOneColIndent();
        $this->increaseFlowLevel();
        $this->simpleKeyAllowed = true;
        $start = $this->cursor->mark();
        $this->cursor->skipNonBlank();
        $mapping = $kind === TokenKind::FlowMappingStart;
        $this->flowMappingStarted[] = $mapping;
        $this->implicitFlowMappingStates[] = $mapping ? null : false;
        $this->cursor->skipWsToEol(true);
        $this->push($kind, $start, $this->cursor->mark());
    }

    private function fetchFlowCollectionEnd(TokenKind $kind): void
    {
        if ($this->flowLevel === 0) {
            throw new ScanError($this->cursor->mark(), 'misplaced bracket');
        }
        $this->removeSimpleKey();
        $this->decreaseFlowLevel();
        $this->simpleKeyAllowed = false;
        if ($kind === TokenKind::FlowSequenceEnd) {
            $this->endImplicitMapping($this->cursor->mark());
        }
        // Each collection has a level of its own, so a mapping inside does not show the pair of a
        // sequence outside it to its comma or its colon.
        array_pop($this->implicitFlowMappingStates);
        array_pop($this->flowMappingStarted);
        $start = $this->cursor->mark();
        $this->cursor->skipNonBlank();
        $this->cursor->skipWsToEol(true);
        // A flow collection in a flow mapping may be a key, and its value may follow the `:` at once.
        if ($this->flowLevel > 0) {
            $this->adjacentValueAllowedAt = $this->cursor->index;
        }
        $this->push($kind, $start, $this->cursor->mark());
    }

    private function fetchFlowEntry(): void
    {
        $this->removeSimpleKey();
        $this->simpleKeyAllowed = true;
        $this->endImplicitMapping($this->cursor->mark());
        $start = $this->cursor->mark();
        $this->cursor->skipNonBlank();
        $this->cursor->skipWsToEol(true);
        $this->push(TokenKind::FlowEntry, $start, $this->cursor->mark());
    }

    private function increaseFlowLevel(): void
    {
        $this->outerKeys[] = $this->simpleKey;
        $this->simpleKey = SimpleKey::none();
        if ($this->flowLevel === 255) {
            throw new ScanError($this->cursor->mark(), 'recursion limit exceeded');
        }
        ++$this->flowLevel;
    }

    private function decreaseFlowLevel(): void
    {
        --$this->flowLevel;
        // A flow collection ends only inside one, whose level's key is outside it.
        $this->simpleKey = array_pop($this->outerKeys) ?? $this->simpleKey;
    }

    /** A `-`: a block sequence starts where it is indented further, and an entry is read. */
    private function fetchBlockEntry(): void
    {
        if ($this->flowLevel > 0) {
            throw new ScanError($this->cursor->mark(), '"-" is only valid inside a block');
        }
        if (!$this->simpleKeyAllowed) {
            throw new ScanError($this->cursor->mark(), 'block sequence entries are not allowed in this context');
        }
        // An anchor or a tag alone on a line before an entry at the same column is refused before
        // the entry is read: at that column it was a key that had to be one, and its line ended.
        $mark = $this->cursor->mark();
        $this->cursor->skipNonBlank();
        $this->rollIndent($mark->col, null, TokenKind::BlockSequenceStart, $mark);
        $foundTabs = $this->cursor->skipWsToEol(true)['tabs'];
        if (
            $foundTabs
            && $this->cursor->input->peek() === '-'
            && Characters::isBlankOrBreakz($this->cursor->input->peekNth(1))
        ) {
            throw new ScanError($this->cursor->mark(), "'-' must be followed by a valid YAML whitespace");
        }
        $this->cursor->skipWsToEol(false);
        if ($this->cursor->input->nextIsBreak() || $this->cursor->input->nextIsFlow()) {
            $this->rollOneColIndent();
        }
        $this->removeSimpleKey();
        $this->simpleKeyAllowed = true;
        $this->push(TokenKind::BlockEntry, $this->cursor->mark());
    }

    private function fetchByteOrderMark(): void
    {
        $this->unrollIndent(-1);
        $this->removeSimpleKey();
        // A byte order mark is no content, and takes no column.
        $mark = $this->cursor->mark();
        $this->cursor->input->skip();
        ++$this->cursor->index;
        $this->simpleKeyAllowed = true;
        $this->push(TokenKind::ByteOrderMark, $mark, $this->cursor->mark());
    }

    private function fetchDocumentIndicator(TokenKind $kind): void
    {
        $this->unrollIndent(-1);
        $this->removeSimpleKey();
        $this->simpleKeyAllowed = false;
        $mark = $this->cursor->mark();
        $this->cursor->skipNNonBlank(3);
        $this->push($kind, $mark, $this->cursor->mark());
    }

    private function fetchBlockScalar(bool $literal): void
    {
        $this->saveSimpleKey();
        $this->simpleKeyAllowed = true;
        $this->unrollNonBlockIndents();
        $this->tokens[] = Styles::scanBlockScalar($this->cursor, $literal, $this->indent);
    }

    private function fetchFlowScalar(bool $single): void
    {
        $this->saveSimpleKey();
        $this->simpleKeyAllowed = false;
        $token = Styles::scanFlowScalar($this->cursor, $single, $this->flowLevel > 0, $this->indent);
        // For JSON's sake, a value may follow the `:` after a quoted key at once.
        $this->skipToNextToken();
        $this->adjacentValueAllowedAt = $this->cursor->index;
        $this->tokens[] = $token;
    }

    private function fetchPlainScalar(): void
    {
        $this->saveSimpleKey();
        $this->simpleKeyAllowed = false;
        $this->unrollNonBlockIndents();
        [$token, $interrupted] = Styles::scanPlainScalar($this->cursor, $this->indent + 1, $this->flowLevel > 0);
        if ($interrupted !== null) {
            $this->interruptedPlainByComment = $interrupted;
        }
        if ($this->cursor->leadingWhitespace) {
            $this->simpleKeyAllowed = true;
        }
        $this->tokens[] = $token;
    }

    private function fetchKey(): void
    {
        $start = $this->cursor->mark();
        if ($this->flowLevel === 0) {
            if (!$this->simpleKeyAllowed) {
                throw new ScanError($start, 'mapping keys are not allowed in this context');
            }
            $this->rollIndent($start->col, null, TokenKind::BlockMappingStart, $start);
        } else {
            // A mapping starts in front of the key, in the flow collection the scanner is in.
            array_pop($this->flowMappingStarted);
            $this->flowMappingStarted[] = true;
        }
        $this->removeSimpleKey();
        $this->simpleKeyAllowed = $this->flowLevel === 0;
        $this->cursor->skipNonBlank();
        if ($this->flowLevel === 0) {
            $this->skipYamlWhitespace();
            if ($this->cursor->input->peek() === "\t") {
                throw new ScanError($this->cursor->mark(), 'tabs disallowed in this context');
            }
        } else {
            // In a flow collection, `?` is apart from its key as any flow token is, tabs too.
            $this->skipToNextToken();
        }
        $this->push(TokenKind::Key, $start, $this->cursor->mark());
    }

    /** A `:` in a flow collection, which a value of a collection may not follow at once. */
    private function fetchFlowValue(): void
    {
        $nc = $this->cursor->input->peekNth(1);
        if ($this->cursor->index !== $this->adjacentValueAllowedAt && ($nc === '[' || $nc === '{')) {
            throw new ScanError($this->cursor->mark(), "':' may not precede any of `[{` in flow mapping");
        }
        $this->fetchValue();
    }

    /** A `:`: the key it follows is put in front of the token it was, or it follows `?`. */
    private function fetchValue(): void
    {
        $key = $this->simpleKey;
        $sk = clone $key;
        $start = $this->cursor->mark();
        $implicitAt = \count($this->implicitFlowMappingStates) - 1;
        $isImplicitFlowMapping = ($this->implicitFlowMappingStates[$implicitAt] ?? null) !== null
            && end($this->flowMappingStarted) === false;
        if ($isImplicitFlowMapping) {
            $this->implicitFlowMappingStates[$implicitAt] = true;
        }
        // `:`
        $this->cursor->skipNonBlank();
        // Only a flow node may follow tabs, so a block sequence is refused here, and a block
        // mapping kept from starting on this line below.
        $tabSeparated = $this->cursor->input->peek() === "\t" && !$this->cursor->skipWsToEol(true)['spaces'];
        if (
            $tabSeparated
            && $this->cursor->input->peek() === '-'
            && Characters::isBlankOrBreakz($this->cursor->input->peekNth(1))
        ) {
            throw new ScanError($this->cursor->mark(), "':' must be followed by a valid YAML whitespace");
        }
        if ($sk->possible) {
            $at = $sk->tokenNumber - $this->tokensParsed;
            array_splice($this->tokens, $at, 0, [new Token(TokenKind::Key, $sk->mark, $sk->mark)]);
            if ($isImplicitFlowMapping) {
                if ($sk->mark->line < $start->line) {
                    throw new ScanError($start, "illegal placement of ':' indicator");
                }
                array_splice($this->tokens, $at, 0, [new Token(TokenKind::FlowMappingStart, $sk->mark, $sk->mark)]);
            }
            $this->rollIndent($sk->mark->col, $sk->tokenNumber, TokenKind::BlockMappingStart, $sk->mark);
            $this->rollOneColIndent();
            $key->possible = false;
            $this->simpleKeyAllowed = false;
        } else {
            if ($isImplicitFlowMapping) {
                $this->push(TokenKind::FlowMappingStart, $start);
            }
            // The `:` follows a key that `?` started.
            if ($this->flowLevel === 0) {
                if (!$this->simpleKeyAllowed) {
                    throw new ScanError($start, 'mapping values are not allowed in this context');
                }
                $this->rollIndent($start->col, null, TokenKind::BlockMappingStart, $start);
            }
            $this->rollOneColIndent();
            $this->simpleKeyAllowed = $this->flowLevel === 0 && !$tabSeparated;
        }
        $this->push(TokenKind::Value, $start);
    }

    /** Opens a level of indentation at `col`, with its token, where it is deeper than the last. */
    private function rollIndent(int $col, ?int $number, TokenKind $kind, Marker $mark): void
    {
        if ($this->flowLevel > 0) {
            return;
        }
        // A level of one column made for an entry is a block's level after all.
        $last = end($this->indents);
        if ($this->indent <= $col && $last !== false && !$last->needsBlockEnd) {
            $this->indent = $last->indent;
            array_pop($this->indents);
        }
        if ($this->indent < $col) {
            $this->indents[] = new Indent($this->indent, true);
            $this->indent = $col;
            $token = new Token($kind, $mark, $mark);
            if ($number === null) {
                $this->tokens[] = $token;
            } else {
                array_splice($this->tokens, $number - $this->tokensParsed, 0, [$token]);
            }
        }
    }

    /** Closes each level of indentation deeper than `col`, a block's with its end. */
    private function unrollIndent(int $col): void
    {
        if ($this->flowLevel > 0) {
            return;
        }
        // An indentation deeper than -1 is one that was pushed.
        for ($indent = end($this->indents); $indent !== false && $this->indent > $col; $indent = end($this->indents)) {
            array_pop($this->indents);
            $this->indent = $indent->indent;
            if ($indent->needsBlockEnd) {
                $this->push(TokenKind::BlockEnd, $this->cursor->mark());
            }
        }
    }

    /** Opens a level of one column that starts no block, where the last one is a block's. */
    private function rollOneColIndent(): void
    {
        $last = end($this->indents);
        if ($this->flowLevel === 0 && $last !== false && $last->needsBlockEnd) {
            $this->indents[] = new Indent($this->indent, false);
            ++$this->indent;
        }
    }

    /** Closes the last levels of one column. */
    private function unrollNonBlockIndents(): void
    {
        for ($last = end($this->indents); $last !== false && !$last->needsBlockEnd; $last = end($this->indents)) {
            $this->indent = $last->indent;
            array_pop($this->indents);
        }
    }

    /** Marks the next token as one that may be a key. */
    private function saveSimpleKey(): void
    {
        if (!$this->simpleKeyAllowed) {
            return;
        }
        $last = end($this->indents);
        $required = $this->flowLevel === 0 && $this->indent === $this->cursor->col && $last !== false
            && $last->needsBlockEnd;
        $this->simpleKey = new SimpleKey(
            true,
            $required,
            $this->tokensParsed + \count($this->tokens),
            $this->cursor->mark(),
        );
    }

    private function removeSimpleKey(): void
    {
        $last = $this->simpleKey;
        if ($last->possible && $last->required) {
            throw new ScanError($this->cursor->mark(), 'simple key expected');
        }
        $last->possible = false;
    }

    /** Whether the scanner is in a block and not in a flow collection. */
    private function isWithinBlock(): bool
    {
        return $this->indents !== [];
    }

    /** Ends a mapping without braces in a flow sequence, where one is open. */
    private function endImplicitMapping(Marker $mark): void
    {
        $at = \count($this->implicitFlowMappingStates) - 1;
        if (($this->implicitFlowMappingStates[$at] ?? null) === true && $this->flowMappingStarted !== []) {
            array_pop($this->flowMappingStarted);
            $this->flowMappingStarted[] = false;
            $this->implicitFlowMappingStates[$at] = false;
            $this->push(TokenKind::FlowMappingEnd, $mark);
        }
    }
}
