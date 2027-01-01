// `pattern` and `patternProperties`: a regular expression searched for in a text, in time linear in
// the text, by the machine the Rust crate carries.
//
// A pattern is a stranger's as often as a value is, and a backtracking engine given `(a+)+$` and a
// long text of `a`s ends in a minute or never; `RegExp` is one. So a pattern is read into
// instructions once and searched for with every possible place in it at once, one character of the
// text at a time, which no pattern can make slower than its cost times the characters: one for each
// instruction, and for a class one for each of its ranges, which a character is tested against in
// turn. It matches the same texts in every language.
//
// A character is a Unicode code point, as with ECMA-262's `u` flag, and `\d`, `\w` and `\b` are
// ASCII's, `\s` ECMA-262's white space and line ends, and `.` any character but a line end.

import { itemAt } from '@nightworksio/lunarlight-shared';

import type { Assertion, Class } from './class.ts';
import { parse, type Read } from './pattern.ts';

/**
 * Why a pattern is not taken: it is no pattern this reader takes, or it compiles to more
 * instructions than the limit.
 */
export type Refused = 'pattern' | 'too_large';

/** One instruction of a compiled pattern. */
type Instruction =
    /** One character of the class at this index. */
    | { readonly kind: 'class'; readonly class: number }
    /** Go on at both. */
    | { readonly kind: 'split'; readonly first: number; readonly second: number }
    /** Go on there. */
    | { readonly kind: 'jump'; readonly to: number }
    /** Go on only where the place is so. */
    | { readonly kind: 'assert'; readonly assertion: Assertion }
    /** The pattern is found. */
    | { readonly kind: 'match' };

/** Whether `one` is a code point of ASCII's word characters. */
const isWord = (one: number | undefined): boolean =>
    one !== undefined &&
    ((one >= 0x30 && one <= 0x39) ||
        (one >= 0x41 && one <= 0x5a) ||
        one === 0x5f ||
        (one >= 0x61 && one <= 0x7a));

/** Whether `assertion` is so at the place `at` of `chars`. */
function holds(assertion: Assertion, at: number, chars: readonly number[]): boolean {
    const boundary = isWord(chars[at - 1]) !== isWord(chars[at]);
    switch (assertion) {
        case 'start':
            return at === 0;
        case 'end':
            return at === chars.length;
        case 'word':
            return boundary;
        case 'not_word':
            return !boundary;
    }
}

/** A pattern compiled into instructions. */
export class Regex {
    readonly #program: readonly Instruction[];
    readonly #classes: readonly Class[];

    private constructor(program: readonly Instruction[], classes: readonly Class[]) {
        this.#program = program;
        this.#classes = classes;
    }

    /** `pattern`, read and compiled into at most `most` instructions, or why it is not taken. */
    static compile(pattern: string, most: number): Regex | Refused {
        let read: Read;
        try {
            read = parse(pattern);
        } catch {
            // Reading a pattern throws nothing but that it is not one this reader takes.
            return 'pattern';
        }
        const compiler = new Compiler(most);
        try {
            compiler.compile(read);
            compiler.push({ kind: 'match' });
        } catch {
            // Compiling throws nothing but that the program is past the bound.
            return 'too_large';
        }
        return new Regex(compiler.program, compiler.classes);
    }

    /** How many instructions it compiled to. */
    size(): number {
        return this.#program.length;
    }

