package gallery;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/** What the endpoint behind the dial says about the chosen days and hours. */
public final class Schedule {
    /** Value and name of each day, Monday first. */
    public static final Map<String, String> DAYS = new LinkedHashMap<>();

    static {
        for (String name : List.of("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")) {
            DAYS.put(name.substring(0, 2).toUpperCase(), name);
        }
    }

    private Schedule() {
    }

    /** The choice as one sentence. An empty ring sets no limit: no day means every day, no hour means all day. */
    public static String summary(List<String> days, List<String> hours) {
        if (days.isEmpty() && hours.isEmpty()) {
            return "Choose days, hours or both.";
        }
        String when = days.isEmpty() || days.size() == DAYS.size() ? "every day"
            : "on " + join(DAYS.keySet().stream().filter(days::contains).map(DAYS::get).toList());
        return "Charge " + when + ", " + (hours.isEmpty() || hours.size() == 24 ? "all day" : join(ranges(hours))) + ".";
    }

    /** Consecutive hours as one range: 9, 10 and 11 read 9:00–12:00. */
    private static List<String> ranges(List<String> hours) {
        List<Integer> sorted = hours.stream().map(Integer::valueOf).sorted().toList();
        List<String> ranges = new ArrayList<>();
        int start = sorted.get(0);
        for (int index = 0; index < sorted.size(); index++) {
            int hour = sorted.get(index);
            if (index == sorted.size() - 1 || sorted.get(index + 1) != hour + 1) {
                ranges.add(start + ":00–" + (hour + 1) + ":00");
                start = index == sorted.size() - 1 ? 0 : sorted.get(index + 1);
            }
        }
        return ranges;
    }

    private static String join(List<String> items) {
        return items.size() == 1 ? items.get(0)
            : items.stream().limit(items.size() - 1).collect(Collectors.joining(", ")) + " and " + items.get(items.size() - 1);
    }
}
