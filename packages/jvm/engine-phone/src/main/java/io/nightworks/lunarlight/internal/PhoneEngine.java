package io.nightworks.lunarlight.internal;

import run.endive.runtime.Instance;

/** The engine that carries what a phone is handed: playlists, byte ranges and schedules. */
public final class PhoneEngine {
    private static final Engine ENGINE =
            new Engine(
                    () ->
                            Instance.builder(PhoneModule.load())
                                    .withMachineFactory(PhoneModule::create)
                                    .build());

    private PhoneEngine() {}

    /** Its component {@code name}, for the package of it at {@code version}. */
    public static Component component(String name, String version) {
        return ENGINE.component(name, version);
    }
}
