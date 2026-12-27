package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Given;

/**
 * What a function throws where it cannot answer, as a function of the engine's own cannot: the
 * message is written with the problem. Anything else it throws gives the writing up.
 */
public final class FunctionException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    private final Kind kind;

    /** The problem {@code kind}. */
    public FunctionException(Kind kind) {
        super("the function cannot answer: " + kind);
        Given.here(kind, "kind");
        this.kind = kind;
    }

    /** The problem. */
    public Kind kind() {
        return kind;
    }

    /** Why a function cannot answer. */
    public enum Kind {
        /** It does not select by the value. */
        BAD_SELECTOR,
        /** The value it is called on is none it takes. */
        BAD_OPERAND,
        /** An option is none it takes. */
        BAD_OPTION,
        /** A variant's key is none it matches. */
        BAD_VARIANT_KEY,
        /** It cannot do what it is asked. */
        UNSUPPORTED_OPERATION
    }
}
