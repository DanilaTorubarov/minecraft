package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import java.util.concurrent.ConcurrentLinkedQueue;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Sound;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;

/** Chat between the game and the website, private messages. */
final class Chat implements Listener {

    private final LinkBridgePlugin plugin;

    private final java.util.concurrent.ConcurrentLinkedQueue<ChatSyncItem> outgoingChatQueue = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private final java.util.concurrent.ConcurrentLinkedQueue<DmSyncItem> outgoingDmQueue = new java.util.concurrent.ConcurrentLinkedQueue<>();

    /** Chat waiting while the panel is down. Enough for a long outage, still bounded. */
    private static final int CHAT_QUEUE_LIMIT = 5000;

    Chat(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void tellCommand(Player player, String[] args) {
        if (args.length < 2) {
            player.sendMessage(plugin.languages.tr(player,
                "§b[ЛС] §7Использование: §f/tell <игрок> <сообщение> §7(или §f/msg§7, §f/w§7)",
                "§b[DM] §7Usage: §f/tell <player> <message> §7(or §f/msg§7, §f/w§7)"));
            return;
        }
        String targetName = args[0].trim();
        String message = String.join(" ", java.util.Arrays.copyOfRange(args, 1, args.length)).trim();
        dispatchPrivateMessage(player, targetName, message);
    }

    void replyCommand(Player player, String[] args) {
        if (args.length < 1) {
            player.sendMessage(plugin.languages.tr(player,
                "§b[ЛС] §7Использование: §f/r <сообщение>",
                "§b[DM] §7Usage: §f/r <message>"));
            return;
        }
        String partner = plugin.lastDmPartner.get(player.getUniqueId());
        if (partner == null || partner.isBlank()) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[ЛС] Вам ещё никто не писал личных сообщений.",
                "§c[DM] Nobody has sent you a direct message yet."));
            return;
        }
        String message = String.join(" ", args).trim();
        dispatchPrivateMessage(player, partner, message);
    }

    private Component replyHintButton(Player player) {
        return Component.text(plugin.languages.tr(player, " [Ответить]", " [Reply]"), NamedTextColor.YELLOW, TextDecoration.BOLD)
                .clickEvent(ClickEvent.suggestCommand("/r "))
                .hoverEvent(HoverEvent.showText(Component.text(
                    plugin.languages.tr(player, "Нажмите, чтобы ответить через /r", "Click to reply via /r"),
                    NamedTextColor.AQUA
                )));
    }

    private void dispatchPrivateMessage(Player sender, String targetName, String rawText) {
        String cleanText = DmRules.sanitizeMessage(rawText);
        if (!DmRules.isValidMessage(cleanText)) {
            if (cleanText.isEmpty()) {
                sender.sendMessage(plugin.languages.tr(sender,
                    "§c[ЛС] Сообщение не может быть пустым.",
                    "§c[DM] Message cannot be empty."));
            } else {
                sender.sendMessage(plugin.languages.tr(sender,
                    "§c[ЛС] Сообщение слишком длинное (макс. 256 символов).",
                    "§c[DM] Message is too long (max 256 chars)."));
            }
            return;
        }
        if (targetName.isEmpty() || targetName.length() > 64) {
            sender.sendMessage(plugin.languages.tr(sender,
                "§c[ЛС] Укажите корректное имя получателя.",
                "§c[DM] Please specify a valid recipient name."));
            return;
        }
        if (!DmRules.isValidTarget(sender.getName(), targetName)) {
            sender.sendMessage(plugin.languages.tr(sender,
                "§c[ЛС] Нельзя отправить сообщение самому себе.",
                "§c[DM] You cannot send a direct message to yourself."));
            return;
        }

        Player target = plugin.getServer().getPlayerExact(targetName);
        if (target == null) {
            for (Player online : plugin.getServer().getOnlinePlayers()) {
                if (online.getName().equalsIgnoreCase(targetName)) {
                    target = online;
                    break;
                }
            }
        }

        // A hidden staff member still gets the message, but the sender must not notice it.
        boolean known = target != null && plugin.staffMode.mayKnowOnline(sender, target);
        String resolvedRecipient = known ? target.getName() : targetName;
        if (target != null && plugin.isAuthenticated(target)) {
            Component toRecipient = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(plugin.languages.tr(target, "ЛС", "DM"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(sender.getName(), NamedTextColor.WHITE))
                .append(Component.text(plugin.languages.tr(target, " → Вы: ", " → You: "), NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.AQUA))
                .append(replyHintButton(target));
            target.sendMessage(toRecipient);
            target.playSound(target.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.5f, 1.4f);
            plugin.lastDmPartner.put(target.getUniqueId(), sender.getName());
        }
        if (known && plugin.isAuthenticated(target)) {
            Component toSender = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(plugin.languages.tr(sender, "ЛС", "DM"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(plugin.languages.tr(sender, "Вы → ", "You → ") + resolvedRecipient + ": ", NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.WHITE));
            sender.sendMessage(toSender);
        } else {
            Component toSender = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(plugin.languages.tr(sender, "ЛС · Сайт", "DM · Web"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(plugin.languages.tr(sender, "Вы → ", "You → ") + resolvedRecipient + ": ", NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.WHITE));
            sender.sendMessage(toSender);
        }

        plugin.lastDmPartner.put(sender.getUniqueId(), resolvedRecipient);
        if (outgoingDmQueue.size() < CHAT_QUEUE_LIMIT) {
            outgoingDmQueue.add(new DmSyncItem(UUID.randomUUID().toString(), sender.getName(), sender.getUniqueId().toString(), resolvedRecipient, cleanText));
        }
    }

    /** Role in front of the name. A staff character already has its own badge (AdminConsole). */
    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void showRole(io.papermc.paper.event.player.AsyncChatEvent event) {
        Player player = event.getPlayer();
        if (plugin.staffMode.isStaffCharacter(player)) return;
        PlayerPrefixInfo role = plugin.playerPrefixes.get(player.getName().toLowerCase(Locale.ROOT));
        if (role == null || role.prefix() == null || role.prefix().isBlank()) return;
        event.renderer(io.papermc.paper.chat.ChatRenderer.viewerUnaware(
            (source, name, message) -> withRole(role, name, message, System.currentTimeMillis())));
    }

    /** "[ROLE] &lt;Name&gt; message": the usual chat line of the game with the role before it. */
    static Component withRole(PlayerPrefixInfo role, Component name, Component message, long nowMs) {
        return Component.text()
            .append(net.kyori.adventure.text.minimessage.MiniMessage.miniMessage().deserialize(role.tag(nowMs)))
            .append(Component.space())
            .append(Component.translatable("chat.type.text", name, message))
            .build();
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPlayerChat(io.papermc.paper.event.player.AsyncChatEvent event) {
        if (event.getPlayer() == null) return;
        String text = net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(event.message()).trim();
        if (text.isEmpty() || text.length() > 256) return;
        String username = event.getPlayer().getName();
        String uuid = event.getPlayer().getUniqueId().toString();
        if (outgoingChatQueue.size() < CHAT_QUEUE_LIMIT) {
            outgoingChatQueue.add(new ChatSyncItem(UUID.randomUUID().toString(), username, uuid, text));
        }
    }

    void syncChat() {
        if (plugin.internalBase == null || plugin.internalBase.isBlank() || plugin.serviceToken == null || plugin.serviceToken.isBlank()) return;
        List<ChatSyncItem> batch = new ArrayList<>();
        ChatSyncItem item;
        while (batch.size() < 50 && (item = outgoingChatQueue.poll()) != null) {
            batch.add(item);
        }
        List<DmSyncItem> dmBatch = new ArrayList<>();
        DmSyncItem dmItem;
        while (dmBatch.size() < 50 && (dmItem = outgoingDmQueue.poll()) != null) {
            dmBatch.add(dmItem);
        }

        com.google.gson.JsonObject root = new com.google.gson.JsonObject();
        com.google.gson.JsonArray incomingArr = new com.google.gson.JsonArray();
        for (ChatSyncItem c : batch) {
            com.google.gson.JsonObject obj = new com.google.gson.JsonObject();
            obj.addProperty("id", c.id());
            obj.addProperty("sender_name", c.senderName());
            obj.addProperty("uuid", c.uuid());
            obj.addProperty("text", c.text());
            incomingArr.add(obj);
        }
        root.add("incoming", incomingArr);

        com.google.gson.JsonArray onlineArr = new com.google.gson.JsonArray();
        for (String u : plugin.cachedOnlineAuthUuids) {
            onlineArr.add(u);
        }
        root.add("online_uuids", onlineArr);

        com.google.gson.JsonArray dmArr = new com.google.gson.JsonArray();
        for (DmSyncItem d : dmBatch) {
            com.google.gson.JsonObject obj = new com.google.gson.JsonObject();
            obj.addProperty("id", d.id());
            obj.addProperty("sender_name", d.senderName());
            obj.addProperty("sender_uuid", d.senderUuid());
            obj.addProperty("recipient_name", d.recipientName());
            obj.addProperty("text", d.text());
            dmArr.add(obj);
        }
        root.add("incoming_dms", dmArr);

        try {
            HttpResponse<String> response = plugin.post(plugin.internalBase + "/chat/sync", root.toString(), plugin.requestTimeout);
            if (response != null && response.statusCode() == 200) {
                com.google.gson.JsonObject resObj = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                com.google.gson.JsonArray outgoingArr = resObj.has("outgoing") && resObj.get("outgoing").isJsonArray()
                    ? resObj.getAsJsonArray("outgoing") : new com.google.gson.JsonArray();
                com.google.gson.JsonArray outgoingDmsArr = resObj.has("outgoing_dms") && resObj.get("outgoing_dms").isJsonArray()
                    ? resObj.getAsJsonArray("outgoing_dms") : new com.google.gson.JsonArray();

                if (outgoingArr.size() > 0 || outgoingDmsArr.size() > 0) {
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        for (com.google.gson.JsonElement el : outgoingArr) {
                            com.google.gson.JsonObject m = el.getAsJsonObject();
                            String senderName = m.get("sender_name").getAsString().replace("§", "").trim();
                            String text = m.get("text").getAsString().replace("§", "");
                            String src = (m.has("source") && !m.get("source").isJsonNull())
                                ? m.get("source").getAsString().trim().toLowerCase(Locale.ROOT)
                                : "";
                            String senderLower = senderName.toLowerCase(Locale.ROOT);
                            String badge = "Web";
                            net.kyori.adventure.text.format.TextColor badgeColor = NamedTextColor.AQUA;
                            if (senderLower.startsWith("[discord]") || "discord".equals(src)) {
                                badge = "Discord";
                                badgeColor = net.kyori.adventure.text.format.TextColor.color(0x5865F2);
                                if (senderLower.startsWith("[discord]")) {
                                    senderName = senderName.substring("[discord]".length()).trim();
                                }
                            } else if (senderLower.startsWith("[telegram]") || senderLower.startsWith("[tg]") || "telegram".equals(src)) {
                                badge = "Telegram";
                                badgeColor = net.kyori.adventure.text.format.TextColor.color(0x2AABEE);
                                if (senderLower.startsWith("[telegram]")) {
                                    senderName = senderName.substring("[telegram]".length()).trim();
                                } else if (senderLower.startsWith("[tg]")) {
                                    senderName = senderName.substring("[tg]".length()).trim();
                                }
                            }
                            Component comp = Component.text("[", NamedTextColor.DARK_GRAY)
                                .append(Component.text(badge, badgeColor))
                                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                                .append(Component.text(senderName, NamedTextColor.WHITE))
                                .append(Component.text(": ", NamedTextColor.GRAY))
                                .append(Component.text(text, NamedTextColor.WHITE));
                            plugin.getServer().broadcast(comp);
                        }

                        for (com.google.gson.JsonElement el : outgoingDmsArr) {
                            com.google.gson.JsonObject m = el.getAsJsonObject();
                            String senderName = m.get("sender_name").getAsString().replace("§", "").trim();
                            String text = m.get("text").getAsString().replace("§", "");
                            String src = (m.has("source") && !m.get("source").isJsonNull())
                                ? m.get("source").getAsString().trim().toLowerCase(Locale.ROOT)
                                : "";
                            String senderLower = senderName.toLowerCase(Locale.ROOT);
                            String dmBadge = "Web";
                            net.kyori.adventure.text.format.TextColor dmColor = NamedTextColor.AQUA;
                            if (senderLower.startsWith("[discord]") || "discord".equals(src)) {
                                dmBadge = "Discord";
                                dmColor = net.kyori.adventure.text.format.TextColor.color(0x5865F2);
                                if (senderLower.startsWith("[discord]")) {
                                    senderName = senderName.substring("[discord]".length()).trim();
                                }
                            } else if (senderLower.startsWith("[telegram]") || senderLower.startsWith("[tg]") || "telegram".equals(src)) {
                                dmBadge = "Telegram";
                                dmColor = net.kyori.adventure.text.format.TextColor.color(0x2AABEE);
                                if (senderLower.startsWith("[telegram]")) {
                                    senderName = senderName.substring("[telegram]".length()).trim();
                                } else if (senderLower.startsWith("[tg]")) {
                                    senderName = senderName.substring("[tg]".length()).trim();
                                }
                            }
                            com.google.gson.JsonArray recips = m.getAsJsonArray("recipient_uuids");
                            if (recips == null) continue;
                            for (com.google.gson.JsonElement rEl : recips) {
                                try {
                                    UUID recipUuid = UUID.fromString(rEl.getAsString());
                                    Player target = plugin.getServer().getPlayer(recipUuid);
                                    if (target != null && target.isOnline() && plugin.isAuthenticated(target)) {
                                        Component comp = Component.text("[", NamedTextColor.DARK_GRAY)
                                            .append(Component.text(plugin.languages.tr(target, "ЛС · " + dmBadge, "DM · " + dmBadge), dmColor))
                                            .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                                            .append(Component.text(senderName, NamedTextColor.WHITE))
                                            .append(Component.text(plugin.languages.tr(target, " → Вы: ", " → You: "), NamedTextColor.GRAY))
                                            .append(Component.text(text, NamedTextColor.AQUA))
                                            .append(replyHintButton(target));
                                        target.sendMessage(comp);
                                        target.playSound(target.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.5f, 1.4f);
                                        plugin.lastDmPartner.put(recipUuid, senderName);
                                    }
                                } catch (IllegalArgumentException ignored) {}
                            }
                        }
                    });
                }
            } else {
                // Repeating is safe: the panel stores each id once.
                outgoingChatQueue.addAll(batch);
                outgoingDmQueue.addAll(dmBatch);
            }
        } catch (Exception e) {
            outgoingChatQueue.addAll(batch);
            outgoingDmQueue.addAll(dmBatch);
        }
    }
}
