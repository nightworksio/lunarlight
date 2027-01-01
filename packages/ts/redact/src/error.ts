import { MOST_VALUES } from './engine.ts';

/**
 * Why a redactor could not be made from the rules it was given.
 *
 * Rules are read once, when the redactor is made, so no rule fails while redacting: the one refusal
 * there is {@link TooMany}, for a value too large to read. It carries a marker, a rule's name or a pattern's fault, and
 * never a known value.
 */
export class RuleError extends Error {
    override readonly name = 'RuleError';
    /**
     * The name it has in every language. `known` is where the known values are too many or too long
     * to be looked for at once, which the wasm module alone refuses: the package's own code looks for
     * any number of them. It is also where a known value or a value handed is no `Secret` and no
     * value written out, which JavaScript alone can hand over. `replacement` is a text that cannot
     * stand in place of a known value, and it is not said which. `marker_key` is a key too short to
     * draw markers with, or one that is neither a `Secret` nor a text.
     */
    readonly kind: 'marker' | 'pattern' | 'known' | 'replacement' | 'marker_key';

    constructor(kind: RuleError['kind'], message: string) {
        super(message);
        this.kind = kind;
    }
}

/**
 * Why a value was not redacted: it holds more values than a redactor reads, {@link MOST_VALUES}.
 *
 * It carries nothing of the value.
 */
export class TooMany extends RangeError {
    override readonly name = 'TooMany';
    /** The name it has in every language. */
    readonly kind = 'too_many';

    constructor() {
        super(`the value holds more than ${MOST_VALUES} values, which is more than is read`);
    }
}
