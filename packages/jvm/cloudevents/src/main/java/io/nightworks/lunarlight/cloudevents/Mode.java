package io.nightworks.lunarlight.cloudevents;

/** How a message carries events. */
public enum Mode {
    /** One, its attributes as headers and its data as the body. */
    BINARY,
    /** One, whole as a JSON document. */
    STRUCTURED,
    /** Any number, as a JSON list. */
    BATCHED
}
