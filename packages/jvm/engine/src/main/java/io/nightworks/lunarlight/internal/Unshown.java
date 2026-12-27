package io.nightworks.lunarlight.internal;

import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.Serializable;

/**
 * What a value holds and shows nowhere: a credential, or the body of a message. A library that
 * writes an object's fields by reflection, as many a JSON one does, leaves a transient one out, and
 * so does Java's own serialisation, which is why this is {@code Serializable}: either writes that
 * there is one, and nothing of it. What holds one is not, so Java refuses to write it at all.
 *
 * @param <T> what is held
 */
public final class Unshown<T> implements Serializable {
    private static final long serialVersionUID = 1L;

    private final transient T held;

    /** What shows nothing of {@code held}. */
    public Unshown(T held) {
        this.held = held;
    }

    /** What it holds. */
    public T get() {
        return held;
    }

    private void readObject(ObjectInputStream written) throws InvalidObjectException {
        throw new InvalidObjectException("nothing of what is shown nowhere was written");
    }

    @Override
    public String toString() {
        return "[not shown]";
    }
}
