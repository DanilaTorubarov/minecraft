package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.Locale;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Sound;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;

/** The language of each player. */
final class Languages {

    private final LinkBridgePlugin plugin;


    Languages(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    String getPlayerLang(Player player) {
        if (player == null) return "ru";
        String cached = plugin.playerLanguage.get(player.getUniqueId());
        if ("en".equalsIgnoreCase(cached) || "ru".equalsIgnoreCase(cached)) {
            return cached.toLowerCase(Locale.ROOT);
        }
        if (plugin.playerLangKey != null) {
            String saved = player.getPersistentDataContainer().get(plugin.playerLangKey, org.bukkit.persistence.PersistentDataType.STRING);
            if ("en".equalsIgnoreCase(saved)) return "en";
        }
        return "ru";
    }

    static boolean isEnglish(String lang) {
        return "en".equalsIgnoreCase(lang);
    }

    boolean isEnglish(Player player) {
        return "en".equals(getPlayerLang(player));
    }

    String tr(Player player, String ru, String en) {
        return isEnglish(player) ? en : ru;
    }

    private static String tr(String lang, String ru, String en) {
        return isEnglish(lang) ? en : ru;
    }

    private String tr(CommandSender sender, String ru, String en) {
        return (sender instanceof Player player) ? tr(player, ru, en) : ru;
    }

    void syncPlayerLocaleFromPanel(Player player) {
        if (player == null || plugin.localeUrl == null || plugin.localeUrl.isBlank() || plugin.serviceToken == null || plugin.serviceToken.isBlank()) return;
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.post(plugin.localeUrl, "{\"uuid\":\"" + LinkBridgePlugin.jsonEscape(uuid.toString()) + "\"}", plugin.requestTimeout);
            if (response == null || response.statusCode() != 200) return;
            String raw = response.body() == null ? "" : response.body().trim().toLowerCase(Locale.ROOT);
            if (!"ru".equals(raw) && !"en".equals(raw)) return;
            final String resolved = raw;
            try {
                if (!plugin.isEnabled()) return;
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    plugin.playerLanguage.put(uuid, resolved);
                    if (player.isOnline()) {
                        if (plugin.playerLangKey != null) {
                            player.getPersistentDataContainer().set(plugin.playerLangKey, org.bukkit.persistence.PersistentDataType.STRING, resolved);
                        }
                        if (!plugin.scoreboardDisabled.contains(uuid)) {
                            plugin.hud.updatePlayerAeroScoreboard(player, net.kyori.adventure.text.minimessage.MiniMessage.miniMessage());
                        }
                        plugin.customItems.refreshCustomItemsForPlayer(player);
        plugin.holograms.refreshLocalizedHologramsForPlayer(player);
                    }
                });
            } catch (Exception ignored) {}
        });
    }

    void langCommand(Player player, String[] args) {
        if (args.length == 0) {
            String cur = getPlayerLang(player);
            player.sendMessage(Component.text(tr(player, "[Язык] Текущий язык сервера: ", "[Language] Current server language: "), NamedTextColor.AQUA)
                .append(Component.text("en".equals(cur) ? "English (EN)" : "Русский (RU)", NamedTextColor.WHITE, TextDecoration.BOLD)));
            Component switcher = Component.text(tr(player, "Переключить: ", "Switch: "), NamedTextColor.GRAY)
                .append(Component.text("[Русский (RU)] ", "ru".equals(cur) ? NamedTextColor.YELLOW : NamedTextColor.AQUA, TextDecoration.BOLD)
                    .clickEvent(ClickEvent.runCommand("/lang ru"))
                    .hoverEvent(HoverEvent.showText(Component.text("Включить русский язык", NamedTextColor.AQUA))))
                .append(Component.text("[English (EN)]", "en".equals(cur) ? NamedTextColor.YELLOW : NamedTextColor.AQUA, TextDecoration.BOLD)
                    .clickEvent(ClickEvent.runCommand("/lang en"))
                    .hoverEvent(HoverEvent.showText(Component.text("Switch server messages to English", NamedTextColor.AQUA))));
            player.sendMessage(switcher);
            return;
        }
        String choice = args[0].trim().toLowerCase(Locale.ROOT);
        if (!choice.equals("ru") && !choice.equals("en")) {
            player.sendMessage(tr(player,
                "§c[Язык] Использование: /lang [ru|en]",
                "§c[Language] Usage: /lang [ru|en]"));
            return;
        }
        plugin.playerLanguage.put(player.getUniqueId(), choice);
        if (plugin.playerLangKey != null) {
            player.getPersistentDataContainer().set(plugin.playerLangKey, org.bukkit.persistence.PersistentDataType.STRING, choice);
        }
        if (!plugin.scoreboardDisabled.contains(player.getUniqueId())) {
            plugin.hud.updatePlayerAeroScoreboard(player, net.kyori.adventure.text.minimessage.MiniMessage.miniMessage());
        }
        plugin.customItems.refreshCustomItemsForPlayer(player);
        plugin.holograms.refreshLocalizedHologramsForPlayer(player);
        if (plugin.localeSetUrl != null && !plugin.localeSetUrl.isBlank() && plugin.serviceToken != null && !plugin.serviceToken.isBlank()) {
            String payload = "{\"uuid\":\"" + LinkBridgePlugin.jsonEscape(player.getUniqueId().toString()) + "\",\"locale\":\"" + choice + "\"}";
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> plugin.post(plugin.localeSetUrl, payload, plugin.requestTimeout));
        }
        if ("en".equals(choice)) {
            player.sendMessage("§b[Language] §aServer language set to §fEnglish (EN)§a.");
        } else {
            player.sendMessage("§b[Язык] §aЯзык сервера установлен: §fРусский (RU)§a.");
        }
        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.7f, 1.35f);
    }
}
