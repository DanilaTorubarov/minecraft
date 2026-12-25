package dev.mcpanel.linkbridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * Sends Minecraft's own statistics and advancements to the website. The game
 * writes them to one file per player when it saves (every few minutes and on
 * quit), so changed files are picked up from disk without touching the game thread.
 */
final class GameProgress {

    private static final int BATCH = 25;

    private final LinkBridgePlugin plugin;
    /** What was last sent: the change times of both files, per player. */
    private final Map<String, String> sent = new HashMap<>();

    GameProgress(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }

    /** The folder with "stats" and "advancements": newer versions keep it in "players". */
    static Path findPlayerFolder(File worldFolder) {
        for (File dir = worldFolder; dir != null; dir = dir.getParentFile()) {
            for (Path candidate : List.of(dir.toPath().resolve("players"), dir.toPath())) {
                if (Files.isDirectory(candidate.resolve("stats"))) return candidate;
            }
            if (new File(dir, "level.dat").isFile()) return null;
        }
        return null;
    }

    /** Runs on an async thread, one run at a time. */
    synchronized void sync() {
        if (plugin.internalBase == null || plugin.internalBase.isBlank()) return;
        var worlds = plugin.getServer().getWorlds();
        Path folder = worlds.isEmpty() ? null : findPlayerFolder(worlds.get(0).getWorldFolder().getAbsoluteFile());
        if (folder == null) return;
        File[] files = folder.resolve("stats").toFile().listFiles((dir, name) -> name.endsWith(".json"));
        if (files == null) return;

        JsonArray players = new JsonArray();
        Map<String, String> stamps = new HashMap<>();
        for (File file : files) {
            String uuid = file.getName().substring(0, file.getName().length() - 5);
            File advancements = folder.resolve("advancements").resolve(file.getName()).toFile();
            String stamp = file.lastModified() + ":" + advancements.lastModified();
            if (stamp.equals(sent.get(uuid)) || isStaff(uuid)) continue;
            try {
                JsonObject player = new JsonObject();
                player.addProperty("uuid", uuid);
                player.add("stats", readStats(Files.readString(file.toPath())));
                player.add("advancements", advancements.isFile()
                    ? readAdvancements(Files.readString(advancements.toPath())) : new JsonObject());
                players.add(player);
                stamps.put(uuid, stamp);
            } catch (Exception error) {
                // Half-written while the game saves: the next run reads it again.
                plugin.getLogger().fine("[Progress] Cannot read " + file.getName() + ": " + error);
            }
            if (players.size() == BATCH) {
                if (!send(players, stamps)) return;
                players = new JsonArray();
                stamps = new HashMap<>();
            }
        }
        if (!players.isEmpty()) send(players, stamps);
    }

    private boolean isStaff(String uuid) {
        try {
            return plugin.staffRanks.containsKey(UUID.fromString(uuid));
        } catch (IllegalArgumentException notAPlayer) {
            return true;
        }
    }

    private boolean send(JsonArray players, Map<String, String> stamps) {
        JsonObject body = new JsonObject();
        body.add("players", players);
        var response = plugin.post(plugin.internalBase + "/progress/report", body.toString(), plugin.requestTimeout);
        if (response == null || response.statusCode() >= 500 || response.statusCode() == 401
                || response.statusCode() == 403 || response.statusCode() == 404) {
            return false;
        }
        if (response.statusCode() != 200) {
            plugin.getLogger().warning("[Progress] The website refused statistics of " + players.size()
                + " player(s): " + response.statusCode());
        }
        sent.putAll(stamps);
        return true;
    }

    static JsonObject readStats(String json) {
        JsonObject root = JsonParser.parseString(json).getAsJsonObject();
        JsonObject result = new JsonObject();
        if (!root.has("stats")) return result;
        for (var category : root.getAsJsonObject("stats").entrySet()) {
            JsonObject entries = new JsonObject();
            for (var entry : category.getValue().getAsJsonObject().entrySet()) {
                long value = entry.getValue().getAsLong();
                if (value > 0) entries.addProperty(entry.getKey(), Math.min(value, Integer.MAX_VALUE));
            }
            if (!entries.isEmpty()) result.add(category.getKey(), entries);
        }
        return result;
    }

    /** Everything but recipe unlocks, which the game hides too. */
    static JsonObject readAdvancements(String json) {
        JsonObject result = new JsonObject();
        for (var entry : JsonParser.parseString(json).getAsJsonObject().entrySet()) {
            String key = entry.getKey();
            JsonElement value = entry.getValue();
            if (!value.isJsonObject() || key.contains(":recipes/")) continue;
            JsonObject progress = value.getAsJsonObject();
            JsonObject criteria = progress.has("criteria") ? progress.getAsJsonObject("criteria") : new JsonObject();
            String last = null;
            for (var step : criteria.entrySet()) {
                String at = step.getValue().getAsString();
                if (last == null || at.compareTo(last) > 0) last = at;
            }
            JsonObject row = new JsonObject();
            row.addProperty("done", progress.has("done") && progress.get("done").getAsBoolean());
            row.addProperty("steps", criteria.size());
            if (last != null) row.addProperty("at", last);
            result.add(key, row);
        }
        return result;
    }
}
