package io.nightworks.lunarlight.locale;

/** A system that spells a language its own way. */
public enum Spelling {
    /** {@code nl_BE.UTF-8}. */
    POSIX,
    /** {@code b+nl+BE} and {@code nl-rBE}. */
    ANDROID,
    /** {@code nl_BE}. */
    UNDERSCORED,
    /** The tag itself. */
    BCP47
}
