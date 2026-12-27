package dev.mcpanel.linkbridge;

import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Sound;
import org.bukkit.entity.Player;

/** /help: a short guide in chat, one topic at a time. */
final class HelpMenu {

    private final LinkBridgePlugin plugin;


    HelpMenu(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void sendHelpWelcomeTip(Player player) {
        if (!plugin.isEnabled() || player == null || !player.isOnline()) return;
        boolean en = plugin.languages.isEnglish(player);
        Component tip = Component.text(en ? "New here? Type " : "Впервые здесь? Введите ", NamedTextColor.GRAY)
            .append(tipCommand("/menu", en ? "Open all features" : "Открыть все функции"))
            .append(Component.text(en ? " for all features or " : " — там все функции, или ", NamedTextColor.GRAY))
            .append(tipCommand("/help", en ? "Read the guide" : "Прочитать гайд"))
            .append(Component.text(en ? " for a simple guide. Language: " : " — там простой гайд. Язык: ", NamedTextColor.GRAY))
            .append(tipCommand("/lang", en ? "Change the language" : "Сменить язык"));
        player.sendMessage(tip);
    }

    private static Component tipCommand(String command, String hint) {
        return Component.text(command, NamedTextColor.AQUA, TextDecoration.UNDERLINED)
            .clickEvent(ClickEvent.runCommand(command))
            .hoverEvent(HoverEvent.showText(Component.text(hint, NamedTextColor.AQUA)));
    }

    /** Topics in reading order: id, Russian and English button. */
    private static final String[][] TOPICS = {
        {"start", "Начало", "Start"},
        {"money", "Монеты", "Coins"},
        {"travel", "Телепорты", "Teleports"},
        {"privates", "Приваты", "Privates"},
        {"mine", "Шахта", "Mine"},
        {"market", "Рынок", "Market"},
        {"spawn", "Спавн и бой", "Spawn and fights"},
        {"raids", "Рейды", "Raids"},
        {"clans", "Кланы", "Clans"},
        {"chat", "Чат", "Chat"},
        {"settings", "Настройки", "Settings"},
    };

    /** The names used before the guide was rewritten still open the right page. */
    static String topicId(String typed) {
        String topic = typed.toLowerCase(Locale.ROOT);
        for (String[] entry : TOPICS) {
            if (topic.equals(entry[0]) || topic.equalsIgnoreCase(entry[1]) || topic.equalsIgnoreCase(entry[2])) return entry[0];
        }
        return switch (topic) {
            case "overview", "basics", "1" -> "start";
            case "economy", "quests", "bank", "casino" -> "money";
            case "private", "ps", "home" -> "privates";
            case "pvp", "death" -> "spawn";
            case "raid" -> "raids";
            case "clan" -> "clans";
            case "ah", "mail", "sell" -> "market";
            case "rtp", "teleport" -> "travel";
            case "report", "lang", "website" -> "settings";
            default -> null;
        };
    }

    static List<String> topicIds() {
        return Arrays.stream(TOPICS).map(entry -> entry[0]).toList();
    }

    private Component topicButton(boolean en, String[] entry, boolean active) {
        String label = en ? entry[2] : entry[1];
        return Component.text("[" + label + "]", active ? NamedTextColor.YELLOW : NamedTextColor.AQUA)
            .clickEvent(ClickEvent.runCommand("/help " + entry[0]))
            .hoverEvent(HoverEvent.showText(Component.text((en ? "Read about: " : "Прочитать: ") + label, NamedTextColor.AQUA)))
            .append(Component.text(" "));
    }

    /** A command to click and, under it, what it does. A command with <words> is offered in chat instead of run. */
    private static Component command(boolean en, String command, String description) {
        int words = command.indexOf(" <");
        ClickEvent click = words < 0 ? ClickEvent.runCommand(command) : ClickEvent.suggestCommand(command.substring(0, words) + " ");
        String hint = words < 0 ? (en ? "Click to run it" : "Нажмите, чтобы выполнить")
            : (en ? "Click, then finish it in chat" : "Нажмите и допишите в чате");
        return Component.text(" " + command, NamedTextColor.AQUA)
            .clickEvent(click)
            .hoverEvent(HoverEvent.showText(Component.text(hint, NamedTextColor.YELLOW)))
            .append(Component.text(" — " + description, NamedTextColor.GRAY));
    }

    void helpCommand(Player player, String[] args) {
        boolean en = plugin.languages.isEnglish(player);
        String topic = args.length == 0 ? "start" : topicId(String.join(" ", args));
        if (topic == null) {
            player.sendMessage(Component.text(en ? "There is no such topic. Choose one of these:" : "Такой темы нет. Выберите одну из этих:", NamedTextColor.RED));
            player.sendMessage(topicButtons(en, null));
            return;
        }
        String[] name = Arrays.stream(TOPICS).filter(entry -> entry[0].equals(topic)).findFirst().orElseThrow();
        player.sendMessage(Component.empty());
        player.sendMessage(Component.text(en ? "Guide: " : "Гайд: ", NamedTextColor.DARK_AQUA)
            .append(Component.text(en ? name[2] : name[1], NamedTextColor.WHITE, TextDecoration.BOLD)));
        for (String line : lines(topic, en)) player.sendMessage(render(en, line));
        player.sendMessage(Component.text(en ? "All features in one window: " : "Все функции в одном окне: ", NamedTextColor.YELLOW)
            .append(Component.text("/menu", NamedTextColor.WHITE, TextDecoration.UNDERLINED)
                .clickEvent(ClickEvent.runCommand("/menu"))
                .hoverEvent(HoverEvent.showText(Component.text(en ? "Open the menu" : "Открыть меню", NamedTextColor.YELLOW)))));
        player.sendMessage(topicButtons(en, topic));
        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.5f, 1.35f);
    }

