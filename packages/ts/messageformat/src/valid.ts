// What must be true of a whole message, however it was written.
import { type MessageError, errorAt } from './error.ts';
import type { Starts } from './place.ts';
import type { Declaration, Expression, Pattern, Select, Setting } from './tree.ts';

/**
 * Everything the message breaks of the rules of MF2 for a whole message, each at its place in the
 * message whose lines start at `starts`.
 */
export function valid(
    declarations: readonly Declaration[],
    pattern: Pattern,
    starts: Starts,
): MessageError[] {
    const valid = new Valid(starts);
    for (const declaration of declarations) {
        valid.declaration(declaration);
    }
    valid.pattern(pattern);
    return valid.errors;
}

class Valid {
    readonly errors: MessageError[] = [];
    /** The variables that were declared, or used before they could be. */
    readonly #seen = new Set<string>();
    /** The variables something can be chosen by. */
    readonly #annotated = new Set<string>();
    /** Where the lines of the message start. */
    readonly #starts: Starts;

    constructor(starts: Starts) {
        this.#starts = starts;
    }

    declaration(declaration: Declaration): void {
        const value = declaration.value;
        this.expression(value);
        const used = (value.function?.options ?? []).map((option) => option.value);
        if (value.operand !== undefined && !declaration.input) {
            used.push(value.operand);
        }
        for (const operand of used) {
            if (operand.variable) {
                this.#seen.add(operand.value);
            }
        }
        if (this.#seen.has(declaration.name)) {
            this.errors.push(
                errorAt(this.#starts, 'duplicate_declaration', declaration.start, declaration.end),
            );
        }
        this.#seen.add(declaration.name);
        if (this.isAnnotated(value)) {
            this.#annotated.add(declaration.name);
        }
    }

    isAnnotated(expression: Expression): boolean {
        const operand = expression.operand;
        return (
            expression.function !== undefined ||
            (operand?.variable === true && this.#annotated.has(operand.value))
        );
    }

    pattern(pattern: Pattern): void {
        for (const part of pattern) {
            if (part.type === 'expression') {
                this.expression(part);
            } else if (part.type === 'markup') {
                this.options(part.options);
            } else if (part.type === 'select') {
                this.select(part);
            }
        }
    }

    expression(expression: Expression): void {
        this.options(expression.function?.options ?? []);
    }

    options(options: readonly Setting[]): void {
        const names = new Set<string>();
        for (const option of options) {
            if (names.has(option.name)) {
                this.errors.push(
                    errorAt(this.#starts, 'duplicate_option_name', option.start, option.end),
                );
            }
            names.add(option.name);
        }
    }

    select(select: Select): void {
        for (const selector of select.selectors) {
            if (!this.isAnnotated(selector)) {
                this.errors.push(
                    errorAt(
                        this.#starts,
                        'missing_selector_annotation',
                        selector.start,
                        selector.end,
                    ),
                );
            }
        }
        // A key is text or every value, so the keys are told apart by each's JSON.
        const known = new Set<string>();
        let fallback = false;
        for (const variant of select.variants) {
            if (variant.keys.length !== select.selectors.length) {
                this.errors.push(
                    errorAt(this.#starts, 'variant_key_mismatch', variant.start, variant.end),
                );
            }
            const keys = JSON.stringify(variant.keys.map((key) => key ?? null));
            if (known.has(keys)) {
                this.errors.push(
                    errorAt(this.#starts, 'duplicate_variant', variant.start, variant.end),
                );
            }
            known.add(keys);
            fallback ||= variant.keys.every((key) => key === undefined);
            this.pattern(variant.pattern);
        }
        if (!fallback) {
            this.errors.push(
                errorAt(this.#starts, 'missing_fallback_variant', select.start, select.end),
            );
        }
    }
}
