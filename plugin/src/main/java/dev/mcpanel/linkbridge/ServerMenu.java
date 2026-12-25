package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import org.bukkit.Material;
import org.bukkit.Sound;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

/** /menu: one window with every server feature. Each item runs the command a player would type. */
final class ServerMenu {

    /** RUN closes the window and runs the command; FILL offers it in chat, because it needs more words. */
    enum Action { RUN, FILL }

    record Entry(Material icon, Action action, String command, String ru, String en, List<String> ruLore, List<String> enLore) {}

    static final int SIZE = 54;
    /** The first slot of each row names the row. */
    static final Map<Integer, String[]> ROWS = Map.of(
        0, new String[] {"Телепорты", "Teleports"},
        9, new String[] {"Дом и шахта", "Home and mine"},
        18, new String[] {"Монеты и торговля", "Coins and trade"},
        27, new String[] {"Клан и общение", "Clan and chat"},
        36, new String[] {"Развлечения", "Fun"},
        45, new String[] {"Помощь и настройки", "Help and settings"});

    private final LinkBridgePlugin plugin;

    ServerMenu(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }

    /** Built for every opening, so prices are always the current ones. */
    static Map<Integer, Entry> entries() {
        ServerRules rules = ServerRules.current();
        Map<Integer, Entry> menu = new LinkedHashMap<>();
        // Teleports
        menu.put(2, run(Material.COMPASS, "spawn", "Спавн", "Spawn",
            List.of("Перенестись на спавн.", "Стойте на месте 5 секунд."),
            List.of("Go to spawn.", "Stand still for 5 seconds.")));
        menu.put(3, run(Material.ARROW, "back", "Вернуться", "Go back",
            List.of("Вернуться туда, где вы были", "до команды /spawn.", "Работает, пока вы на спавне."),
            List.of("Return to where you were", "before /spawn.", "Works while you are at spawn.")));
        menu.put(4, run(Material.RED_BED, "bed", "Кровать", "Bed",
            List.of("Перенестись к своей кровати", "или якорю возрождения."),
            List.of("Go to your bed", "or respawn anchor.")));
        menu.put(5, run(Material.ENDER_PEARL, "rtp", "Случайное место", "Random place",
            List.of("200–950 блоков от центра мира.", "Раз в 10 минут."),
            List.of("200 to 950 blocks from the centre.", "Once every 10 minutes.")));
        menu.put(6, run(Material.ENDER_EYE, "rtp far", "Случайное место вдали", "Far random place",
            List.of("1100–4800 блоков от центра мира.", "Там меньше игроков. Раз в 10 минут."),
            List.of("1,100 to 4,800 blocks from the centre.", "Fewer people live there. Once every 10 minutes.")));
        // Home and mine
        menu.put(11, run(Material.LODESTONE, "ps", "Мои приваты", "My privates",
            List.of("Купить ядро, посмотреть топливо,", "вернуться домой.", "Первое ядро: " + ServerRules.number(rules.privatePrices()[0], false) + " монет."),
            List.of("Buy a core, check fuel,", "go home.", "First core: " + ServerRules.number(rules.privatePrices()[0], true) + " coins.")));
        menu.put(12, run(Material.OAK_DOOR, "home", "Домой", "Go home",
            List.of("Перенестись к первому ядру.", "Цена: " + ServerRules.number(rules.travelPrice(), false) + " монет. В ядре нужно топливо."),
            List.of("Go to your first core.", "Price: " + ServerRules.number(rules.travelPrice(), true) + " coins. The core needs fuel.")));
        menu.put(13, run(Material.GLOWSTONE_DUST, "ps border", "Границы привата", "Private border",
            List.of("Показать, где проходит граница."),
            List.of("Show where your zone ends.")));
        menu.put(14, run(Material.AMETHYST_CLUSTER, "mine", "Шахта", "Mine",
            List.of("Топливо для приватов.", "Вылазка на " + ExpeditionRules.minutes() + " мин, раз в " + ExpeditionRules.cooldownHours() + " ч.", "§cПри смерти там пропадают все вещи!"),
            List.of("Fuel for privates.", ExpeditionRules.minutes() + " minutes, every " + ExpeditionRules.cooldownHours() + " hours.", "§cIf you die there, you lose everything!")));
        menu.put(15, run(Material.DIAMOND_PICKAXE, "minershop", "Магазин кирок", "Pickaxe shop",
            List.of("Кирки для шахты.", "От " + ServerRules.number(rules.pickaxePrices()[0], false) + " монет."),
            List.of("Pickaxes for the mine.", "From " + ServerRules.number(rules.pickaxePrices()[0], true) + " coins.")));
        menu.put(16, run(Material.TNT, "raid", "Рейды", "Raids",
            List.of("Пробивной заряд и динамит,", "чтобы напасть на чужой приват."),
            List.of("Breach Charge and TNT", "to attack another private.")));
        // Coins and trade
        menu.put(20, run(Material.WRITABLE_BOOK, "quests", "Квесты", "Quests",
            List.of("Задания, за которые дают монеты.", "Начните с них!"),
            List.of("Tasks that pay coins.", "Start here!")));
        menu.put(21, run(Material.EMERALD, "ah", "Рынок", "Market",
            List.of("Купить вещи у других игроков."),
            List.of("Buy things from other players.")));
        menu.put(22, fill(Material.GOLD_NUGGET, "sell", "Продать предмет", "Sell an item",
            List.of("Возьмите предмет в руку", "и укажите цену за одну штуку."),
            List.of("Hold the item", "and type the price for one piece.")));
        menu.put(23, run(Material.GOLD_INGOT, "bank", "Банк", "Bank",
            List.of("Перевести монеты между", "карманом и банком."),
            List.of("Move coins between", "your pocket and the bank.")));
        menu.put(24, run(Material.CHEST_MINECART, "mail", "Почта", "Mail",
            List.of("Забрать посылки и подарки."),
            List.of("Collect parcels and gifts.")));
        menu.put(25, run(Material.ANVIL, "services repair", "Починка", "Repair",
            List.of("Возьмите предмет в руку.", "Сначала вы увидите цену."),
            List.of("Hold the item.", "You will see the price first.")));
        // Clan and chat
        menu.put(29, run(Material.WHITE_BANNER, "clan info", "Мой клан", "My clan",
            List.of("Участники, казна, союзники и враги."),
            List.of("Members, treasury, allies and enemies.")));
        menu.put(30, run(Material.CAMPFIRE, "clan home", "Дом клана", "Clan home",
            List.of("Перенестись в дом клана."),
            List.of("Go to the clan home.")));
        menu.put(31, run(Material.BOOK, "clan help", "Команды клана", "Clan commands",
            List.of("Как создать клан, вступить", "и пригласить друзей."),
            List.of("How to create or join a clan", "and invite friends.")));
        menu.put(32, fill(Material.PAPER, "tell", "Личное сообщение", "Private message",
            List.of("Напишите имя игрока и текст."),
            List.of("Type a player's name and a message.")));
        // Fun
        menu.put(38, run(Material.NAUTILUS_SHELL, "casino", "Казино", "Casino",
            List.of("«Сундук удачи» и «Сапёр».", "Работает в казино на спавне."),
            List.of("Lucky Chest and Minesweeper.", "Works in the casino at spawn.")));
        // Help and settings
        menu.put(47, run(Material.KNOWLEDGE_BOOK, "help", "Гайд", "Guide",
            List.of("Простое описание всех функций."),
            List.of("Every feature in simple words.")));
        menu.put(48, fill(Material.NAME_TAG, "website link", "Привязка к сайту", "Connect to the website",
            List.of("Создайте код на сайте", "в окне «Аккаунт» и введите его."),
            List.of("Create a code in the Account window", "on the website and type it.")));
        menu.put(49, run(Material.GLOBE_BANNER_PATTERN, "lang", "Язык", "Language",
            List.of("Русский или английский."),
            List.of("Russian or English.")));
        menu.put(50, run(Material.OAK_SIGN, "sb", "Панель справа", "Side panel",
            List.of("Скрыть или показать."),
            List.of("Hide or show it.")));
        menu.put(51, fill(Material.BELL, "report bug", "Сообщить об ошибке", "Report a bug",
            List.of("Опишите, что случилось.", "Ответ придёт в игру и на сайт."),
            List.of("Describe what happened.", "The answer comes here and to the website.")));
        menu.put(53, run(Material.BARRIER, "", "Закрыть", "Close", List.of(), List.of()));
        return menu;
    }

