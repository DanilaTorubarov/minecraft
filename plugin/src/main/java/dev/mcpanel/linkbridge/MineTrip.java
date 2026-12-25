package dev.mcpanel.linkbridge;

import java.util.Locale;

/**
 * A mine trip as it is kept on the player: seconds left and where to return. It is saved in the
 * same file as the player's position, so after a restart or a crash the two always agree.
 */
public record MineTrip(long secondsLeft, String world, double x, double y, double z, float yaw, float pitch) {

    public String encode() {
        return String.format(Locale.ROOT, "%d|%s|%.3f|%.3f|%.3f|%.1f|%.1f", secondsLeft, world, x, y, z, yaw, pitch);
    }

    /** null when there is no trip or it cannot be read. */
    public static MineTrip decode(String text) {
        if (text == null) return null;
        String[] part = text.split("\\|");
        if (part.length != 7) return null;
        try {
            return new MineTrip(Long.parseLong(part[0]), part[1], Double.parseDouble(part[2]), Double.parseDouble(part[3]),
                Double.parseDouble(part[4]), Float.parseFloat(part[5]), Float.parseFloat(part[6]));
        } catch (NumberFormatException broken) {
            return null;
        }
    }
}