    private Component topicButtons(boolean en, String active) {
        Component row = Component.text(en ? "Topics: " : "Темы: ", NamedTextColor.GRAY);
        for (String[] entry : TOPICS) row = row.append(topicButton(en, entry, entry[0].equals(active)));
        return row;
    }

    private static Component render(boolean en, String line) {
        if (line.startsWith("/")) {
            int split = line.indexOf(" — ");
            return command(en, line.substring(0, split), line.substring(split + 3));
        }
        if (line.startsWith("!")) return Component.text(line.substring(1), NamedTextColor.GOLD);
        return Component.text(line, NamedTextColor.WHITE);
    }

    /** "/command — meaning" is a command to click, "!" marks a warning, the rest is text. */
    static List<String> lines(String topic, boolean en) {
        ServerRules rules = ServerRules.current();
        String core = ServerRules.number(rules.privatePrices()[0], en);
        String cores = ServerRules.numbers(rules.privatePrices(), en);
        String travel = ServerRules.number(rules.travelPrice(), en);
        String fuel = FuelRules.fuelHours(1) + "/" + FuelRules.fuelHours(2) + "/" + FuelRules.fuelHours(3) + "/" + FuelRules.fuelHours(4);
        long fuelMax = rules.maxStoredFuel() / 3600L;
        String pick = ServerRules.number(rules.pickaxePrices()[0], en);
        long minutes = ExpeditionRules.minutes();
        long hours = ExpeditionRules.cooldownHours();
        return switch (topic) {
            case "start" -> en ? List.of(
                "Welcome! Do these five things first. Click a command to use it.",
                "/website link <code> — 1. Connect to the website. The code is in its Account window",
                "/quests — 2. Earn your first coins",
                "/rtp — 3. Find a place to live. Stand still for 5 seconds",
                "/ps buy — 4. Protect your home: a core costs " + core + " coins",
                "/mine — 5. Get fuel for the core. Read the Mine topic first"
            ) : List.of(
                "Добро пожаловать! Начните с этих пяти шагов. На команду можно нажать.",
                "/website link <код> — 1. Привяжите персонажа к сайту. Код — в окне «Аккаунт»",
                "/quests — 2. Заработайте первые монеты",
                "/rtp — 3. Найдите место для дома. Стойте на месте 5 секунд",
                "/ps buy — 4. Защитите дом: ядро стоит " + core + " монет",
                "/mine — 5. Добудьте топливо для ядра. Сначала прочитайте тему «Шахта»");
            case "money" -> en ? List.of(
                "Coins pay for protection, pickaxes and other players' goods.",
                "/quests — tasks with rewards. Start with them",
                "/bal — coins in your pocket: for shops and the market. If a player kills you, they drop with your head",
                "/bank — coins in the bank: for minigames. Nobody can take them",
                "/services repair — repair the item in your hand. You see the price first",
                "/casino — minigames, in the casino at spawn"
            ) : List.of(
                "За монеты можно купить защиту дома, кирки и вещи других игроков.",
                "/quests — задания с наградой. Начните с них",
                "/bal — монеты в кармане: для магазинов и рынка. Если вас убьёт игрок, они выпадут с вашей головой",
                "/bank — монеты в банке: для мини-игр. Их никто не отнимет",
                "/services repair — починить предмет в руке. Сначала вы увидите цену",
                "/casino — мини-игры в казино на спавне");
            case "travel" -> en ? List.of(
                "After the command, stand still for 5 seconds.",
                "/spawn — go to spawn, once a minute",
                "/back — return from spawn to where you were",
                "/bed — go to your bed, once a minute",
                "/rtp — random place 200 to 950 blocks from the centre, once every 10 minutes",
                "/rtp far — random place 1,100 to 4,800 blocks away",
                "/home — go to your private for " + travel + " coins",
                "!Teleports do not work during a fight with a player."
            ) : List.of(
                "После команды постойте на месте 5 секунд.",
                "/spawn — на спавн, раз в минуту",
                "/back — вернуться со спавна туда, где вы были",
                "/bed — к своей кровати, раз в минуту",
                "/rtp — случайное место в 200–950 блоках от центра, раз в 10 минут",
                "/rtp far — случайное место в 1100–4800 блоках от центра",
                "/home — в свой приват за " + travel + " монет",
                "!Во время боя с игроком телепорты не работают.");
            case "privates" -> en ? List.of(
                "A Protection Core stops others from breaking your home and opening chests.",
                "/ps buy — buy a core: " + cores + " coins",
                "Place it in the middle of your base, right-click it and put in fuel from the mine.",
                "/ps — your cores and their fuel",
                "/ps border — show the edges of your zone",
                "/ps add <player> — let a friend use your private",
                "/ps claim — get a lost core back for free",
                "One crystal of level 1/2/3/4 lasts " + fuel + " h. A private stores up to " + fuelMax + " h of each level.",
                "Clanmates do not have access by default — toggle build/chests per private on the website.",
                "!Without fuel, only the 3×3 blocks around the core are protected."
            ) : List.of(
                "Ядро привата не даёт другим ломать ваш дом и открывать сундуки.",
                "/ps buy — купить ядро. Цены: " + cores + " монет",
                "Поставьте его в центре базы, нажмите на него правой кнопкой мыши и положите топливо из шахты.",
                "/ps — ваши ядра и их топливо",
                "/ps border — показать границы привата",
                "/ps add <игрок> — разрешить другу пользоваться приватом",
                "/ps claim — бесплатно вернуть потерянное ядро",
                "Один кристалл 1/2/3/4 уровня — это " + fuel + " ч. Запас — до " + fuelMax + " ч каждого уровня.",
                "По умолчанию соклановцы не имеют доступа — включите стройку/сундуки для каждого привата на сайте.",
                "!Без топлива под защитой только 3×3 блока вокруг ядра.");
            case "mine" -> en ? List.of(
                "The mine is a separate world with fuel crystals for your core.",
                "!Leave valuables at home: if you die there, you lose everything you carry.",
                "/minershop — buy a pickaxe, from " + pick + " coins. After a death in the mine, take yours back here for free",
                "/mine — enter for " + minutes + " minutes, once every " + hours + " hours",
                "/mine leave — come back early",
                "Copper gives level 1 crystals, lapis 2, redstone 3, amethyst 4. The pickaxe must be of the same level or higher."
            ) : List.of(
                "Шахта — отдельный мир с топливными кристаллами для ядра.",
                "!Оставьте ценные вещи дома: если вы там погибнете, пропадёт всё, что с собой.",
                "/minershop — купить кирку, от " + pick + " монет. Если погибли в шахте, свою можно бесплатно забрать здесь",
                "/mine — войти на " + minutes + " мин, раз в " + hours + " ч",
                "/mine leave — выйти раньше",
                "Медь даёт кристаллы 1-го уровня, лазурит — 2-го, редстоун — 3-го, аметист — 4-го. Уровень кирки должен быть не ниже.");
            case "market" -> en ? List.of(
                "Players sell things to each other here and on the website.",
                "/ah — open the market and buy",
                "/sell <price> — sell the item in your hand. The price is for one piece",
                "/mail — collect parcels and gifts",
                "Purchases arrive by themselves. Keep a free slot in your inventory."
            ) : List.of(
                "Игроки продают вещи друг другу здесь и на сайте.",
                "/ah — открыть рынок и купить",
                "/sell <цена> — продать предмет из руки. Цена — за одну штуку",
                "/mail — забрать посылки и подарки",
                "Покупки приходят сами. Оставьте в инвентаре свободное место.");
            case "spawn" -> en ? List.of(
                "At spawn nobody can fight, build or break blocks. Only the arena is for fights.",
                "If you die at spawn or in the arena, you keep your things.",
                "If you die elsewhere, a chest with your things appears there. Hurry: others can open it.",
                "A hit by a player starts combat for 30 seconds: no teleports, market or bank.",
                "!Do not leave the game during combat: your character will die."
            ) : List.of(
                "На спавне нельзя драться, строить и ломать блоки. Для боёв есть арена.",
                "Если вы погибнете на спавне или на арене, вещи останутся при вас.",
                "Если в другом месте — там появится сундук с вещами. Поспешите: его могут открыть другие.",
                "Удар игрока включает режим боя на 30 секунд: телепорты, рынок и банк не работают.",
                "!Не выходите из игры во время боя: персонаж погибнет.");
            case "raids" -> en ? List.of(
                "A raid opens chests in someone else's private for 5 minutes.",
                "/raid — buy a Breach Charge (" + ServerRules.number(rules.breachPrice(), true) + ") and Raid TNT (" + ServerRules.number(rules.tntPrice(), true) + " each)",
                "Hold the charge and right-click a block in a fuelled private. It goes off in 10 seconds.",
                "Raid TNT breaks walls, but only during a raid.",
                "Broken blocks return after the raid. Things taken from chests do not.",
                "!The owner is warned as soon as you place the charge."
            ) : List.of(
                "Рейд на 5 минут открывает сундуки в чужом привате.",
                "/raid — купить пробивной заряд (" + ServerRules.number(rules.breachPrice(), false) + ") и рейдовый динамит (" + ServerRules.number(rules.tntPrice(), false) + " за штуку)",
                "Возьмите заряд в руку и нажмите правой кнопкой мыши на блок в привате с топливом. Он сработает через 10 секунд.",
                "Рейдовый динамит ломает стены, но только во время рейда.",
                "После рейда разрушенные блоки вернутся на место, а вещи из сундуков — нет.",
                "!Владелец получит предупреждение сразу, как только вы установите заряд.");
            case "clans" -> en ? List.of(
                "A clan has levels 1–5, weekly quests, a tag, a home, a treasury and synced chat.",
                "/clan create <tag> <name> — create a clan",
                "/clan invite <player> — invite a friend",
                "/clan join <tag> — accept an invitation",
                "/clan home — go to the clan home",
                "/clan bank — see the shared money",
                "/cc <message> — clan chat (synced with website & Discord)",
                "/clan help — all clan commands",
                "Wars require mutual acceptance. Friendly fire is off by default (toggle on the website).",
                "!Clanmates cannot access your privates by default — allow it per private on the website."
            ) : List.of(
                "У клана есть уровни 1–5, еженедельные квесты, тег, дом, казна и общий чат.",
                "/clan create <тег> <название> — создать клан (латинскими буквами)",
                "/clan invite <игрок> — пригласить друга",
                "/clan join <тег> — принять приглашение",
                "/clan home — в дом клана",
                "/clan bank — посмотреть казну",
                "/cc <сообщение> — чат клана (связь с сайтом и Discord)",
                "/clan help — все команды клана",
                "Войны начинаются только по обоюдному согласию. Урон по своим выключен по умолчанию (настраивается на сайте).",
                "!По умолчанию соклановцы не имеют доступа к вашим приватам — включите его для каждого привата на сайте.");
            case "chat" -> en ? List.of(
                "The public chat is shared with the website, Discord and Telegram.",
                "/tell <player> <message> — write to one player, also on the website",
                "/r <message> — answer the last private message",
                "Write no more than one message every 2 seconds, or you may be muted for a while."
            ) : List.of(
                "Общий чат един для игры, сайта, Discord и Telegram.",
                "/tell <игрок> <сообщение> — написать одному игроку, в том числе на сайт",
                "/r <сообщение> — ответить на последнее личное сообщение",
                "Пишите не чаще одного раза в 2 секунды, иначе чат могут временно отключить.");
            default -> en ? List.of(
                "Set up the game for yourself or ask for help.",
                "/lang — change the language",
                "/sb — hide or show the panel on the right",
                "/actionbar — hide or show the hints above the hotbar",
                "/website email — see which email you are connected to",
                "/report bug <text> — tell the staff about a bug",
                "/report player <name> <text> — complain about a player"
            ) : List.of(
                "Настройте игру под себя или попросите помощи.",
                "/lang — сменить язык",
                "/sb — скрыть или показать панель справа",
                "/actionbar — скрыть или показать подсказки над панелью быстрого доступа",
                "/website email — узнать, к какой почте вы привязаны",
                "/report bug <текст> — сообщить администрации об ошибке",
                "/report player <игрок> <текст> — пожаловаться на игрока");
        };
    }
}
