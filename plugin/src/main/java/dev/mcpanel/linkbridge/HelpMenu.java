package dev.mcpanel.linkbridge;

import java.util.List;
import java.util.Locale;
import java.util.Map;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Sound;
import org.bukkit.entity.Player;

/** /help. */
final class HelpMenu {

    private final LinkBridgePlugin plugin;


    HelpMenu(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void sendHelpWelcomeTip(Player player) {
        if (!plugin.isEnabled() || player == null || !player.isOnline()) return;
        Component tip = Component.text(plugin.languages.tr(player, "[Гайд Oasis] ", "[Oasis Guide] "), NamedTextColor.AQUA, TextDecoration.BOLD)
                .append(Component.text(plugin.languages.tr(player, "Новичок или нужна подсказка? Нажмите ", "New here or need a refresher? Click "), NamedTextColor.GRAY))
                .append(Component.text("/help", NamedTextColor.WHITE, TextDecoration.UNDERLINED)
                        .clickEvent(ClickEvent.runCommand("/help"))
                        .hoverEvent(HoverEvent.showText(Component.text(
                                plugin.languages.tr(player, "Открыть интерактивный гайд сервера", "Open the interactive server guide"),
                                NamedTextColor.AQUA))))
                .append(Component.text(plugin.languages.tr(player, ", а язык меняется через ", " — or switch language with "), NamedTextColor.GRAY))
                .append(Component.text("/lang", NamedTextColor.WHITE, TextDecoration.UNDERLINED)
                        .clickEvent(ClickEvent.runCommand("/lang"))
                        .hoverEvent(HoverEvent.showText(Component.text(
                                plugin.languages.tr(player, "Выбрать язык (RU / EN)", "Select language (RU / EN)"),
                                NamedTextColor.AQUA))));
        player.sendMessage(tip);
    }

    private Component helpTabButton(Player player, String label, String topic, boolean active) {
        Component base = active
                ? Component.text("[" + label + "] ", NamedTextColor.YELLOW, TextDecoration.BOLD)
                : Component.text("[" + label + "] ", NamedTextColor.AQUA);
        return base
                .clickEvent(ClickEvent.runCommand(topic == null ? "/help" : "/help " + topic))
                .hoverEvent(HoverEvent.showText(Component.text(
                        topic == null
                                ? plugin.languages.tr(player, "Показать обзор", "Show overview")
                                : plugin.languages.tr(player, "Открыть раздел: " + label, "Open " + label + " section"),
                        NamedTextColor.AQUA)));
    }

    private Component helpCmdLine(Player player, String cmd, String description, boolean runImmediately) {
        ClickEvent click = runImmediately
                ? ClickEvent.runCommand(cmd)
                : ClickEvent.suggestCommand(cmd + " ");
        String hint = runImmediately
                ? plugin.languages.tr(player, "Нажмите, чтобы выполнить " + cmd, "Click to run " + cmd)
                : plugin.languages.tr(player, "Нажмите, чтобы подставить " + cmd + " в чат", "Click to fill " + cmd + " in chat");
        return Component.text("  • ", NamedTextColor.DARK_AQUA)
                .append(Component.text(cmd, NamedTextColor.WHITE, TextDecoration.BOLD)
                        .clickEvent(click)
                        .hoverEvent(HoverEvent.showText(Component.text(hint, NamedTextColor.AQUA))))
                .append(Component.text(" — " + description, NamedTextColor.GRAY));
    }

    void helpCommand(Player player, String[] args) {
        String topic = args.length == 0 ? "overview" : args[0].toLowerCase(Locale.ROOT);
        if (!List.of("overview", "basics", "travel", "spawn", "privates", "economy", "clans", "chat").contains(topic)) {
            player.sendMessage(Component.text(plugin.languages.tr(player, "[Гайд Oasis] ", "[Oasis Guide] "), NamedTextColor.AQUA, TextDecoration.BOLD)
                    .append(Component.text(
                            plugin.languages.tr(player,
                                    "Неизвестный раздел. Используйте: /help [basics|travel|spawn|privates|economy|clans|chat]",
                                    "Unknown section. Use: /help [basics|travel|spawn|privates|economy|clans|chat]"),
                            NamedTextColor.RED)));
            return;
        }

        boolean en = plugin.languages.isEnglish(player);
        player.sendMessage(Component.text(""));
        player.sendMessage(Component.text("━━━ ", NamedTextColor.DARK_AQUA)
                .append(Component.text(en ? "Oasis Aero · Interactive Guide" : "Oasis Aero · Интерактивный гайд", NamedTextColor.AQUA, TextDecoration.BOLD))
                .append(Component.text(" ━━━", NamedTextColor.DARK_AQUA)));

        switch (topic) {
            case "basics" -> {
                player.sendMessage(Component.text(en ? "Basics · Account, Quests & Reports:" : "Основы · Аккаунт, квесты и репорты:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/website link", en ? "link Minecraft to your web account (up to 3)" : "привязать аккаунт к сайту по коду (до 3)", false));
                player.sendMessage(helpCmdLine(player, "/website email", en ? "privately view your linked website email" : "приватно узнать привязанную почту сайта", true));
                player.sendMessage(helpCmdLine(player, "/lang", en ? "switch server language & spawn holograms (RU / EN)" : "сменить язык сервера и голограмм (RU / EN)", true));
                player.sendMessage(helpCmdLine(player, "/quests", en ? "starter chapters & daily contracts for coins" : "стартовые главы и ежедневные квесты за монеты", true));
                player.sendMessage(helpCmdLine(player, "/services repair", en ? "repair iron/gold/diamond/netherite gear (3/day)" : "ремонт снаряжения (железо/золото/алмаз/незерит)", false));
                player.sendMessage(helpCmdLine(player, "/report", en ? "send bug/player report (synced with Web/Discord/TG)" : "жалоба/баг-репорт (сайт, Discord и Telegram)", false));
                player.sendMessage(helpCmdLine(player, "/report reply", en ? "reply to your latest report thread" : "ответить в ветку своего репорта", false));
                player.sendMessage(helpCmdLine(player, "/sb", en ? "toggle the Oasis Aero HUD sidebar" : "включить или скрыть HUD справа", true));
            }
            case "travel" -> {
                player.sendMessage(Component.text(en ? "Travel · Teleports & Shrek Portal:" : "Телепорты · RTP, спавн и портал Шрека:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/spawn", en ? "teleport to spawn (5s warmup, 1m cooldown)" : "на спавн (5с стоять, кулдаун 1м, блок в PvP)", true));
                player.sendMessage(helpCmdLine(player, "/back", en ? "return after /spawn while still at spawn" : "вернуться после /spawn, не покидая спавн", true));
                player.sendMessage(helpCmdLine(player, "/bed", en ? "teleport to bed/anchor (5s warmup, 1m cooldown)" : "к кровати/якорю (5с стоять, кулдаун 1м, блок в PvP)", true));
                player.sendMessage(helpCmdLine(player, "/rtp", en ? "random TP inside map (200-950, 1h cooldown)" : "случайный ТП по карте (200-950, кулдаун 1ч)", true));
                player.sendMessage(helpCmdLine(player, "/rtp far", en ? "random TP outside map (1100-4800, 1h shared CD)" : "дальний ТП за карту (1100-4800, общий КД 1ч)", true));
                player.sendMessage(Component.text(en
                        ? "  • Shrek Portal at spawn (-24,157,-3 → -19,158,3) launches /rtp far."
                        : "  • Портал Шрека на спавне (-24,157,-3 → -19,158,3) запускает /rtp far.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • All teleports require standing still for 5s and are blocked during 30s PvP combat."
                        : "  • Все ТП требуют стоять 5с на месте и блокируются в 30с PvP-бою.", NamedTextColor.GRAY));
            }
            case "spawn" -> {
                player.sendMessage(Component.text(en ? "Spawn, PvP Arena & Casino:" : "Спавн, PvP-арена и казино:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(Component.text(en
                        ? "  • Safe 240×240 zone: no fall damage, constant snow, keepInventory, no mobs."
                        : "  • Зона 240×240: без урона от падения, снег, keepInventory, без мобов.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • Outside spawn, death graves (GravesSystem) can be looted by any player!"
                        : "  • Вне спавна сундуки смерти (GravesSystem) могут лутать другие игроки!", NamedTextColor.YELLOW));
                player.sendMessage(Component.text(en
                        ? "  • PvP combat (30s): BossBar timer; barrier knocks fighting players back outside spawn."
                        : "  • PvP-бой (30с): BossBar-таймер; барьер отталкивает бойцов от входа на спавн.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • Spawn PvP Arena (-62,150,-46 → -14,170,-14): enter/exit alerts & keepInventory."
                        : "  • PvP-арена (-62,150,-46 → -14,170,-14): уведомления входа/выхода и keepInventory.", NamedTextColor.GRAY));
                player.sendMessage(helpCmdLine(player, "/casino", en ? "Lucky Chest & Minesweeper inside spawn casino (or RMB machines)" : "Сундук удачи и Сапёр в казино на спавне (или ПКМ по автоматам)", true));
                player.sendMessage(Component.text(en
                        ? "  • NPCs: Auction, Pickaxes, Mail, Quests, Mine + Starter House."
                        : "  • NPC: Аукцион, Кирки, Почта, Квесты, Шахта + Стартовый домик.", NamedTextColor.GRAY));
            }
            case "privates" -> {
                player.sendMessage(Component.text(en ? "Privates · Cores, Fuel Mine & Raids:" : "Приваты · Ядра, шахта и рейды:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/ps buy", en ? "buy core (" + ServerRules.numbers(ServerRules.current().privatePrices(), true) + " coins; infinite Y)" : "купить ядро (" + ServerRules.numbers(ServerRules.current().privatePrices(), false) + "; высота ∞)", true));
                player.sendMessage(helpCmdLine(player, "/ps gui", en ? "manage cores, members & fuel (up to " + FuelRules.maxStoredFuel() / 3600L + "h)" : "управление ядрами, участниками и топливом (до 72ч)", true));
                player.sendMessage(helpCmdLine(player, "/ps border", en ? "highlight your private zone perimeter" : "подсветить границы привата частицами", true));
                player.sendMessage(helpCmdLine(player, "/home", en ? "teleport to your placed & fueled core" : "телепорт к активному ядру привата", true));
                player.sendMessage(helpCmdLine(player, "/mine", en ? "" + ExpeditionRules.minutes() + "-min Fuel Mine with confirm GUI (" + ExpeditionRules.cooldownHours() + "h CD)" : "шахта топлива " + ExpeditionRules.minutes() + " мин с GUI подтверждения (КД " + ExpeditionRules.cooldownHours() + "ч)", true));
                player.sendMessage(helpCmdLine(player, "/minershop", en ? "Prospector Pickaxes (200/1.8k/9.5k/24k; free reclaim if destroyed)" : "кирки старателя (200/1.8k/9.5k/24k; возврат если пропала)", true));
                player.sendMessage(helpCmdLine(player, "/raid", en ? "Breach Charge (10,000) & Raid TNT (4,000)" : "Пробивной заряд (10 000) и Рейд-TNT (4 000)", true));
                player.sendMessage(Component.text(en
                        ? "  • Off-map privates are compact (1×1 T1, 5×5 T4/1 core, 10×10 T4/3 cores); full sizes on the map."
                        : "  • Вне карты приваты компактнее (1×1 1ур., 5×5 4ур./1 ядро, 10×10 4ур./3 ядра); на карте — полные.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • Destroyed pickaxes (lava/despawn/void/break) are reclaimed free; stolen/stored ones are not."
                        : "  • Возврат кирки работает только при уничтожении (лава/деспавн/бездна/поломка), не при краже.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • Normal TNT cannot break privates. Raid TNT blasts obsidian/water/chests & auto-regenerates."
                        : "  • Обычный TNT не ломает приваты. Рейд-TNT берёт обсидиан/воду/сундуки с автовосстановлением.", NamedTextColor.GRAY));
            }
            case "economy" -> {
                player.sendMessage(Component.text(en ? "Economy · Coins, Market, Mail & Casino:" : "Экономика · Монеты, рынок, почта и казино:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/bal", en ? "check your current coin balance" : "проверить текущий баланс монет", true));
                player.sendMessage(helpCmdLine(player, "/bank", en ? "open the Web Bank to deposit/withdraw coins" : "открыть Web-банк (вклад/вывод монет)", true));
                player.sendMessage(helpCmdLine(player, "/ah", en ? "browse & buy Marketplace listings (/market)" : "открыть аукцион / маркетплейс сервера", true));
                player.sendMessage(helpCmdLine(player, "/sell", en ? "list held item (/sell <price> [stack])" : "выставить предмет из руки (/sell <цена> [стак])", false));
                player.sendMessage(helpCmdLine(player, "/mail", en ? "open offline mail & web parcel deliveries" : "проверить и забрать посылки с сайта (/mail)", true));
                player.sendMessage(helpCmdLine(player, "/casino", en ? "roulette & minesweeper at spawn (10-100k bets)" : "рулетка и сапёр на спавне (ставки 10-100 000)", true));
                player.sendMessage(Component.text(en
                        ? "  • Shared Web Bank powers website Minefall (with demo mode). All custom items glow (glint)."
                        : "  • Единый Web-банк работает и в Minefall на сайте (есть демо). Все кастом-предметы с эффектом чар.", NamedTextColor.GRAY));
            }
            case "clans" -> {
                player.sendMessage(Component.text(en ? "Clans · Factions, Diplomacy & Treasury:" : "Кланы · Фракции, дипломатия и казна:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/clan create", en ? "found a clan (/clan create <tag> <name>)" : "создать клан (/clan create <тег> <название>)", false));
                player.sendMessage(helpCmdLine(player, "/clan invite", en ? "invite an online player (/clan invite <player>)" : "пригласить игрока (/clan invite <ник>)", false));
                player.sendMessage(helpCmdLine(player, "/clan home", en ? "teleport to clan base (/clan sethome to set)" : "телепорт на базу клана (/clan sethome)", true));
                player.sendMessage(helpCmdLine(player, "/clan bank", en ? "deposit/view clan treasury" : "открыть/пополнить казну клана", true));
                player.sendMessage(helpCmdLine(player, "/clan info", en ? "view members, allies & enemies" : "состав клана, союзники и враги", true));
            }
            case "chat" -> {
                player.sendMessage(Component.text(en ? "Chat · Web, Discord & Telegram Bridge:" : "Чат · Мост с сайтом, Discord и Telegram:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/tell", en ? "private DM to player or web user (/tell <name> <msg>)" : "ЛС игроку или на сайт (/tell <ник> <текст>)", false));
                player.sendMessage(helpCmdLine(player, "/r", en ? "reply to your latest DM (/r <msg>)" : "ответить на последнее ЛС (/r <текст>)", false));
                player.sendMessage(helpCmdLine(player, "/sb", en ? "toggle the sidebar scoreboard" : "переключить боковой HUD", true));
                player.sendMessage(Component.text(en
                        ? "  • Global chat bridges Game ↔ Web ↔ Discord ↔ Telegram. DMs stay private."
                        : "  • Общий чат связан: Игра ↔ Сайт ↔ Discord ↔ Telegram. ЛС приватны.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • Anti-spam: 1 msg / 2s, 5 msgs / 12s → auto-mute. Clients: Java 1.13–26.4.1 & Bedrock."
                        : "  • Антиспам: 1 сообщ./2с, 5/12с → автомут. Клиенты: Java 1.13–26.4.1 и Bedrock.", NamedTextColor.GRAY));
                if (!plugin.panelUrl.isBlank() && !plugin.panelUrl.contains("${")) {
                    player.sendMessage(Component.text(en ? "  • Web Panel, News & 3D Map: " : "  • Сайт, новости и 3D-карта: ", NamedTextColor.GRAY)
                            .append(Component.text(plugin.panelUrl, NamedTextColor.AQUA)));
                }
            }
            default -> {
                player.sendMessage(Component.text(en ? "Quick Start (click any highlighted command):" : "Быстрый старт (нажмите на любую команду):", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/website link", en ? "1. Link your web account (stats, bank, mail, bots)" : "1. Привяжите аккаунт к сайту (банк, почта, боты)", false));
                player.sendMessage(helpCmdLine(player, "/quests", en ? "2. Complete starter quests for early coins" : "2. Выполните стартовые квесты для монет", true));
                player.sendMessage(helpCmdLine(player, "/ps buy", en ? "3. Claim a core (" + ServerRules.number(PrivateRules.nextBlockPrice(0), true) + "c) & mine fuel in /mine" : "3. Купите ядро (" + ServerRules.number(PrivateRules.nextBlockPrice(0), false) + " монет) и добудьте топливо в /mine", true));
                player.sendMessage(helpCmdLine(player, "/rtp", en ? "4. Explore the world or jump in Shrek's mouth!" : "4. Исследуйте мир или прыгайте в рот Шреку!", true));
                player.sendMessage(helpCmdLine(player, "/ah", en ? "5. Trade on Marketplace & visit /casino at spawn" : "5. Торгуйте на рынке и заходите в /casino", true));
                player.sendMessage(helpCmdLine(player, "/lang", en ? "6. Switch personal language & holograms (RU/EN)" : "6. Выберите язык и голограммы (RU/EN)", true));
            }
        }

        Component nav = Component.text(en ? "Sections: " : "Разделы: ", NamedTextColor.DARK_GRAY)
                .append(helpTabButton(player, en ? "Overview" : "Обзор", null, "overview".equals(topic)))
                .append(helpTabButton(player, en ? "Basics" : "Основы", "basics", "basics".equals(topic)))
                .append(helpTabButton(player, en ? "Travel" : "ТП", "travel", "travel".equals(topic)))
                .append(helpTabButton(player, en ? "Spawn" : "Спавн", "spawn", "spawn".equals(topic)))
                .append(helpTabButton(player, en ? "Privates" : "Приваты", "privates", "privates".equals(topic)))
                .append(helpTabButton(player, en ? "Economy" : "Экон.", "economy", "economy".equals(topic)))
                .append(helpTabButton(player, en ? "Clans" : "Кланы", "clans", "clans".equals(topic)))
                .append(helpTabButton(player, en ? "Chat" : "Чат", "chat", "chat".equals(topic)));
        player.sendMessage(nav);
        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.5f, 1.35f);
    }
}
