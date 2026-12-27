package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A function of the application's own, such as {@code :shop:price}. It is asked again with the same
 * call each time a message is written, so it answers the same, and it may call this package itself.
 */
@FunctionalInterface
public interface MessageFunction {
    /**
     * What {@code call} resolves to.
     *
     * @throws FunctionException where it cannot answer
     */
    Resolved format(Call call);

    /**
     * Which of the variants' keys match a value it resolved and said it selects by. One that says
     * so of none need not answer.
     *
     * @param keys each once, in the message's order
     * @param locale the one the message is written for, by whose rules a category is matched
     * @throws FunctionException where it cannot answer
     */
    default Selection select(Input value, List<String> keys, String locale) {
        throw new LunarlightException(
                LunarlightException.REQUEST, "a function that selects says which keys match");
    }

    /** A call of a function, as a message writes it. */
    final class Call {
        private final String locale;
        private final @Nullable Input operand;
        private final Map<String, Input> options;
        private final List<String> variable;

        Call(Answer read) {
            locale = read.text("locale");
            operand = read.orNone("operand", Input::read);
            options = read.read("options", Input::options);
            variable = read.read("variable", Json::texts);
        }

        /** The locale the message is written for. */
        public String locale() {
            return locale;
        }

        /** What it is called on, or none. */
        public @Nullable Input operand() {
            return operand;
        }

        /** Its options by name, each resolved as an operand is. */
        public Map<String, Input> options() {
            return options;
        }

        /** The names of the options whose value is a variable's and not written in the message. */
        public List<String> variable() {
            return variable;
        }
    }
}
