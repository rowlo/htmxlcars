package gallery;

import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * The theme that a client chose with the button in the bottom bar or on the Themes page. The server remembers it for each
 * client until it stops.
 */
public final class Theme {
    /** In the order in which the button in the bottom bar goes through them. */
    public static final List<String> NAMES = List.of(
        "uss-na", "voyager", "year-2357", "year-2369", "year-2375", "year-2379", "crt-green", "crt-amber", "andorian", "ferengi",
        "klingon", "nx01", "cardassian", "romulan", "vulcan", "default");

    private static final Map<String, String> CHOSEN = new ConcurrentHashMap<>();
    /** The client whose request this thread answers; none while the gallery renders to files. */
    private static final ThreadLocal<String> CLIENT = new ThreadLocal<>();

    private Theme() {
    }

    static void serve(String client) {
        CLIENT.set(client);
    }

    /** The theme this client chose, or [initial], the one of the page itself, as long as it chose none. */
    public static String current(String initial) {
        String client = CLIENT.get();
        return client == null ? initial : CHOSEN.getOrDefault(client, initial);
    }

    /** The theme after [theme], the first one after the last. */
    public static String next(String theme) {
        return NAMES.get((NAMES.indexOf(theme) + 1) % NAMES.size());
    }

    /** Puts every page of this client on [theme] and returns it; a name that is no theme changes nothing. */
    public static String choose(String theme) {
        String client = CLIENT.get();
        if (client != null && theme != null && NAMES.contains(theme)) {
            CHOSEN.put(client, theme);
        }
        return current("voyager");
    }
}
