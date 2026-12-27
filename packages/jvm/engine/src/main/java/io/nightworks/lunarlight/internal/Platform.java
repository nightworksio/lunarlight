package io.nightworks.lunarlight.internal;

import io.nightworks.lunarlight.LunarlightException;

/**
 * Whether the runtime this is on runs the engine right. A jar says nowhere which Android it is for,
 * so an application for an older one would build, and be answered wrong without a word.
 */
final class Platform {
    /** The first level of Android whose own compiler makes no wrong code of the engine. */
    static final int OLDEST_ANDROID = 29;

    /** The class of Android's that says its level. */
    static final String ANDROID = "android.os.Build$VERSION";

    private Platform() {}

    /**
     * The level of Android the class {@code named} says, or the highest number where there is no
     * such class, as on any Java but Android's.
     */
    static int level(String named) {
        try {
            return Class.forName(named).getField("SDK_INT").getInt(null);
        } catch (ReflectiveOperationException elsewhere) {
            return Integer.MAX_VALUE;
        }
    }

    /**
     * Refuses a level of Android the engine is not for: one that answers wrong about a secret is
     * worse than none.
     */
    static void held(int level) {
        if (level < OLDEST_ANDROID) {
            throw new LunarlightException(
                    LunarlightException.FAULT,
                    "the engine is for Android from API "
                            + OLDEST_ANDROID
                            + " on, as an older one compiles it wrong");
        }
    }
}
