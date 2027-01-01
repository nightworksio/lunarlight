package io.nightworks.lunarlight.cloudevents;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What is answered for one event of a batch: the event, or why it is none. */
public final class Judged {
    private final @Nullable Event event;
    private final @Nullable LunarlightException refusal;

    private Judged(@Nullable Event event, @Nullable LunarlightException refusal) {
        this.event = event;
        this.refusal = refusal;
    }

    static List<Judged> read(@Nullable Object events) {
        return Json.each(events, event -> one(Answer.of(event)));
    }

    private static Judged one(Answer judged) {
        Event event = judged.omissible("event", Event::one);
        return event == null
                ? new Judged(null, refused(judged.object("refused")))
                : new Judged(event, null);
    }

    private static LunarlightException refused(Answer said) {
        Map<String, Object> detail = new LinkedHashMap<>();
        for (Map.Entry<String, @Nullable Object> member :
                said.object("detail").members().entrySet()) {
            detail.put(member.getKey(), Json.there(member.getValue()));
        }
        return new LunarlightException(said.text("kind"), said.text("message"), detail);
    }

    /** The event, or none where it is refused. */
    public @Nullable Event event() {
        return event;
    }

    /**
     * Why it is no event, with the {@code attribute} it is about and which {@code event} of the
     * batch it is, or none where it is one. It is answered and not thrown.
     */
    public @Nullable LunarlightException refusal() {
        return refusal;
    }

    @Override
    public String toString() {
        return String.valueOf(event == null ? refusal : event);
    }
}
