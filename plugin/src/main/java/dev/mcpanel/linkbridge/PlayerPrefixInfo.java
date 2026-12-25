package dev.mcpanel.linkbridge;

import java.util.Locale;

record PlayerPrefixInfo(String prefix, String color, String colorTo, String animation, int priority) {

    boolean animated() {
        return "flow".equals(animation) || "pulse".equals(animation) || "rainbow".equals(animation);
    }

    /** The prefix as MiniMessage text for this moment; an animated one changes with the time. */
    String tag(long nowMs) {
        String text = "<bold>" + prefix.replace("<", "").replace(">", "").replace("\\", "") + "</bold>";
        String from = isHex(color) ? color : "#38bdf8";
        // Without a second colour an animation shines through white.
        String to = isHex(colorTo) ? colorTo : (animated() ? "#ffffff" : from);
        double turn = (nowMs % 3000L) / 3000.0;
        return switch (animation == null ? "none" : animation) {
            // From -1 to 1 the gradient travels once through the text and joins up again.
            case "flow" -> String.format(Locale.ROOT, "<gradient:%s:%s:%s:%.2f>%s</gradient>", from, to, from, turn * 2 - 1, text);
            case "pulse" -> {
                String now = mix(from, to, (1 - Math.cos(turn * 2 * Math.PI)) / 2);
                yield "<color:" + now + ">" + text + "</color>";
            }
            case "rainbow" -> "<rainbow:" + (int) (turn * 10) + ">" + text + "</rainbow>";
            default -> from.equals(to)
                ? "<color:" + from + ">" + text + "</color>"
                : "<gradient:" + from + ":" + to + ">" + text + "</gradient>";
        };
    }

    static boolean isHex(String value) {
        return value != null && value.matches("^#[0-9a-fA-F]{6}$");
    }

    static String mix(String from, String to, double part) {
        int a = Integer.parseInt(from.substring(1), 16), b = Integer.parseInt(to.substring(1), 16), out = 0;
        for (int shift = 16; shift >= 0; shift -= 8) {
            int x = a >> shift & 255, y = b >> shift & 255;
            out |= (int) Math.round(x + (y - x) * part) << shift;
        }
        return String.format(Locale.ROOT, "#%06x", out);
    }
}