    /**
     * The work a search does for each character of a text: one for each instruction, and for a
     * class one for each of its ranges, which a character is tested against in turn. A class of many
     * ranges is one instruction, so the instructions alone would not bound the search.
     */
    cost(): number {
        let cost = 0;
        for (const instruction of this.#program) {
            const ranges =
                instruction.kind === 'class'
                    ? itemAt(this.#classes, instruction.class).ranges.length
                    : 1;
            cost += Math.max(ranges, 1);
        }
        return cost;
    }

    /** Whether the pattern is found anywhere in `text`. */
    search(text: string): boolean {
        // A character of a text is never empty, so it has a code point.
        const chars = Array.from(text, (one) => Number(one.codePointAt(0)));
        const size = this.#program.length;
        let current: number[] = [];
        let next: number[] = [];
        let seen = new Uint8Array(size);
        let seenNext = new Uint8Array(size);
        for (let at = 0; at <= chars.length; at += 1) {
            if (this.#add(current, seen, 0, at, chars)) {
                return true;
            }
            const one = chars[at];
            if (one === undefined) {
                break;
            }
            for (const pc of current) {
                const instruction = this.#program[pc];
                const taken =
                    instruction?.kind === 'class' &&
                    this.#classes[instruction.class]?.holds(one) === true;
                if (taken && this.#add(next, seenNext, pc + 1, at + 1, chars)) {
                    return true;
                }
            }
            current = [];
            seen.fill(0);
            [current, next] = [next, current];
            [seen, seenNext] = [seenNext, seen];
        }
        return false;
    }

    /**
     * Every instruction reached from `pc` at the place `at` without taking a character, added to
     * `list` where it takes one. True where the pattern is found on the way.
     */
    #add(
        list: number[],
        seen: Uint8Array,
        pc: number,
        at: number,
        chars: readonly number[],
    ): boolean {
        const waiting = [pc];
        for (let now = waiting.pop(); now !== undefined; now = waiting.pop()) {
            // Every place an instruction goes on at is one of the program, the last its `match`.
            if (seen[now] === 1) {
                continue;
            }
            seen[now] = 1;
            const instruction = itemAt(this.#program, now);
            switch (instruction.kind) {
                case 'class':
                    list.push(now);
                    break;
                case 'split':
                    waiting.push(instruction.second, instruction.first);
                    break;
                case 'jump':
                    waiting.push(instruction.to);
                    break;
                case 'assert':
                    if (holds(instruction.assertion, at, chars)) {
                        waiting.push(now + 1);
                    }
                    break;
                case 'match':
                    return true;
            }
        }
        return false;
    }
}

/** A pattern that compiles to more instructions than its limit. */
class TooLarge extends Error {}

/** What compiles a read pattern, within its limit. */
class Compiler {
    readonly program: Instruction[] = [];
    readonly classes: Class[] = [];
    readonly #most: number;
    /**
     * How many times a repeated part has been written, held to the same limit: a part that
     * compiles to nothing, `(){1000000}`, would otherwise be written for ever at no cost.
     */
    #repeats = 0;

    constructor(most: number) {
        this.#most = most;
    }

    /** `instruction`, added, and where it is. */
    push(instruction: Instruction): number {
        if (this.program.length >= this.#most) {
            throw new TooLarge();
        }
        this.program.push(instruction);
        return this.program.length - 1;
    }

    /** One more repetition written. */
    #repeat(): void {
        this.#repeats += 1;
        if (this.#repeats > this.#most) {
            throw new TooLarge();
        }
    }

    /** Where the next instruction goes. */
    #here(): number {
        return this.program.length;
    }

    compile(node: Read): void {
        switch (node.kind) {
            case 'empty':
                return;
            case 'class':
                this.push({ kind: 'class', class: this.classes.length });
                this.classes.push(node.class);
                return;
            case 'assert':
                this.push({ kind: 'assert', assertion: node.assertion });
                return;
            case 'concat':
                for (const one of node.nodes) {
                    this.compile(one);
                }
                return;
            case 'alternate':
                this.#alternate(node.nodes);
                return;
            case 'repeat':
                this.#repeated(node.node, node.least, node.most);
                return;
        }
    }

    #alternate(nodes: readonly Read[]): void {
        const jumps: number[] = [];
        const last = nodes.length - 1;
        for (const [at, node] of nodes.entries()) {
            if (at === last) {
                this.compile(node);
                break;
            }
            const split = this.push({ kind: 'split', first: 0, second: 0 });
            this.compile(node);
            jumps.push(this.push({ kind: 'jump', to: 0 }));
            this.program[split] = { kind: 'split', first: split + 1, second: this.#here() };
        }
        const end = this.#here();
        for (const jump of jumps) {
            this.program[jump] = { kind: 'jump', to: end };
        }
    }

    #repeated(node: Read, least: number, most: number | undefined): void {
        for (let written = 0; written < least; written += 1) {
            this.#repeat();
            this.compile(node);
        }
        if (most === undefined) {
            const split = this.push({ kind: 'split', first: 0, second: 0 });
            this.compile(node);
            this.push({ kind: 'jump', to: split });
            this.program[split] = { kind: 'split', first: split + 1, second: this.#here() };
            return;
        }
        const splits: number[] = [];
        for (let written = least; written < most; written += 1) {
            this.#repeat();
            splits.push(this.push({ kind: 'split', first: 0, second: 0 }));
            this.compile(node);
        }
        const end = this.#here();
        for (const split of splits) {
            this.program[split] = { kind: 'split', first: split + 1, second: end };
        }
    }
}
