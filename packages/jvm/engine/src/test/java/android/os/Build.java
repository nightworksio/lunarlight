package android.os;

/** The one class of Android's the engine asks for, as Android has it. */
public final class Build {
    private Build() {}

    /** Which Android this is. */
    public static final class VERSION {
        /** The level. */
        public static final int SDK_INT = 31;

        private VERSION() {}
    }
}
