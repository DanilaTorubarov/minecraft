package dev.mcpanel.linkbridge;

import java.util.List;

final class QuestRules {
    record StarterQuest(int stage, String kind, String title, String desc, String titleRu, String descRu, String iconName) {
        String title(boolean en) { return en ? title : titleRu; }
        String desc(boolean en) { return (en ? desc : descRu).replace("{n}", Integer.toString(target())); }
        int target() { return (int) ServerRules.current().starterQuests().get(kind)[0]; }
        long reward() { return ServerRules.current().starterQuests().get(kind)[1]; }
    }
    static final List<String> CHAPTER_TITLES = List.of(
        "I · First Shelter",
        "II · Camp & Iron",
        "III · Deep Mines & Ores",
        "IV · Homestead & Craft",
        "V · Ranch & Fishing",
        "VI · Diamonds, Nether & Mastery"
    );
    static final List<String> CHAPTER_TITLES_RU = List.of(
        "I · Первый приют",
        "II · Лагерь и железо",
        "III · Глубины и руды",
        "IV · Усадьба и ремесло",
        "V · Ферма и рыбалка",
        "VI · Алмазы, Незер и мастерство"
    );
    static String chapterTitle(int chapterIdx, boolean en) {
        List<String> list = en ? CHAPTER_TITLES : CHAPTER_TITLES_RU;
        return list.get(Math.max(0, Math.min(list.size() - 1, chapterIdx)));
    }
    static final List<StarterQuest> STARTER_QUESTS = List.of(
        new StarterQuest(1,  "starter_wood",    "Wood Gathering",    "Chop {n} natural wood logs",                "Заготовка древесины",  "Срубите {n} природных брёвен", "OAK_LOG"),
        new StarterQuest(2,  "starter_05",      "Stone Mason",       "Mine {n} stone or deepslate blocks",        "Каменотёс",            "Добудьте {n} камня или глубинного сланца", "COBBLESTONE"),
        new StarterQuest(3,  "starter_07",      "Storage Master",    "Craft {n} wooden chests",                    "Мастер хранения",      "Скрафтите {n} деревянных сундука", "CHEST"),
        new StarterQuest(4,  "starter_08",      "Warm Hearth",       "Craft {n} furnaces or blast furnaces",       "Тёплый очаг",          "Скрафтите {n} печи или плавильни", "FURNACE"),
        new StarterQuest(5,  "starter_09",      "Coal Seeker",       "Mine {n} natural coal ore",                 "Угольная жила",        "Добудьте {n} природной угольной руды", "COAL_ORE"),
        new StarterQuest(6,  "starter_06",      "Light the Dark",    "Craft {n} torches",                         "Прочь, темнота!",      "Скрафтите {n} факелов", "TORCH"),
        new StarterQuest(7,  "starter_bed",     "A Safe Night",      "Place or sleep in a bed",                  "Спокойная ночь",       "Поставьте кровать или поспите в ней", "RED_BED"),
        new StarterQuest(8,  "starter_private", "Claim Territory",   "Place a private core (/ps buy)",           "Своя территория",      "Поставьте Ядро привата (/ps buy)", "LODESTONE"),
        new StarterQuest(9,  "starter_13",      "Copper Prospector", "Mine {n} natural copper ore",               "Разведчик меди",       "Добудьте {n} природной медной руды", "COPPER_ORE"),
        new StarterQuest(10, "starter_iron",    "The Iron Forge",    "Mine {n} iron ore & smelt {n} ingots",       "Железная кузница",     "Добудьте {n} железной руды и выплавьте {n} слитков", "BLAST_FURNACE"),
        new StarterQuest(11, "starter_14",      "Shield Wall",       "Craft a combat shield",                    "Стена щитов",          "Скрафтите боевой щит", "SHIELD"),
        new StarterQuest(12, "starter_15",      "Iron Armorer",      "Craft {n} iron armor pieces",                "Железный бронник",     "Скрафтите {n} части железной брони", "IRON_CHESTPLATE"),
        new StarterQuest(13, "starter_25",      "Redstone Spark",    "Mine {n} natural redstone ore",             "Искра редстоуна",      "Добудьте {n} природной редстоуновой руды", "REDSTONE_ORE"),
        new StarterQuest(14, "starter_26",      "Lapis Scholar",     "Mine {n} natural lapis lazuli ore",          "Знаток лазурита",      "Добудьте {n} природной лазуритовой руды", "LAPIS_ORE"),
        new StarterQuest(15, "starter_27",      "Gold Rush",         "Mine {n} natural gold ore",                 "Золотая лихорадка",    "Добудьте {n} природной золотой руды", "GOLD_ORE"),
        new StarterQuest(16, "starter_28",      "Goldsmith",         "Smelt {n} gold ingots",                     "Золотых дел мастер",   "Выплавьте {n} золотых слитков", "GOLD_INGOT"),
        new StarterQuest(17, "starter_29",      "Diamond Hunter",    "Mine {n} natural diamond ore",               "Охотник за алмазами",  "Добудьте {n} природной алмазной руды", "DIAMOND_ORE"),
        new StarterQuest(18, "starter_36",      "Grand Miner",       "Mine {n} natural ores of any kind",         "Великий шахтёр",       "Добудьте {n} природные руды любого типа", "EMERALD_ORE"),
        new StarterQuest(19, "starter_23",      "Fletcher",          "Craft {n} arrows",                          "Лучник",               "Скрафтите {n} стрел", "ARROW"),
        new StarterQuest(20, "starter_18",      "Night Watch",       "Slay {n} natural hostile mobs",              "Ночной дозор",         "Убейте {n} природных враждебных мобов", "IRON_SWORD"),
        new StarterQuest(21, "starter_17",      "Chef's Grill",      "Cook {n} meats or fish in a furnace",       "Шеф-повар",            "Приготовьте {n} порций мяса или рыбы в печи", "COOKED_BEEF"),
        new StarterQuest(22, "starter_11",      "Glassmaker",        "Smelt {n} sand into glass",                 "Стеклодув",            "Переплавьте {n} песка в стекло", "GLASS"),
        new StarterQuest(23, "starter_19",      "Timber Baron",      "Chop {n} natural wood logs",                "Лесной магнат",        "Срубите {n} природных бревна", "SPRUCE_LOG"),
        new StarterQuest(24, "starter_12",      "First Harvest",     "Harvest {n} mature crops",                  "Первый урожай",        "Соберите {n} спелых культур с грядок", "WHEAT"),
        new StarterQuest(25, "starter_10",      "Baker's Dozen",     "Bake {n} loaves of bread",                   "Пекарь",               "Испеките {n} буханок хлеба", "BREAD"),
        new StarterQuest(26, "starter_20",      "Wool Gatherer",     "Shear {n} sheep for wool",                   "Стригаль",             "Постригите {n} овец ножницами", "WHITE_WOOL"),
        new StarterQuest(27, "starter_21",      "Animal Breeder",    "Breed {n} farm animals",                     "Животновод",           "Разведите {n} фермерских животных", "WHEAT_SEEDS"),
        new StarterQuest(28, "starter_22",      "Bountiful Fields",  "Harvest {n} mature crops",                  "Богатые поля",         "Соберите {n} спелые культуры", "HAY_BLOCK"),
        new StarterQuest(29, "starter_24",      "Loyal Companion",   "Tame {n} wolf, cat, parrot, or horse",       "Верный спутник",       "Приручите волка, кота, попугая или лошадь", "BONE"),
        new StarterQuest(30, "starter_16",      "Angler's Debut",    "Catch {n} fish with a rod",                  "Дебют рыбака",         "Поймайте {n} рыб на удочку", "FISHING_ROD"),
        new StarterQuest(31, "starter_30",      "Diamond Toolsmith", "Craft {n} diamond tool or weapon",           "Алмазный кузнец",      "Скрафтите {n} алмазный инструмент или оружие", "DIAMOND_PICKAXE"),
        new StarterQuest(32, "starter_32",      "Obsidian Breaker",  "Mine {n} natural obsidian blocks",           "Разрушитель обсидиана", "Добудьте {n} блоков природного обсидиана", "OBSIDIAN"),
        new StarterQuest(33, "starter_31",      "Arcane Table",      "Enchant {n} items at an enchanting table",   "Чародей",              "Зачаруйте {n} предмета на столе зачарования", "ENCHANTING_TABLE"),
        new StarterQuest(34, "starter_33",      "Quartz Miner",      "Mine {n} nether quartz ore",                "Кварцевый старатель",  "Добудьте {n} незер-кварцевой руды", "NETHER_QUARTZ_ORE"),
        new StarterQuest(35, "starter_34",      "Deep Stalker",      "Slay {n} natural hostile mobs",             "Охотник глубин",       "Убейте {n} природных враждебных мобов", "NETHERITE_SWORD"),
        new StarterQuest(36, "starter_35",      "Master Angler",     "Catch {n} fish with a rod",                 "Мастер рыбалки",       "Поймайте {n} рыб на удочку", "HEART_OF_THE_SEA")
    );
    static StarterQuest starterByStage(int stage){return (stage>=1&&stage<=STARTER_QUESTS.size())?STARTER_QUESTS.get(stage-1):null;}
    static StarterQuest starterByKind(String kind){for(var q:STARTER_QUESTS)if(q.kind().equals(kind))return q;return null;}
    /**
     * Something made, placed or tamed before its quest came up still counts. The total never goes
     * down and contains everything already reported, so only what is missing is added.
     */
    static int missingProgress(int target,long total,long counted){return (int)Math.max(0,Math.min(target,total)-Math.max(0,counted));}
    static boolean isDailyKind(String kind){return List.of("hunting","fishing","farming","mining","lumberjack","smelting","ranching").contains(kind);}
    static boolean fish(String type){return List.of("COD","SALMON","TROPICAL_FISH","PUFFERFISH").contains(type);}
    static boolean harvest(String type,int age,int max){return max>0&&age==max&&List.of("WHEAT","CARROTS","POTATOES","BEETROOTS").contains(type);}
    static boolean harvestFruit(String type){return "MELON".equals(type)||"PUMPKIN".equals(type);}
    static boolean stoneBlock(String type){return List.of("STONE","COBBLESTONE","DEEPSLATE","COBBLED_DEEPSLATE","ANDESITE","DIORITE","GRANITE","TUFF").contains(type);}
    static boolean cookedFood(String type){return List.of("COOKED_BEEF","COOKED_PORKCHOP","COOKED_CHICKEN","COOKED_MUTTON","COOKED_RABBIT","COOKED_COD","COOKED_SALMON","BAKED_POTATO").contains(type);}
    static boolean smeltable(String type){return cookedFood(type)||List.of("IRON_INGOT","GOLD_INGOT","COPPER_INGOT","NETHERITE_SCRAP","GLASS","SMOOTH_STONE","STONE","BRICK","NETHER_BRICK","CHARCOAL","TERRACOTTA").contains(type);}
    static boolean ironArmor(String type){return List.of("IRON_HELMET","IRON_CHESTPLATE","IRON_LEGGINGS","IRON_BOOTS").contains(type);}
    static boolean diamondTool(String type){return List.of("DIAMOND_PICKAXE","DIAMOND_AXE","DIAMOND_SHOVEL","DIAMOND_HOE","DIAMOND_SWORD").contains(type);}
    static boolean isArtificialSpawnReason(String reason) {
        if (reason == null) return false;
        return switch (reason) {
            case "SPAWNER", "SPAWNER_EGG", "TRIAL_SPAWNER", "DISPENSE_EGG",
                 "COMMAND", "CUSTOM", "BUILD_IRONGOLEM", "BUILD_SNOWMAN",
                 "BUILD_WITHER", "CURED", "BREEDING" -> true;
            default -> false;
        };
    }
    static int computeCraftedAmount(boolean isShiftClick, String clickType, String actionName,
                                    int perCraft, int maxStackSize,
                                    boolean cursorEmpty, boolean cursorMatchesResult, int cursorAmount,
                                    boolean hotbarTargetEmpty, int maxCrafts, int storageFreeSpace) {
        if (perCraft <= 0 || maxStackSize <= 0) return 0;
        if ("NOTHING".equals(actionName) || "MIDDLE".equals(clickType) || "CREATIVE".equals(clickType)) return 0;
        if (isShiftClick) {
            if (maxCrafts <= 0 || storageFreeSpace < perCraft) return 0;
            int craftsThatFit = storageFreeSpace / perCraft;
            return Math.min(maxCrafts, craftsThatFit) * perCraft;
        }
        if ("NUMBER_KEY".equals(clickType)) {
            return hotbarTargetEmpty ? perCraft : 0;
        }
        if ("DROP".equals(clickType) || "CONTROL_DROP".equals(clickType)) {
            return cursorEmpty ? perCraft : 0;
        }
        if (cursorEmpty) return perCraft;
        if (cursorMatchesResult && cursorAmount + perCraft <= maxStackSize) return perCraft;
        return 0;
    }
}
