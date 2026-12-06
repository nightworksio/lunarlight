/**
 * Why a redactor could not be made from the rules it was given.
 *
 * Rules are read once, when the redactor is made, so this is the only moment anything here
 * fails: redacting has no error. It carries a marker, a rule's name or a pattern's fault, and
 * never a known value.
 */
export class RuleError extends Error {
    override readonly name = 'RuleError';
    /**
     * The name it has in every language. `known` is where the known values are too many or too long
     * to be looked for at once, which the wasm module alone refuses: the package's own code looks for
     * any number of them.
     */
    readonly kind: 'marker' | 'pattern' | 'known';

    constructor(kind: RuleError['kind'], message: string) {
        super(message);
        this.kind = kind;
    }
}
