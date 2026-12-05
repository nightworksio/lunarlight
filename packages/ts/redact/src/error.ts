/**
 * Why a redactor could not be made from the rules it was given.
 *
 * Rules are read once, when the redactor is made, so this is the only moment anything here
 * fails: redacting has no error. It carries a marker, a rule's name or a pattern's fault, and
 * never a known value.
 */
export class RuleError extends Error {
    override readonly name = 'RuleError';
    /** The name it has in every language. */
    readonly kind: 'marker' | 'pattern';

    constructor(kind: RuleError['kind'], message: string) {
        super(message);
        this.kind = kind;
    }
}
