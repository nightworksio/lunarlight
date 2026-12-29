package io.nightworks.lunarlight.internal.full;

import io.nightworks.lunarlight.internal.Component;
import io.nightworks.lunarlight.internal.Engine;
import run.endive.runtime.Instance;

/** The engine that carries every other component there is a package of. */
public final class FullEngine {
    private static final Engine ENGINE =
            new Engine(
                    () ->
                            Instance.builder(FullModule.load())
                                    .withMachineFactory(FullModule::create)
                                    .build());

    private FullEngine() {}

    /** Its component {@code name}, for the package of it at {@code version}. */
    public static Component component(String name, String version) {
        return ENGINE.component(name, version);
    }
}
