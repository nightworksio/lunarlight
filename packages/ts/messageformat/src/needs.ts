// The arguments a message needs: by name, what it takes each for, and where it first needs it.
import { byBytes } from '@nightworksio/lunarlight-shared';

import type { Annotation, Expression, Operand, Pattern, Setting, Tree } from './tree.ts';

/** What a message takes an argument for: text, a number, or a date or a time. */
export type ArgumentKind = 'text' | 'number' | 'date_time';

/** An argument a message needs: its name, what it takes it for, and the first place it needs it. */
export interface Argument {
    readonly name: string;
    /** In the order `text`, `number`, `date_time`. */
    readonly kinds: readonly ArgumentKind[];
    readonly start: number;
    readonly end: number;
}

/** What a message takes an argument for, in their order. */
const KINDS: readonly ArgumentKind[] = ['text', 'number', 'date_time'];

const TAKES: Readonly<Record<string, ArgumentKind>> = {
    string: 'text',
    number: 'number',
    integer: 'number',
    offset: 'number',
    percent: 'number',
    currency: 'number',
    unit: 'number',
    'icu:number': 'number',
    'icu:spellout': 'number',
    'icu:ordinal': 'number',
    'icu:duration': 'number',
    date: 'date_time',
    time: 'date_time',
    datetime: 'date_time',
    'icu:date': 'date_time',
    'icu:time': 'date_time',
};

/** The arguments `message` needs, in the order of their names. */
export function needs(message: Tree): Argument[] {
    const found = new Needs();
    for (const declaration of message.declarations) {
        found.expression(declaration.value);
        if (!declaration.input) {
            found.locals.set(declaration.name, found.about(declaration.value));
        }
    }
    found.pattern(message.pattern);
    return [...found.found.values()]
        .sort((one, other) => byBytes(one.name, other.name))
        .map(({ name, kinds, start, end }) => ({
            name,
            kinds: KINDS.filter((kind) => kinds.has(kind)),
            start,
            end,
        }));
}

/** What a function takes. */
function kind(called: Annotation | undefined): ArgumentKind | undefined {
    return called !== undefined && Object.hasOwn(TAKES, called.name)
        ? TAKES[called.name]
        : undefined;
}

interface Found {
    readonly name: string;
    readonly kinds: Set<ArgumentKind>;
    readonly start: number;
    readonly end: number;
}

class Needs {
    readonly found = new Map<string, Found>();
    /** The variables the message makes itself. One that is only another name for an argument has that argument here. */
    readonly locals = new Map<string, string | undefined>();

    /** The argument a variable is, if it is one. */
    argument(name: string): string | undefined {
        return this.locals.has(name) ? this.locals.get(name) : name;
    }

    /** The argument this is only another name for. */
    about(expression: Expression): string | undefined {
        const operand = expression.operand;
        return operand?.variable === true && expression.function === undefined
            ? this.argument(operand.value)
            : undefined;
    }

    pattern(pattern: Pattern): void {
        for (const part of pattern) {
            if (part.type === 'expression') {
                this.expression(part);
            } else if (part.type === 'markup') {
                this.options(part.options);
            } else if (part.type === 'select') {
                for (const selector of part.selectors) {
                    this.expression(selector);
                }
                for (const variant of part.variants) {
                    this.pattern(variant.pattern);
                }
            }
        }
    }

    expression(expression: Expression): void {
        if (expression.operand !== undefined) {
            this.operand(
                expression.operand,
                kind(expression.function),
                expression.start,
                expression.end,
            );
        }
        this.options(expression.function?.options ?? []);
    }

    options(options: readonly Setting[]): void {
        for (const option of options) {
            this.operand(option.value, undefined, option.start, option.end);
        }
    }

    operand(operand: Operand, taken: ArgumentKind | undefined, start: number, end: number): void {
        const name = operand.variable ? this.argument(operand.value) : undefined;
        if (name === undefined) {
            return;
        }
        const found = this.found.get(name) ?? { name, kinds: new Set(), start, end };
        this.found.set(name, found);
        if (taken !== undefined) {
            found.kinds.add(taken);
        }
    }
}