    private static Entry run(Material icon, String command, String ru, String en, List<String> ruLore, List<String> enLore) {
        return new Entry(icon, Action.RUN, command, ru, en, ruLore, enLore);
    }

    private static Entry fill(Material icon, String command, String ru, String en, List<String> ruLore, List<String> enLore) {
        return new Entry(icon, Action.FILL, command, ru, en, ruLore, enLore);
    }

    void open(Player player) {
        boolean en = plugin.languages.isEnglish(player);
        ServerMenuHolder holder = new ServerMenuHolder();
        Inventory inventory = plugin.getServer().createInventory(holder, SIZE,
            Component.text(en ? "§8Oasis Aero: all features" : "§8Oasis Aero: все функции"));
        holder.setInventory(inventory);
        ItemStack pane = item(Material.GRAY_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int slot = 0; slot < SIZE; slot++) inventory.setItem(slot, pane);
        ROWS.forEach((slot, name) -> inventory.setItem(slot, item(Material.LIGHT_BLUE_STAINED_GLASS_PANE,
            "§b§l" + (en ? name[1] : name[0]), List.of())));
        entries().forEach((slot, entry) -> {
            List<String> lore = new ArrayList<>();
            for (String line : en ? entry.enLore() : entry.ruLore()) lore.add("§7" + line);
            if (!entry.command().isEmpty()) {
                lore.add("");
                lore.add("§8/" + entry.command());
            }
            inventory.setItem(slot, item(entry.icon(), "§e§l" + (en ? entry.en() : entry.ru()), lore));
        });
        player.openInventory(inventory);
        player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.6f, 1.2f);
    }

    void handleClick(Player player, int slot) {
        Entry entry = entries().get(slot);
        if (entry == null) return;
        player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.6f, 1.0f);
        // A window must not be closed or opened inside its own click event.
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            if (!player.isOnline()) return;
            player.closeInventory();
            if (entry.command().isEmpty()) return;
            if (entry.action() == Action.RUN) {
                // The same door as typing it: fight mode and other guards see this event.
                var typed = new org.bukkit.event.player.PlayerCommandPreprocessEvent(player, "/" + entry.command());
                plugin.getServer().getPluginManager().callEvent(typed);
                if (!typed.isCancelled()) player.performCommand(typed.getMessage().substring(1));
                return;
            }
            boolean en = plugin.languages.isEnglish(player);
            String command = "/" + entry.command() + " ";
            player.sendMessage(Component.text(en ? "§b[Menu] §f" + entry.en() + ": " : "§b[Меню] §f" + entry.ru() + ": ")
                .append(Component.text("§e§n" + (en ? "click here" : "нажмите сюда"))
                    .clickEvent(ClickEvent.suggestCommand(command))
                    .hoverEvent(HoverEvent.showText(Component.text(command))))
                .append(Component.text(en ? " §7and finish the command in chat: §f" + hint(entry.command(), true)
                    : " §7и допишите команду в чате: §f" + hint(entry.command(), false))));
        });
    }

    static String hint(String command, boolean en) {
        return "/" + command + switch (command) {
            case "sell" -> en ? " <price>" : " <цена>";
            case "tell" -> en ? " <player> <message>" : " <игрок> <сообщение>";
            case "website link" -> en ? " <code>" : " <код>";
            default -> en ? " <text>" : " <текст>";
        };
    }

    private static ItemStack item(Material material, String name, List<String> lore) {
        ItemStack stack = new ItemStack(material);
        ItemMeta meta = stack.getItemMeta();
        if (meta != null) {
            meta.displayName(Component.text(name));
            meta.lore(lore.stream().map(line -> (Component) Component.text(line)).toList());
            meta.addItemFlags(ItemFlag.values());
            stack.setItemMeta(meta);
        }
        return stack;
    }
}
