package gallery;

import java.math.BigDecimal;
import java.math.MathContext;
import java.util.ArrayDeque;
import java.util.Deque;

/** What the endpoint behind the calculator does with a pressed key. */
public final class Calculator {
    private static final int MAXIMUM_LENGTH = 40;

    private Calculator() {
    }

    /** The formula after [key]: extended by it, emptied by C, or replaced by its result by =. */
    public static String press(String formula, String key) {
        String next = switch (key) {
            case "C" -> "";
            case "=" -> evaluate(formula);
            default -> formula + key;
        };
        return next.length() > MAXIMUM_LENGTH ? formula : next;
    }

    /** The value of a formula of numbers and + − × ÷, × and ÷ first; the formula itself when it is incomplete. */
    static String evaluate(String formula) {
        try {
            Deque<BigDecimal> terms = new ArrayDeque<>();
            // Splits before each operator, except the sign of a leading negative number.
            for (String step : formula.split("(?<=[0-9])(?=[+−×÷])")) {
                char operator = step.charAt(0);
                BigDecimal number = new BigDecimal(Character.isDigit(operator) ? step : step.substring(1));
                switch (operator) {
                    case '×' -> terms.push(terms.pop().multiply(number));
                    case '÷' -> terms.push(terms.pop().divide(number, MathContext.DECIMAL32));
                    case '−' -> terms.push(number.negate());
                    default -> terms.push(number);
                }
            }
            BigDecimal sum = terms.stream().reduce(BigDecimal.ZERO, BigDecimal::add);
            return sum.stripTrailingZeros().toPlainString().replace('-', '−');
        } catch (ArithmeticException | NumberFormatException | IndexOutOfBoundsException | java.util.NoSuchElementException exception) {
            return formula;
        }
    }
}
