package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.http.Ranges;
import io.nightworks.lunarlight.redact.Redactor;

/**
 * Calls each engine with every jar on the module path, as {@code gradle :vectors:modular} starts
 * it. There a package in two jars keeps the application from starting, which the class path the
 * tests run on never does.
 */
public final class Modular {
    private Modular() {}

    /**
     * Calls a component of each engine, and fails where either answers wrong. It asks no class
     * whether it is in a module, since Android, which the jar is held to, has no such question: the
     * task starts it as a module, which only the module path has.
     */
    public static void main(String[] arguments) {
        if (Ranges.read("bytes=0-").size() != 1) {
            throw new IllegalStateException("the phones' engine reads no range");
        }
        if (!Redactor.isReference("SERVER_TOKEN")) {
            throw new IllegalStateException("the full engine knows no reference");
        }
        System.out.println("modular: both engines answer on the module path");
    }
}
