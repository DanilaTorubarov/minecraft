package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import org.bukkit.Color;
import org.bukkit.Location;
import org.bukkit.World;
import org.bukkit.entity.Player;

/** Texts floating at the spawn, in the language of each player. */
final class Holograms {

    private final LinkBridgePlugin plugin;

    private final java.util.List<org.bukkit.entity.TextDisplay> ruHolograms = new java.util.ArrayList<>();
    private final java.util.List<org.bukkit.entity.TextDisplay> enHolograms = new java.util.ArrayList<>();

    private static final java.util.List<LocalizedHoloSpec> SPAWN_HOLO_SPECS = java.util.List.of(
        new LocalizedHoloSpec(0.4669, 196.1165, 4.9128, -0.75f, -4.05f, 1.8f, true,
            org.bukkit.entity.Display.Billboard.VERTICAL,
            "<gradient:#38bdf8:#a5f3fc><bold>✦ OASIS AERO ✦</bold></gradient>\n<gradient:#7dd3fc:#ffffff>Добро пожаловать</gradient>\n<color:#38bdf8><bold>↓ ПРЫГАЙ! ↓</bold></color>\n<color:#38bdf8><bold>/help </bold></color><gradient:#7dd3fc:#ffffff>— гайд</gradient>",
            "<gradient:#38bdf8:#a5f3fc><bold>✦ OASIS AERO ✦</bold></gradient>\n<gradient:#7dd3fc:#ffffff>Welcome</gradient>\n<color:#38bdf8><bold>↓ JUMP! ↓</bold></color>\n<color:#38bdf8><bold>/help </bold></color><gradient:#7dd3fc:#ffffff>— guide</gradient>"),
        new LocalizedHoloSpec(-2.6647, 158.5, 7.5289, 147.0f, 35.55f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>✦ АУКЦИОН И МАРКЕТ ✦</bold></gradient>\n<color:#e2e8f0>Покупай и продавай предметы</color>\n<color:#e2e8f0>прямо в игре или на сайте</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть меню</color>\n<color:#7dd3fc>▸ /ah</color> <color:#94a3b8>— список всех лотов</color>\n<color:#7dd3fc>▸ /ah sell <цена></color> <color:#94a3b8>— выставить предмет</color>\n<color:#94a3b8>Синхронизация: </color><color:#38bdf8>oasisaero.ru</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>✦ AUCTION & MARKET ✦</bold></gradient>\n<color:#e2e8f0>Buy & sell items</color>\n<color:#e2e8f0>in-game or on the website</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open menu</color>\n<color:#7dd3fc>▸ /ah</color> <color:#94a3b8>— browse all listings</color>\n<color:#7dd3fc>▸ /ah sell <price></color> <color:#94a3b8>— list item</color>\n<color:#94a3b8>Synced with </color><color:#38bdf8>oasisaero.ru</color>"),
        new LocalizedHoloSpec(-16.6230, 160.2493, 0.5775, 90.41f, 66.47f, 1.3f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#65a30d:#bef264><bold>✦ ПОРТАЛ ШРЕКА ✦</bold></gradient>\n<color:#f8fafc>Прыгай в рот — унесёт в дальние земли!</color>\n<color:#ef4444><bold>↓ RTP FAR (1100–4800 блоков) ↓</bold></color>",
            "<gradient:#65a30d:#bef264><bold>✦ SHREK PORTAL ✦</bold></gradient>\n<color:#f8fafc>Jump in his mouth for a far teleport!</color>\n<color:#ef4444><bold>↓ RTP FAR (1100–4800 blocks) ↓</bold></color>"),
        new LocalizedHoloSpec(-9.3275, 156.3035, -23.3187, 99.45f, 37.73f, 1.3f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#ef4444:#fb923c><bold>⚔ PVP АРЕНА ⚔</bold></gradient>\n<color:#e2e8f0>Здесь разрешено PvP между игроками</color>\n<color:#4ade80>✔ Вещи и опыт сохраняются</color>\n<color:#7dd3fc>✦ Отработка боя без потерь ✦</color>",
            "<gradient:#ef4444:#fb923c><bold>⚔ PVP ARENA ⚔</bold></gradient>\n<color:#e2e8f0>Player vs Player combat enabled</color>\n<color:#4ade80>✔ Keep inventory & XP</color>\n<color:#7dd3fc>✦ Safe duel zone with zero loss ✦</color>"),
        new LocalizedHoloSpec(-1.5116, 158.3742, -8.1017, -178.36f, 3.08f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#f59e0b:#fde047><bold>⛏ КИРКИ СТАРАТЕЛЯ ⛏</bold></gradient>\n<color:#e2e8f0>Покупай спец-кирки и припасы</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть магазин</color>\n<color:#7dd3fc>▸ /minershop</color> <color:#94a3b8>— магазин кирок</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— вход в шахту (5 мин)</color>",
            "<gradient:#f59e0b:#fde047><bold>⛏ PROSPECTOR PICKAXES ⛏</bold></gradient>\n<color:#e2e8f0>Buy special pickaxes & gear</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open shop</color>\n<color:#7dd3fc>▸ /minershop</color> <color:#94a3b8>— pickaxe shop</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— enter mine (5 min)</color>"),
        new LocalizedHoloSpec(29.7737, 158.0006, -18.1510, -171.53f, 11.92f, 1.1f, false,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>✉ ПОЧТА И ПОСЫЛКИ ✉</bold></gradient>\n<color:#e2e8f0>Получай предметы и монеты</color>\n<color:#e2e8f0>от игроков и с сайта</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть ящик</color>\n<color:#7dd3fc>▸ /mail</color> <color:#94a3b8>— забрать посылки</color>\n<color:#94a3b8>Отправка доступна на </color><color:#38bdf8>oasisaero.ru</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>✉ MAIL & PARCELS ✉</bold></gradient>\n<color:#e2e8f0>Receive items & coins</color>\n<color:#e2e8f0>from players and the website</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open mailbox</color>\n<color:#7dd3fc>▸ /mail</color> <color:#94a3b8>— claim parcels</color>\n<color:#94a3b8>Send parcels at </color><color:#38bdf8>oasisaero.ru</color>"),
        new LocalizedHoloSpec(-14.4433, 157.1165, 38.5677, 50.61f, 8.35f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#f59e0b:#fde047><bold>★ КВЕСТЫ И КОНТРАКТЫ ★</bold></gradient>\n<color:#e2e8f0>Выполняй задания и зарабатывай</color>\n<color:#e2e8f0>монеты на приваты и кирки</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть меню квестов</color>\n<color:#7dd3fc>▸ /quests</color> <color:#94a3b8>— стартовые и ежедневные</color>\n<color:#4ade80>До 1 200 монет в день на контрактах!</color>",
            "<gradient:#f59e0b:#fde047><bold>★ QUESTS & CONTRACTS ★</bold></gradient>\n<color:#e2e8f0>Complete quests and earn</color>\n<color:#e2e8f0>coins for privates & pickaxes</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open quests menu</color>\n<color:#7dd3fc>▸ /quests</color> <color:#94a3b8>— starter & daily contracts</color>\n<color:#4ade80>Up to 1,200 coins/day from contracts!</color>"),
        new LocalizedHoloSpec(11.4613, 160.1165, 36.2321, -84.09f, 35.27f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#06b6d4:#67e8f9><bold>◆ ШАХТА ТОПЛИВА ◆</bold></gradient>\n<color:#e2e8f0>Добывай кристаллы топлива</color>\n<color:#e2e8f0>для своих приватов (5 минут)</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— войти в шахту</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— статус и кулдаун (4 часа)</color>\n<color:#f59e0b>Нужна кирка старателя (/minershop)</color>",
            "<gradient:#06b6d4:#67e8f9><bold>◆ FUEL MINE ◆</bold></gradient>\n<color:#e2e8f0>Mine fuel crystals</color>\n<color:#e2e8f0>for your privates (5 minutes)</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— enter mine</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— status & cooldown (4 hours)</color>\n<color:#f59e0b>Prospector pickaxe required (/minershop)</color>"),
        new LocalizedHoloSpec(58.4247, 158.0038, 5.9917, -88.75f, 54.90f, 1.15f, false,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>✦ СТАРТОВЫЙ ДОМИК ✦</bold></gradient>\n<color:#e2e8f0>Всё необходимое для комфортного старта</color>\n<color:#7dd3fc>▸ Верстаки, печи и наковальни</color>\n<color:#7dd3fc>▸ Стол зачарования и точило</color>\n<color:#7dd3fc>▸ Зельеварки и базовые станки</color>\n<color:#4ade80>Пользуйся свободно — вход открыт всем!</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>✦ STARTER HOUSE ✦</bold></gradient>\n<color:#e2e8f0>Everything you need to get started</color>\n<color:#7dd3fc>▸ Crafting tables, furnaces & anvils</color>\n<color:#7dd3fc>▸ Enchanting table & grindstone</color>\n<color:#7dd3fc>▸ Brewing stands & utility stations</color>\n<color:#4ade80>Free to use — open to everyone!</color>"),
        new LocalizedHoloSpec(0.5844, 160.9858, -31.6995, -179.87f, 12.75f, 1.4f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#f59e0b:#fde047><bold>✦ OASIS CASINO ✦</bold></gradient>\n<color:#e2e8f0>Испытай удачу и приумножь монеты!</color>\n<color:#7dd3fc>▸ Слоты · Мины</color>\n<color:#94a3b8>Честная игра · Синхронизация с </color><color:#38bdf8>oasisaero.ru</color>",
            "<gradient:#f59e0b:#fde047><bold>✦ OASIS CASINO ✦</bold></gradient>\n<color:#e2e8f0>Try your luck and multiply your coins!</color>\n<color:#7dd3fc>▸ Slots · Mines</color>\n<color:#94a3b8>Fair play · Synced with </color><color:#38bdf8>oasisaero.ru</color>"),
        new LocalizedHoloSpec(7.4464, 159.4560, -36.4648, -90.40f, 69.37f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>🎰 СЛОТЫ 🎰</bold></gradient>\n<color:#e2e8f0>Крути барабан и лови джекпот</color>\n<color:#4ade80>▸ ПКМ по автомату — играть</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>🎰 SLOTS 🎰</bold></gradient>\n<color:#e2e8f0>Spin the reel & win the jackpot</color>\n<color:#4ade80>▸ Right-click machine — play</color>"),
        new LocalizedHoloSpec(3.9858, 158.3165, -41.0911, -106.75f, 61.27f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#ef4444:#fb923c><bold>💣 МИНЫ 💣</bold></gradient>\n<color:#e2e8f0>Открывай клетки и забирай множитель</color>\n<color:#4ade80>▸ ПКМ по столу — играть</color>",
            "<gradient:#ef4444:#fb923c><bold>💣 MINES 💣</bold></gradient>\n<color:#e2e8f0>Reveal tiles & cash out your multiplier</color>\n<color:#4ade80>▸ Right-click table — play</color>")
    );

    Holograms(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void removeLocalizedHolograms() {
        for (org.bukkit.entity.TextDisplay td : ruHolograms) {
            try { if (td != null && td.isValid()) td.remove(); } catch (Exception ignored) {}
        }
        for (org.bukkit.entity.TextDisplay td : enHolograms) {
            try { if (td != null && td.isValid()) td.remove(); } catch (Exception ignored) {}
        }
        ruHolograms.clear();
        enHolograms.clear();
    }

    private org.bukkit.entity.TextDisplay createHoloEntity(org.bukkit.World world, LocalizedHoloSpec spec, String mini) {
        org.bukkit.Location loc = new org.bukkit.Location(world, spec.x(), spec.y(), spec.z(), spec.yaw(), spec.pitch());
        loc.getChunk().load(true);
        return world.spawn(loc, org.bukkit.entity.TextDisplay.class, td -> {
            td.text(net.kyori.adventure.text.minimessage.MiniMessage.miniMessage().deserialize(mini));
            td.setBillboard(spec.billboard());
            td.setAlignment(org.bukkit.entity.TextDisplay.TextAlignment.CENTER);
            td.setShadowed(spec.shadow());
            td.setSeeThrough(false);
            td.setLineWidth(1000);
            td.setViewRange(2.0f);
            td.setBackgroundColor(org.bukkit.Color.fromARGB(0, 0, 0, 0));
            td.setPersistent(false);
            td.setShadowRadius(0f);
            org.bukkit.util.Transformation t = td.getTransformation();
            t.getScale().set(spec.scale(), spec.scale(), spec.scale());
            td.setTransformation(t);
            td.setVisibleByDefault(false);
        });
    }

    void spawnLocalizedHolograms() {
        plugin.getServer().getScheduler().runTaskLater(plugin, () -> {
            removeLocalizedHolograms();
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : plugin.getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) return;
            for (LocalizedHoloSpec spec : SPAWN_HOLO_SPECS) {
                ruHolograms.add(createHoloEntity(overworld, spec, spec.ruMini()));
                enHolograms.add(createHoloEntity(overworld, spec, spec.enMini()));
            }
            for (Player p : plugin.getServer().getOnlinePlayers()) {
                refreshLocalizedHologramsForPlayer(p);
            }
            plugin.getLogger().info("[Holograms] Spawned " + SPAWN_HOLO_SPECS.size() + " per-player RU/EN holograms.");
        }, 60L);

        // Keep per-player hologram entities alive if spawn chunks unload/reload.
        plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
            if (ruHolograms.size() != SPAWN_HOLO_SPECS.size()) return;
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : plugin.getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) return;
            boolean respawned = false;
            for (int i = 0; i < SPAWN_HOLO_SPECS.size(); i++) {
                LocalizedHoloSpec spec = SPAWN_HOLO_SPECS.get(i);
                org.bukkit.entity.TextDisplay ru = ruHolograms.get(i);
                org.bukkit.entity.TextDisplay en = enHolograms.get(i);
                if (ru == null || !ru.isValid()) {
                    ruHolograms.set(i, createHoloEntity(overworld, spec, spec.ruMini()));
                    respawned = true;
                }
                if (en == null || !en.isValid()) {
                    enHolograms.set(i, createHoloEntity(overworld, spec, spec.enMini()));
                    respawned = true;
                }
            }
            if (respawned) {
                for (Player p : plugin.getServer().getOnlinePlayers()) {
                    refreshLocalizedHologramsForPlayer(p);
                }
            }
        }, 120L, 100L);
    }

    void refreshLocalizedHologramsForPlayer(Player player) {
        if (player == null || !player.isOnline()) return;
        boolean en = "en".equals(plugin.languages.getPlayerLang(player));
        for (org.bukkit.entity.TextDisplay td : ruHolograms) {
            if (td != null && td.isValid()) {
                if (en) player.hideEntity(plugin, td);
                else player.showEntity(plugin, td);
            }
        }
        for (org.bukkit.entity.TextDisplay td : enHolograms) {
            if (td != null && td.isValid()) {
                if (en) player.showEntity(plugin, td);
                else player.hideEntity(plugin, td);
            }
        }
    }
}
