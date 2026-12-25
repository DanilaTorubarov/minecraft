// Generated from official Mojang Minecraft 26.3 files via minecraft-assets.
// Re-run via: node scripts/gen-minecraft-progress.mjs
import type { Locale } from './types.ts'

export type AdvancementTab = 'story' | 'nether' | 'end' | 'adventure' | 'husbandry'

export interface AdvancementInfo {
  id: string
  parent: string | null
  tab: AdvancementTab
  frame: 'task' | 'goal' | 'challenge'
  hidden: boolean
  steps: number
  title: Record<Locale, string>
  desc: Record<Locale, string>
}

export const MINECRAFT_STAT_NAMES: Record<Locale, Record<string, string>> = {
  "en": {
    "animals_bred": "Animals Bred",
    "aviate_one_cm": "Distance by Elytra",
    "bell_ring": "Bells Rung",
    "boat_one_cm": "Distance by Boat",
    "clean_armor": "Armor Pieces Cleaned",
    "clean_banner": "Banners Cleaned",
    "clean_shulker_box": "Shulker Boxes Cleaned",
    "climb_one_cm": "Distance Climbed",
    "crouch_one_cm": "Distance Crouched",
    "damage_absorbed": "Damage Absorbed",
    "damage_blocked_by_shield": "Damage Blocked by Shield",
    "damage_dealt": "Damage Dealt",
    "damage_dealt_absorbed": "Damage Dealt (Absorbed)",
    "damage_dealt_resisted": "Damage Dealt (Resisted)",
    "damage_resisted": "Damage Resisted",
    "damage_taken": "Damage Taken",
    "deaths": "Number of Deaths",
    "drop": "Items Dropped",
    "eat_cake_slice": "Cake Slices Eaten",
    "enchant_item": "Items Enchanted",
    "fall_one_cm": "Distance Fallen",
    "fill_cauldron": "Cauldrons Filled",
    "fish_caught": "Fish Caught",
    "fly_one_cm": "Distance Flown",
    "happy_ghast_one_cm": "Distance by Happy Ghast",
    "horse_one_cm": "Distance by Horse",
    "inspect_dispenser": "Dispensers Searched",
    "inspect_dropper": "Droppers Searched",
    "inspect_hopper": "Hoppers Searched",
    "interact_with_anvil": "Interactions with Anvil",
    "interact_with_beacon": "Interactions with Beacon",
    "interact_with_blast_furnace": "Interactions with Blast Furnace",
    "interact_with_brewingstand": "Interactions with Brewing Stand",
    "interact_with_campfire": "Interactions with Campfire",
    "interact_with_cartography_table": "Interactions with Cartography Table",
    "interact_with_crafting_table": "Interactions with Crafting Table",
    "interact_with_furnace": "Interactions with Furnace",
    "interact_with_grindstone": "Interactions with Grindstone",
    "interact_with_lectern": "Interactions with Lectern",
    "interact_with_loom": "Interactions with Loom",
    "interact_with_smithing_table": "Interactions with Smithing Table",
    "interact_with_smoker": "Interactions with Smoker",
    "interact_with_stonecutter": "Interactions with Stonecutter",
    "jump": "Jumps",
    "leave_game": "Games Quit",
    "minecart_one_cm": "Distance by Minecart",
    "mob_kills": "Mob Kills",
    "nautilus_one_cm": "Distance by Nautilus",
    "open_barrel": "Barrels Opened",
    "open_chest": "Chests Opened",
    "open_enderchest": "Ender Chests Opened",
    "open_shulker_box": "Shulker Boxes Opened",
    "pig_one_cm": "Distance by Pig",
    "play_noteblock": "Note Blocks Played",
    "play_record": "Music Discs Played",
    "play_time": "Time Played",
    "player_kills": "Player Kills",
    "pot_flower": "Plants Potted",
    "raid_trigger": "Raids Triggered",
    "raid_win": "Raids Won",
    "sleep_in_bed": "Times Slept in a Bed",
    "sleep_in_straw_bed": "Times Slept in a Straw Bed",
    "sneak_time": "Sneak Time",
    "sprint_one_cm": "Distance Sprinted",
    "strider_one_cm": "Distance by Strider",
    "swim_one_cm": "Distance Swum",
    "talked_to_villager": "Talked to Villagers",
    "target_hit": "Targets Hit",
    "time_since_death": "Time Since Last Death",
    "time_since_rest": "Time Since Last Rest",
    "total_world_time": "Time with World Open",
    "traded_with_villager": "Traded with Villagers",
    "trigger_trapped_chest": "Trapped Chests Triggered",
    "tune_noteblock": "Note Blocks Tuned",
    "use_cauldron": "Water Taken from Cauldron",
    "walk_on_water_one_cm": "Distance Walked on Water",
    "walk_one_cm": "Distance Walked",
    "walk_under_water_one_cm": "Distance Walked under Water"
  },
  "ru": {
    "animals_bred": "Выведено животных",
    "aviate_one_cm": "Преодолено на элитрах",
    "bell_ring": "Ударов в колокол",
    "boat_one_cm": "Преодолено на лодке",
    "clean_armor": "Очищено брони",
    "clean_banner": "Очищено флагов",
    "clean_shulker_box": "Очищено шалкеровых ящиков",
    "climb_one_cm": "Преодолено взбираясь",
    "crouch_one_cm": "Преодолено крадучись",
    "damage_absorbed": "Поглощено урона",
    "damage_blocked_by_shield": "Отражено урона щитом",
    "damage_dealt": "Нанесено урона",
    "damage_dealt_absorbed": "Нанесено урона (поглощённого)",
    "damage_dealt_resisted": "Нанесено урона (отражённого)",
    "damage_resisted": "Отражено урона",
    "damage_taken": "Получено урона",
    "deaths": "Число смертей",
    "drop": "Выброшено предметов",
    "eat_cake_slice": "Съедено кусков торта",
    "enchant_item": "Зачаровано предметов",
    "fall_one_cm": "Преодолено в падении",
    "fill_cauldron": "Наполнено котлов",
    "fish_caught": "Поймано рыбы",
    "fly_one_cm": "Преодолено в полёте",
    "happy_ghast_one_cm": "Преодолено на счастливом гасте",
    "horse_one_cm": "Преодолено на лошади",
    "inspect_dispenser": "Раздатчиков осмотрено",
    "inspect_dropper": "Выбрасывателей осмотрено",
    "inspect_hopper": "Воронок осмотрено",
    "interact_with_anvil": "Взаимодействий с наковальней",
    "interact_with_beacon": "Взаимодействий с маяком",
    "interact_with_blast_furnace": "Взаимодействий с плавильной печью",
    "interact_with_brewingstand": "Взаимодействий с зельеваркой",
    "interact_with_campfire": "Взаимодействий с костром",
    "interact_with_cartography_table": "Взаимодействий со столом картографа",
    "interact_with_crafting_table": "Взаимодействий с верстаком",
    "interact_with_furnace": "Взаимодействий с печью",
    "interact_with_grindstone": "Взаимодействий с точилом",
    "interact_with_lectern": "Взаимодействий с кафедрой",
    "interact_with_loom": "Взаимодействий с ткацким станком",
    "interact_with_smithing_table": "Взаимодействий со столом кузнеца",
    "interact_with_smoker": "Взаимодействий с коптильней",
    "interact_with_stonecutter": "Взаимодействий с камнерезом",
    "jump": "Прыжков",
    "leave_game": "Выходов из игры",
    "minecart_one_cm": "Преодолено в вагонетке",
    "mob_kills": "Убито мобов",
    "nautilus_one_cm": "Преодолено на наутилусе",
    "open_barrel": "Открыто бочек",
    "open_chest": "Открыто сундуков",
    "open_enderchest": "Открыто эндер-сундуков",
    "open_shulker_box": "Открыто шалкеровых ящиков",
    "pig_one_cm": "Преодолено на свинье",
    "play_noteblock": "Воспроизведено нотных блоков",
    "play_record": "Прослушано пластинок",
    "play_time": "Проведено в игре",
    "player_kills": "Убито игроков",
    "pot_flower": "Высажено растений в горшки",
    "raid_trigger": "Инициировано рейдов",
    "raid_win": "Рейдов отражено",
    "sleep_in_bed": "Выспался в кровати",
    "sleep_in_straw_bed": "Выспался в соломенной кровати",
    "sneak_time": "Крался",
    "sprint_one_cm": "Преодолено бегом",
    "strider_one_cm": "Преодолено на лавомерке",
    "swim_one_cm": "Преодолено вплавь",
    "talked_to_villager": "Разговоров с крестьянами",
    "target_hit": "Попаданий в мишени",
    "time_since_death": "Время после последней смерти",
    "time_since_rest": "Время бодрствования",
    "total_world_time": "Общее время игры в мире",
    "traded_with_villager": "Сделок с крестьянами",
    "trigger_trapped_chest": "Активировано сундуков-ловушек",
    "tune_noteblock": "Настроено нотных блоков",
    "use_cauldron": "Взято воды из котла",
    "walk_on_water_one_cm": "Преодолено пешком по воде",
    "walk_one_cm": "Преодолено пешком",
    "walk_under_water_one_cm": "Преодолено пешком под водой"
  }
}

export const MINECRAFT_MOB_NAMES: Record<Locale, Record<string, string>> = {
  "en": {
    "acacia_boat": "Acacia Boat",
    "acacia_chest_boat": "Acacia Boat with Chest",
    "allay": "Allay",
    "area_effect_cloud": "Area Effect Cloud",
    "armadillo": "Armadillo",
    "armor_stand": "Armor Stand",
    "arrow": "Arrow",
    "axolotl": "Axolotl",
    "bamboo_chest_raft": "Bamboo Raft with Chest",
    "bamboo_raft": "Bamboo Raft",
    "bat": "Bat",
    "bee": "Bee",
    "birch_boat": "Birch Boat",
    "birch_chest_boat": "Birch Boat with Chest",
    "blaze": "Blaze",
    "block_display": "Block Display",
    "boat": "Boat",
    "bogged": "Bogged",
    "breeze": "Breeze",
    "breeze_wind_charge": "Wind Charge",
    "camel": "Camel",
    "camel_husk": "Camel Husk",
    "cat": "Cat",
    "cave_spider": "Cave Spider",
    "cherry_boat": "Cherry Boat",
    "cherry_chest_boat": "Cherry Boat with Chest",
    "chest_boat": "Boat with Chest",
    "chest_minecart": "Minecart with Chest",
    "chicken": "Chicken",
    "cod": "Cod",
    "command_block_minecart": "Minecart with Command Block",
    "copper_golem": "Copper Golem",
    "cow": "Cow",
    "creaking": "Creaking",
    "creaking_transient": "Creaking",
    "creeper": "Creeper",
    "cushion": "Cushion",
    "dark_oak_boat": "Dark Oak Boat",
    "dark_oak_chest_boat": "Dark Oak Boat with Chest",
    "dolphin": "Dolphin",
    "donkey": "Donkey",
    "dragon_fireball": "Dragon Fireball",
    "drowned": "Drowned",
    "egg": "Thrown Egg",
    "elder_guardian": "Elder Guardian",
    "end_crystal": "End Crystal",
    "ender_dragon": "Ender Dragon",
    "ender_pearl": "Thrown Ender Pearl",
    "enderman": "Enderman",
    "endermite": "Endermite",
    "evoker": "Evoker",
    "evoker_fangs": "Evoker Fangs",
    "experience_bottle": "Thrown Bottle o' Enchanting",
    "experience_orb": "Experience Orb",
    "eye_of_ender": "Eye of Ender",
    "falling_block": "Falling Block",
    "falling_block_type": "Falling %s",
    "fireball": "Fireball",
    "firework_rocket": "Firework Rocket",
    "fishing_bobber": "Fishing Bobber",
    "fox": "Fox",
    "frog": "Frog",
    "furnace_minecart": "Minecart with Furnace",
    "ghast": "Ghast",
    "giant": "Giant",
    "glow_item_frame": "Glow Item Frame",
    "glow_squid": "Glow Squid",
    "goat": "Goat",
    "guardian": "Guardian",
    "happy_ghast": "Happy Ghast",
    "hoglin": "Hoglin",
    "hopper_minecart": "Minecart with Hopper",
    "horse": "Horse",
    "husk": "Husk",
    "illusioner": "Illusioner",
    "interaction": "Interaction",
    "iron_golem": "Iron Golem",
    "item": "Item",
    "item_display": "Item Display",
    "item_frame": "Item Frame",
    "jungle_boat": "Jungle Boat",
    "jungle_chest_boat": "Jungle Boat with Chest",
    "killer_bunny": "The Killer Bunny",
    "leash_knot": "Leash Knot",
    "lightning_bolt": "Lightning Bolt",
    "lingering_potion": "Lingering Potion",
    "llama": "Llama",
    "llama_spit": "Llama Spit",
    "magma_cube": "Magma Cube",
    "mangrove_boat": "Mangrove Boat",
    "mangrove_chest_boat": "Mangrove Boat with Chest",
    "mannequin": "Mannequin",
    "marker": "Marker",
    "minecart": "Minecart",
    "mooshroom": "Mooshroom",
    "mule": "Mule",
    "nautilus": "Nautilus",
    "oak_boat": "Oak Boat",
    "oak_chest_boat": "Oak Boat with Chest",
    "ocelot": "Ocelot",
    "ominous_item_spawner": "Ominous Item Spawner",
    "painting": "Painting",
    "pale_oak_boat": "Pale Oak Boat",
    "pale_oak_chest_boat": "Pale Oak Boat with Chest",
    "panda": "Panda",
    "parched": "Parched",
    "parrot": "Parrot",
    "phantom": "Phantom",
    "pig": "Pig",
    "piglin": "Piglin",
    "piglin_brute": "Piglin Brute",
    "pillager": "Pillager",
    "player": "Player",
    "polar_bear": "Polar Bear",
    "poplar_boat": "Poplar Boat",
    "poplar_chest_boat": "Poplar Boat with Chest",
    "potion": "Potion",
    "pufferfish": "Pufferfish",
    "rabbit": "Rabbit",
    "ravager": "Ravager",
    "salmon": "Salmon",
    "sheep": "Sheep",
    "shulker": "Shulker",
    "shulker_bullet": "Shulker Bullet",
    "silverfish": "Silverfish",
    "skeleton": "Skeleton",
    "skeleton_horse": "Skeleton Horse",
    "slime": "Slime",
    "small_fireball": "Small Fireball",
    "sniffer": "Sniffer",
    "snow_golem": "Snow Golem",
    "snowball": "Snowball",
    "spawner_minecart": "Minecart with Monster Spawner",
    "spectral_arrow": "Spectral Arrow",
    "spider": "Spider",
    "splash_potion": "Splash Potion",
    "spruce_boat": "Spruce Boat",
    "spruce_chest_boat": "Spruce Boat with Chest",
    "squid": "Squid",
    "stray": "Stray",
    "strider": "Strider",
    "sulfur_cube": "Sulfur Cube",
    "tadpole": "Tadpole",
    "text_display": "Text Display",
    "tnt": "Primed TNT",
    "tnt_minecart": "Minecart with TNT",
    "trader_llama": "Trader Llama",
    "trident": "Trident",
    "tropical_fish": "Tropical Fish",
    "turtle": "Turtle",
    "vex": "Vex",
    "villager": "Villager",
    "vindicator": "Vindicator",
    "wandering_trader": "Wandering Trader",
    "warden": "Warden",
    "wind_charge": "Wind Charge",
    "witch": "Witch",
    "wither": "Wither",
    "wither_skeleton": "Wither Skeleton",
    "wither_skull": "Wither Skull",
    "wolf": "Wolf",
    "zoglin": "Zoglin",
    "zombie": "Zombie",
    "zombie_horse": "Zombie Horse",
    "zombie_nautilus": "Zombie Nautilus",
    "zombie_villager": "Zombie Villager",
    "zombified_piglin": "Zombified Piglin"
  },
  "ru": {
    "acacia_boat": "Акациевая лодка",
    "acacia_chest_boat": "Акациевая грузовая лодка",
    "allay": "Тихоня",
    "area_effect_cloud": "Облако эффекта",
    "armadillo": "Броненосец",
    "armor_stand": "Стойка для брони",
    "arrow": "Стрела",
    "axolotl": "Аксолотль",
    "bamboo_chest_raft": "Грузовой бамбуковый плот",
    "bamboo_raft": "Бамбуковый плот",
    "bat": "Летучая мышь",
    "bee": "Пчела",
    "birch_boat": "Берёзовая лодка",
    "birch_chest_boat": "Берёзовая грузовая лодка",
    "blaze": "Всполох",
    "block_display": "Визуализатор блока",
    "boat": "Лодка",
    "bogged": "Болотник",
    "breeze": "Вихрь",
    "breeze_wind_charge": "Заряд ветра",
    "camel": "Верблюд",
    "camel_husk": "Верблюд-кадавр",
    "cat": "Кошка",
    "cave_spider": "Пещерный паук",
    "cherry_boat": "Вишнёвая лодка",
    "cherry_chest_boat": "Вишнёвая грузовая лодка",
    "chest_boat": "Грузовая лодка",
    "chest_minecart": "Грузовая вагонетка",
    "chicken": "Курица",
    "cod": "Треска",
    "command_block_minecart": "Вагонетка с командным блоком",
    "copper_golem": "Медный голем",
    "cow": "Корова",
    "creaking": "Скрипун",
    "creaking_transient": "Скрипун",
    "creeper": "Крипер",
    "cushion": "Подушка",
    "dark_oak_boat": "Лодка из тёмного дуба",
    "dark_oak_chest_boat": "Грузовая лодка из тёмного дуба",
    "dolphin": "Дельфин",
    "donkey": "Осёл",
    "dragon_fireball": "Файербол дракона",
    "drowned": "Утопленник",
    "egg": "Брошенное яйцо",
    "elder_guardian": "Древний страж",
    "end_crystal": "Кристалл Энда",
    "ender_dragon": "Эндер-дракон",
    "ender_pearl": "Брошенный эндер-жемчуг",
    "enderman": "Эндермен",
    "endermite": "Эндермит",
    "evoker": "Заклинатель",
    "evoker_fangs": "Клыки заклинателя",
    "experience_bottle": "Брошенный пузырёк опыта",
    "experience_orb": "Сфера опыта",
    "eye_of_ender": "Око Эндера",
    "falling_block": "Падающий блок",
    "falling_block_type": "%s в падении",
    "fireball": "Файербол",
    "firework_rocket": "Фейерверк",
    "fishing_bobber": "Поплавок",
    "fox": "Лисица",
    "frog": "Лягушка",
    "furnace_minecart": "Самоходная вагонетка",
    "ghast": "Гаст",
    "giant": "Гигант",
    "glow_item_frame": "Светящаяся рамка",
    "glow_squid": "Светящийся спрут",
    "goat": "Коза",
    "guardian": "Страж",
    "happy_ghast": "Счастливый гаст",
    "hoglin": "Хоглин",
    "hopper_minecart": "Загрузочная вагонетка",
    "horse": "Лошадь",
    "husk": "Кадавр",
    "illusioner": "Иллюзор",
    "interaction": "Взаимодействие",
    "iron_golem": "Железный голем",
    "item": "Предмет",
    "item_display": "Визуализатор предмета",
    "item_frame": "Рамка",
    "jungle_boat": "Лодка из джунглевого дерева",
    "jungle_chest_boat": "Грузовая лодка из джунглевого дерева",
    "killer_bunny": "Кролик-убийца",
    "leash_knot": "Узел поводка",
    "lightning_bolt": "Молния",
    "lingering_potion": "Туманное зелье",
    "llama": "Лама",
    "llama_spit": "Плевок ламы",
    "magma_cube": "Магмовый куб",
    "mangrove_boat": "Мангровая лодка",
    "mangrove_chest_boat": "Мангровая грузовая лодка",
    "mannequin": "Манекен",
    "marker": "Метка",
    "minecart": "Вагонетка",
    "mooshroom": "Муушрум",
    "mule": "Мул",
    "nautilus": "Наутилус",
    "oak_boat": "Дубовая лодка",
    "oak_chest_boat": "Дубовая грузовая лодка",
    "ocelot": "Оцелот",
    "ominous_item_spawner": "Зловещий рассадник предметов",
    "painting": "Картина",
    "pale_oak_boat": "Лодка из бледного дуба",
    "pale_oak_chest_boat": "Грузовая лодка из бледного дуба",
    "panda": "Панда",
    "parched": "Пустынник",
    "parrot": "Попугай",
    "phantom": "Фантом",
    "pig": "Свинья",
    "piglin": "Пиглин",
    "piglin_brute": "Брутальный пиглин",
    "pillager": "Разбойник",
    "player": "Игрок",
    "polar_bear": "Белый медведь",
    "poplar_boat": "Тополевая лодка",
    "poplar_chest_boat": "Тополевая грузовая лодка",
    "potion": "Зелье",
    "pufferfish": "Иглобрюх",
    "rabbit": "Кролик",
    "ravager": "Разоритель",
    "salmon": "Лосось",
    "sheep": "Овца",
    "shulker": "Шалкер",
    "shulker_bullet": "Снаряд шалкера",
    "silverfish": "Чешуйница",
    "skeleton": "Скелет",
    "skeleton_horse": "Лошадь-скелет",
    "slime": "Слизень",
    "small_fireball": "Малый файербол",
    "sniffer": "Нюхач",
    "snow_golem": "Снежный голем",
    "snowball": "Снежок",
    "spawner_minecart": "Вагонетка с рассадником монстров",
    "spectral_arrow": "Спектральная стрела",
    "spider": "Паук",
    "splash_potion": "Взрывное зелье",
    "spruce_boat": "Еловая лодка",
    "spruce_chest_boat": "Еловая грузовая лодка",
    "squid": "Спрут",
    "stray": "Зимогор",
    "strider": "Лавомерка",
    "sulfur_cube": "Серный куб",
    "tadpole": "Головастик",
    "text_display": "Визуализатор текста",
    "tnt": "Активированный динамит",
    "tnt_minecart": "Вагонетка с динамитом",
    "trader_llama": "Лама торговца",
    "trident": "Трезубец",
    "tropical_fish": "Тропическая рыба",
    "turtle": "Черепаха",
    "vex": "Вредина",
    "villager": "Крестьянин",
    "vindicator": "Поборник",
    "wandering_trader": "Странствующий торговец",
    "warden": "Хранитель",
    "wind_charge": "Заряд ветра",
    "witch": "Ведьма",
    "wither": "Визер",
    "wither_skeleton": "Визер-скелет",
    "wither_skull": "Череп визера",
    "wolf": "Волк",
    "zoglin": "Зоглин",
    "zombie": "Зомби",
    "zombie_horse": "Лошадь-зомби",
    "zombie_nautilus": "Наутилус-зомби",
    "zombie_villager": "Крестьянин-зомби",
    "zombified_piglin": "Зомбифицированный пиглин"
  }
}

export const MINECRAFT_ADVANCEMENTS: AdvancementInfo[] = [
  {
    "id": "minecraft:story/root",
    "parent": null,
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Minecraft",
      "ru": "Minecraft"
    },
    "desc": {
      "en": "The heart and story of the game",
      "ru": "Главная история игры"
    }
  },
  {
    "id": "minecraft:story/mine_stone",
    "parent": "minecraft:story/root",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Stone Age",
      "ru": "Каменный век"
    },
    "desc": {
      "en": "Mine Stone with your new Pickaxe",
      "ru": "Добудьте камень новой киркой"
    }
  },
  {
    "id": "minecraft:story/upgrade_tools",
    "parent": "minecraft:story/mine_stone",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Getting an Upgrade",
      "ru": "Обновка!"
    },
    "desc": {
      "en": "Construct a better Pickaxe",
      "ru": "Сделайте кирку попрочней"
    }
  },
  {
    "id": "minecraft:story/smelt_iron",
    "parent": "minecraft:story/upgrade_tools",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Acquire Hardware",
      "ru": "Куй железо..."
    },
    "desc": {
      "en": "Smelt an Iron Ingot",
      "ru": "Выплавьте железный слиток"
    }
  },
  {
    "id": "minecraft:story/iron_tools",
    "parent": "minecraft:story/smelt_iron",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Isn't It Iron Pick?",
      "ru": "И кирка без дела ржавеет"
    },
    "desc": {
      "en": "Upgrade your Pickaxe",
      "ru": "Обновите свою кирку"
    }
  },
  {
    "id": "minecraft:story/lava_bucket",
    "parent": "minecraft:story/smelt_iron",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Hot Stuff",
      "ru": "Горячая штучка"
    },
    "desc": {
      "en": "Fill a Bucket with lava",
      "ru": "Наберите ведро лавы"
    }
  },
  {
    "id": "minecraft:story/obtain_armor",
    "parent": "minecraft:story/smelt_iron",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Suit Up",
      "ru": "Дресс-код"
    },
    "desc": {
      "en": "Protect yourself with a piece of iron armor",
      "ru": "Защитите себя железной бронёй"
    }
  },
  {
    "id": "minecraft:story/deflect_arrow",
    "parent": "minecraft:story/obtain_armor",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Not Today, Thank You",
      "ru": "Не дождётесь!"
    },
    "desc": {
      "en": "Deflect a projectile with a Shield",
      "ru": "Отразите попадание щитом"
    }
  },
  {
    "id": "minecraft:story/form_obsidian",
    "parent": "minecraft:story/lava_bucket",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Ice Bucket Challenge",
      "ru": "Две стихии"
    },
    "desc": {
      "en": "Obtain a block of Obsidian",
      "ru": "Получите обсидиан"
    }
  },
  {
    "id": "minecraft:story/mine_diamond",
    "parent": "minecraft:story/iron_tools",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Diamonds!",
      "ru": "Алмазы!"
    },
    "desc": {
      "en": "Acquire diamonds",
      "ru": "Добудьте алмазы"
    }
  },
  {
    "id": "minecraft:story/enchant_item",
    "parent": "minecraft:story/mine_diamond",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Enchanter",
      "ru": "Чародей"
    },
    "desc": {
      "en": "Enchant an item at an Enchanting Table",
      "ru": "Зачаруйте предмет на чародейском столе"
    }
  },
  {
    "id": "minecraft:story/enter_the_nether",
    "parent": "minecraft:story/form_obsidian",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "We Need to Go Deeper",
      "ru": "Огненные недра"
    },
    "desc": {
      "en": "Build, light, and enter a Nether Portal",
      "ru": "Постройте, зажгите и войдите в портал Незера"
    }
  },
  {
    "id": "minecraft:story/shiny_gear",
    "parent": "minecraft:story/mine_diamond",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Cover Me with Diamonds",
      "ru": "Осыпь меня алмазами"
    },
    "desc": {
      "en": "Diamond armor saves lives",
      "ru": "Алмазная броня спасает жизни"
    }
  },
  {
    "id": "minecraft:story/cure_zombie_villager",
    "parent": "minecraft:story/enter_the_nether",
    "tab": "story",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Zombie Doctor",
      "ru": "Доктор для зомби"
    },
    "desc": {
      "en": "Weaken and then cure a Zombie Villager",
      "ru": "Ослабьте и исцелите крестьянина-зомби"
    }
  },
  {
    "id": "minecraft:story/follow_ender_eye",
    "parent": "minecraft:story/enter_the_nether",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Eye Spy",
      "ru": "Недреманное око"
    },
    "desc": {
      "en": "Follow an Eye of Ender",
      "ru": "Следуйте за оком Эндера"
    }
  },
  {
    "id": "minecraft:story/enter_the_end",
    "parent": "minecraft:story/follow_ender_eye",
    "tab": "story",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The End?",
      "ru": "Конец?"
    },
    "desc": {
      "en": "Enter the End Portal",
      "ru": "Войдите в портал Энда"
    }
  },
  {
    "id": "minecraft:nether/root",
    "parent": null,
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Nether",
      "ru": "Незер"
    },
    "desc": {
      "en": "Bring summer clothes",
      "ru": "Захватите летнюю одежду"
    }
  },
  {
    "id": "minecraft:nether/distract_piglin",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Oh Shiny",
      "ru": "Бранзулетка!"
    },
    "desc": {
      "en": "Distract Piglins with gold",
      "ru": "Отвлеките пиглинов золотом"
    }
  },
  {
    "id": "minecraft:nether/fast_travel",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Subspace Bubble",
      "ru": "Кротовая нора"
    },
    "desc": {
      "en": "Use the Nether to travel 7 km in the Overworld",
      "ru": "Воспользуйтесь Незером, чтобы переместиться на 7 км в обычном мире"
    }
  },
  {
    "id": "minecraft:nether/find_bastion",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Those Were the Days",
      "ru": "Наф-Наф тут больше не живёт"
    },
    "desc": {
      "en": "Enter a Bastion Remnant",
      "ru": "Посетите развалины бастиона"
    }
  },
  {
    "id": "minecraft:nether/find_fortress",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "A Terrible Fortress",
      "ru": "Чертоги страха"
    },
    "desc": {
      "en": "Break your way into a Nether Fortress",
      "ru": "Ворвитесь в крепость Незера"
    }
  },
  {
    "id": "minecraft:nether/obtain_ancient_debris",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Hidden in the Depths",
      "ru": "Осколки прошлого"
    },
    "desc": {
      "en": "Obtain Ancient Debris",
      "ru": "Добудьте древние обломки"
    }
  },
  {
    "id": "minecraft:nether/obtain_crying_obsidian",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Who is Cutting Onions?",
      "ru": "Обсидиановы слёзы"
    },
    "desc": {
      "en": "Obtain Crying Obsidian",
      "ru": "Добудьте плачущий обсидиан"
    }
  },
  {
    "id": "minecraft:nether/return_to_sender",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Return to Sender",
      "ru": "Вернуть отправителю"
    },
    "desc": {
      "en": "Destroy a Ghast with a fireball",
      "ru": "Убейте гаста собственным файерболом"
    }
  },
  {
    "id": "minecraft:nether/ride_strider",
    "parent": "minecraft:nether/root",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "This Boat Has Legs",
      "ru": "Ты неси по лаве меня"
    },
    "desc": {
      "en": "Ride a Strider with a Warped Fungus on a Stick",
      "ru": "Прокатитесь на лавомерке, управляя ею с помощью удочки с искажённым грибом"
    }
  },
  {
    "id": "minecraft:nether/charge_respawn_anchor",
    "parent": "minecraft:nether/obtain_crying_obsidian",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Not Quite \"Nine\" Lives",
      "ru": "Ларец Кощея"
    },
    "desc": {
      "en": "Charge a Respawn Anchor to the maximum",
      "ru": "Полностью зарядите якорь возрождения"
    }
  },
  {
    "id": "minecraft:nether/explore_nether",
    "parent": "minecraft:nether/ride_strider",
    "tab": "nether",
    "frame": "challenge",
    "hidden": false,
    "steps": 5,
    "title": {
      "en": "Hot Tourist Destinations",
      "ru": "Горящий тур"
    },
    "desc": {
      "en": "Explore all Nether biomes",
      "ru": "Исследуйте все биомы Незера"
    }
  },
  {
    "id": "minecraft:nether/get_wither_skull",
    "parent": "minecraft:nether/find_fortress",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Spooky Scary Skeleton",
      "ru": "Бедный Йорик!"
    },
    "desc": {
      "en": "Obtain a Wither Skeleton's skull",
      "ru": "Добудьте череп визер-скелета"
    }
  },
  {
    "id": "minecraft:nether/loot_bastion",
    "parent": "minecraft:nether/find_bastion",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "War Pigs",
      "ru": "Было ваше — стало наше!"
    },
    "desc": {
      "en": "Loot a Chest in a Bastion Remnant",
      "ru": "Обыщите сундук в развалинах бастиона"
    }
  },
  {
    "id": "minecraft:nether/netherite_armor",
    "parent": "minecraft:nether/obtain_ancient_debris",
    "tab": "nether",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Cover Me in Debris",
      "ru": "Ладные доспехи"
    },
    "desc": {
      "en": "Get a full suit of Netherite armor",
      "ru": "Получите полный комплект незеритовой брони"
    }
  },
  {
    "id": "minecraft:nether/obtain_blaze_rod",
    "parent": "minecraft:nether/find_fortress",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Into Fire",
      "ru": "В полымя"
    },
    "desc": {
      "en": "Relieve a Blaze of its rod",
      "ru": "Добудьте огненный стержень"
    }
  },
  {
    "id": "minecraft:nether/ride_strider_in_overworld_lava",
    "parent": "minecraft:nether/ride_strider",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Feels Like Home",
      "ru": "Совсем как дома"
    },
    "desc": {
      "en": "Take a Strider for a loooong ride on a lava lake in the Overworld",
      "ru": "Совершите доооолгую поездку на лавомерке по озеру лавы в обычном мире"
    }
  },
  {
    "id": "minecraft:nether/uneasy_alliance",
    "parent": "minecraft:nether/return_to_sender",
    "tab": "nether",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Uneasy Alliance",
      "ru": "Война миров"
    },
    "desc": {
      "en": "Rescue a Ghast from the Nether, bring it safely home to the Overworld... and then kill it",
      "ru": "Заманите гаста в обычный мир... а затем убейте его"
    }
  },
  {
    "id": "minecraft:nether/brew_potion",
    "parent": "minecraft:nether/obtain_blaze_rod",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Local Brewery",
      "ru": "Местный зельевар"
    },
    "desc": {
      "en": "Brew a Potion",
      "ru": "Сварите зелье"
    }
  },
  {
    "id": "minecraft:nether/summon_wither",
    "parent": "minecraft:nether/get_wither_skull",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Withering Heights",
      "ru": "Чудо-юдо"
    },
    "desc": {
      "en": "Summon the Wither",
      "ru": "Призовите визера"
    }
  },
  {
    "id": "minecraft:nether/all_potions",
    "parent": "minecraft:nether/brew_potion",
    "tab": "nether",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "A Furious Cocktail",
      "ru": "Энергетический коктейль"
    },
    "desc": {
      "en": "Have every potion effect applied at the same time",
      "ru": "Испытайте эффекты всех возможных зелий одновременно"
    }
  },
  {
    "id": "minecraft:nether/create_beacon",
    "parent": "minecraft:nether/summon_wither",
    "tab": "nether",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Bring Home the Beacon",
      "ru": "Желанный свет"
    },
    "desc": {
      "en": "Construct and place a Beacon",
      "ru": "Постройте и установите маяк"
    }
  },
  {
    "id": "minecraft:nether/all_effects",
    "parent": "minecraft:nether/all_potions",
    "tab": "nether",
    "frame": "challenge",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "How Did We Get Here?",
      "ru": "Невозможное возможно!"
    },
    "desc": {
      "en": "Have every effect applied at the same time",
      "ru": "Испытайте все возможные эффекты одновременно"
    }
  },
  {
    "id": "minecraft:nether/create_full_beacon",
    "parent": "minecraft:nether/create_beacon",
    "tab": "nether",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Beaconator",
      "ru": "Маяковский"
    },
    "desc": {
      "en": "Bring a Beacon to full power",
      "ru": "Доведите маяк до полной мощности"
    }
  },
  {
    "id": "minecraft:end/root",
    "parent": null,
    "tab": "end",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The End",
      "ru": "Энд"
    },
    "desc": {
      "en": "Or the beginning?",
      "ru": "Конец... или начало?"
    }
  },
  {
    "id": "minecraft:end/kill_dragon",
    "parent": "minecraft:end/root",
    "tab": "end",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Free the End",
      "ru": "Освободите Энд"
    },
    "desc": {
      "en": "Good luck",
      "ru": "Удачи!"
    }
  },
  {
    "id": "minecraft:end/dragon_breath",
    "parent": "minecraft:end/kill_dragon",
    "tab": "end",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "You Need a Mint",
      "ru": "Освежи дыхание"
    },
    "desc": {
      "en": "Collect Dragon's Breath in a Glass Bottle",
      "ru": "Соберите дыхание дракона в бутылочку"
    }
  },
  {
    "id": "minecraft:end/dragon_egg",
    "parent": "minecraft:end/kill_dragon",
    "tab": "end",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The Next Generation",
      "ru": "Новое поколение"
    },
    "desc": {
      "en": "Hold the Dragon Egg",
      "ru": "Подберите яйцо дракона"
    }
  },
  {
    "id": "minecraft:end/enter_end_gateway",
    "parent": "minecraft:end/kill_dragon",
    "tab": "end",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Remote Getaway",
      "ru": "Идеальный побег"
    },
    "desc": {
      "en": "Escape the island",
      "ru": "Покиньте остров"
    }
  },
  {
    "id": "minecraft:end/respawn_dragon",
    "parent": "minecraft:end/kill_dragon",
    "tab": "end",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The End... Again...",
      "ru": "Дежавю"
    },
    "desc": {
      "en": "Respawn the Ender Dragon",
      "ru": "Возродите Эндер-дракона"
    }
  },
  {
    "id": "minecraft:end/find_end_city",
    "parent": "minecraft:end/enter_end_gateway",
    "tab": "end",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The City at the End of the Game",
      "ru": "Будь как дома, путник"
    },
    "desc": {
      "en": "Go on in, what could happen?",
      "ru": "Зайдите в город Энда, что тут может случиться?"
    }
  },
  {
    "id": "minecraft:end/elytra",
    "parent": "minecraft:end/find_end_city",
    "tab": "end",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Sky's the Limit",
      "ru": "Где твои крылья?"
    },
    "desc": {
      "en": "Find Elytra",
      "ru": "Найдите элитры"
    }
  },
  {
    "id": "minecraft:end/levitate",
    "parent": "minecraft:end/find_end_city",
    "tab": "end",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Great View From Up Here",
      "ru": "Прекрасный вид!"
    },
    "desc": {
      "en": "Levitate up 50 blocks from the attacks of a Shulker",
      "ru": "Пролевитируйте вверх на 50 блоков, благодаря шалкеру"
    }
  },
  {
    "id": "minecraft:adventure/root",
    "parent": null,
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Adventure",
      "ru": "Приключения"
    },
    "desc": {
      "en": "Adventure, exploration and combat",
      "ru": "Приключения, исследования и сражения"
    }
  },
  {
    "id": "minecraft:adventure/avoid_vibration",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Sneak 100",
      "ru": "мыш (кродеться)"
    },
    "desc": {
      "en": "Sneak near a Sculk Sensor or Warden to prevent it from detecting you",
      "ru": "Прокрадитесь мимо скалкового сенсора или хранителя, оставшись не обнаруженным"
    }
  },
  {
    "id": "minecraft:adventure/brush_armadillo",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Isn't It Scute?",
      "ru": "Ласковый и беззащитный зверь"
    },
    "desc": {
      "en": "Get Armadillo Scutes from an Armadillo using a Brush",
      "ru": "Добудьте щитки броненосца при помощи кисти"
    }
  },
  {
    "id": "minecraft:adventure/crafters_crafting_crafters",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Crafters Crafting Crafters",
      "ru": "До чего дошёл прогресс"
    },
    "desc": {
      "en": "Be near a Crafter when it crafts a Crafter",
      "ru": "Будьте около сборщика, собирающего сборщик"
    }
  },
  {
    "id": "minecraft:adventure/fall_from_world_height",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Caves & Cliffs",
      "ru": "Пещеры и скалы"
    },
    "desc": {
      "en": "Free fall from the top of the world (build limit) to the bottom of the world and survive",
      "ru": "Спрыгните с самой высокой точки мира (верхней границы), приземлившись живым на самом дне"
    }
  },
  {
    "id": "minecraft:adventure/heart_transplanter",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Heart Transplanter",
      "ru": "Скрипя сердцем"
    },
    "desc": {
      "en": "Place a Creaking Heart with the correct alignment between two Pale Oak Log blocks",
      "ru": "Разместите скрипцевину между двух брёвен бледного дуба в правильном положении"
    }
  },
  {
    "id": "minecraft:adventure/honey_block_slide",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Sticky Situation",
      "ru": "Замёдленное падение"
    },
    "desc": {
      "en": "Jump into a Honey Block to break your fall",
      "ru": "Прыгните в блок мёда, чтобы замедлить своё падение"
    }
  },
  {
    "id": "minecraft:adventure/kill_a_mob",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Monster Hunter",
      "ru": "Охотник на монстров"
    },
    "desc": {
      "en": "Kill any hostile monster",
      "ru": "Убейте злобного монстра"
    }
  },
  {
    "id": "minecraft:adventure/lightning_rod_with_villager_no_fire",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Surge Protector",
      "ru": "Куда молния бьёт дважды"
    },
    "desc": {
      "en": "Protect a Villager from an undesired shock without starting a fire",
      "ru": "Защитите крестьянина от удара молнии, не допустив пожара"
    }
  },
  {
    "id": "minecraft:adventure/minecraft_trials_edition",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Minecraft: Trial(s) Edition",
      "ru": "Minecraft: пробное издание"
    },
    "desc": {
      "en": "Step foot in a Trial Chamber",
      "ru": "Войдите в дворец испытаний"
    }
  },
  {
    "id": "minecraft:adventure/ol_betsy",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Ol' Betsy",
      "ru": "Самострел"
    },
    "desc": {
      "en": "Shoot a Crossbow",
      "ru": "Выстрелите из арбалета"
    }
  },
  {
    "id": "minecraft:adventure/read_power_of_chiseled_bookshelf",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The Power of Books",
      "ru": "Знание — сила"
    },
    "desc": {
      "en": "Read the power signal of a Chiseled Bookshelf using a Comparator",
      "ru": "Считайте силу сигнала резной книжной полки с помощью компаратора"
    }
  },
  {
    "id": "minecraft:adventure/salvage_sherd",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Respecting the Remnants",
      "ru": "Крупицы истории"
    },
    "desc": {
      "en": "Brush a Suspicious block to obtain a Pottery Sherd",
      "ru": "Получите глиняный черепок, очистив подозрительный блок"
    }
  },
  {
    "id": "minecraft:adventure/sleep_in_bed",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Sweet Dreams",
      "ru": "Спи, моя радость, усни"
    },
    "desc": {
      "en": "Sleep in a Bed to change your respawn point",
      "ru": "Поспите в кровати, чтобы изменить свою точку возрождения"
    }
  },
  {
    "id": "minecraft:adventure/spyglass_at_parrot",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Is It a Bird?",
      "ru": "Это птица?"
    },
    "desc": {
      "en": "Look at a Parrot through a Spyglass",
      "ru": "Взгляните на попугая через подзорную трубу"
    }
  },
  {
    "id": "minecraft:adventure/trade",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "What a Deal!",
      "ru": "Не отходя от кассы!"
    },
    "desc": {
      "en": "Successfully trade with a Villager",
      "ru": "Купите что-нибудь у крестьян"
    }
  },
  {
    "id": "minecraft:adventure/trim_with_any_armor_pattern",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Crafting a New Look",
      "ru": "С чистого литья"
    },
    "desc": {
      "en": "Craft trimmed armor at a Smithing Table",
      "ru": "Нанесите отделку на броню на столе кузнеца"
    }
  },
  {
    "id": "minecraft:adventure/use_lodestone",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Country Lode, Take Me Home",
      "ru": "Путеводный камень"
    },
    "desc": {
      "en": "Use a Compass on a Lodestone",
      "ru": "Используйте компас на магнетите"
    }
  },
  {
    "id": "minecraft:adventure/voluntary_exile",
    "parent": "minecraft:adventure/root",
    "tab": "adventure",
    "frame": "task",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Voluntary Exile",
      "ru": "Добровольное изгнание"
    },
    "desc": {
      "en": "Kill a raid captain.\nMaybe consider staying away from villages for the time being...",
      "ru": "Убейте главаря разбойников.\nМожет, стоит пока держаться подальше от деревень..."
    }
  },
  {
    "id": "minecraft:adventure/adventuring_time",
    "parent": "minecraft:adventure/sleep_in_bed",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 56,
    "title": {
      "en": "Adventuring Time",
      "ru": "Время приключений"
    },
    "desc": {
      "en": "Discover every biome",
      "ru": "Найдите все биомы"
    }
  },
  {
    "id": "minecraft:adventure/arbalistic",
    "parent": "minecraft:adventure/ol_betsy",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Arbalistic",
      "ru": "Арбаллистика"
    },
    "desc": {
      "en": "Kill five unique mobs with one crossbow shot",
      "ru": "Убейте одним выстрелом из арбалета пять разных мобов"
    }
  },
  {
    "id": "minecraft:adventure/blowback",
    "parent": "minecraft:adventure/minecraft_trials_edition",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Blowback",
      "ru": "Не дуйся"
    },
    "desc": {
      "en": "Kill a Breeze with a deflected Breeze-shot Wind Charge",
      "ru": "Убейте вихря его же зарядом ветра"
    }
  },
  {
    "id": "minecraft:adventure/craft_decorated_pot_using_only_sherds",
    "parent": "minecraft:adventure/salvage_sherd",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Careful Restoration",
      "ru": "Эпоха возрождения"
    },
    "desc": {
      "en": "Make a Decorated Pot out of 4 Pottery Sherds",
      "ru": "Создайте узорчатую вазу из четырёх глиняных черепков"
    }
  },
  {
    "id": "minecraft:adventure/hero_of_the_village",
    "parent": "minecraft:adventure/voluntary_exile",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Hero of the Village",
      "ru": "Герой деревни"
    },
    "desc": {
      "en": "Successfully defend a village from a raid",
      "ru": "Успешно отразите нападение на деревню"
    }
  },
  {
    "id": "minecraft:adventure/kill_all_mobs",
    "parent": "minecraft:adventure/kill_a_mob",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 41,
    "title": {
      "en": "Monsters Hunted",
      "ru": "Зверобой"
    },
    "desc": {
      "en": "Kill one of every hostile monster",
      "ru": "Убейте по одному монстру каждого вида"
    }
  },
  {
    "id": "minecraft:adventure/kill_mob_near_sculk_catalyst",
    "parent": "minecraft:adventure/kill_a_mob",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "It Spreads",
      "ru": "Оно живое"
    },
    "desc": {
      "en": "Kill a mob near a Sculk Catalyst",
      "ru": "Убейте моба рядом со скалковым катализатором"
    }
  },
  {
    "id": "minecraft:adventure/lighten_up",
    "parent": "minecraft:adventure/minecraft_trials_edition",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Lighten Up",
      "ru": "Лампа Аладдина"
    },
    "desc": {
      "en": "Scrape a Copper Bulb with an Axe to make it brighter",
      "ru": "Соскребите топором окись с медной лампы, чтобы сделать её ярче"
    }
  },
  {
    "id": "minecraft:adventure/overoverkill",
    "parent": "minecraft:adventure/minecraft_trials_edition",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Over-Overkill",
      "ru": "Есть пробитие!"
    },
    "desc": {
      "en": "Deal 50 hearts of damage in a single hit using the Mace",
      "ru": "Нанесите 50 сердец урона одним ударом булавы"
    }
  },
  {
    "id": "minecraft:adventure/play_jukebox_in_meadows",
    "parent": "minecraft:adventure/sleep_in_bed",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Sound of Music",
      "ru": "Играй, гармония!"
    },
    "desc": {
      "en": "Make the Meadows come alive with the sound of music from a Jukebox",
      "ru": "Оживите луга музыкой из проигрывателя"
    }
  },
  {
    "id": "minecraft:adventure/shoot_arrow",
    "parent": "minecraft:adventure/kill_a_mob",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Take Aim",
      "ru": "Точно в цель"
    },
    "desc": {
      "en": "Shoot something with an Arrow",
      "ru": "Попадите в кого-нибудь стрелой"
    }
  },
  {
    "id": "minecraft:adventure/spear_many_mobs",
    "parent": "minecraft:adventure/kill_a_mob",
    "tab": "adventure",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Mob Kabob",
      "ru": "Шашлык-мобшлык"
    },
    "desc": {
      "en": "Hit five mobs in the same Charge attack using the Spear",
      "ru": "Поразите пять мобов таранным ударом копья"
    }
  },
  {
    "id": "minecraft:adventure/spyglass_at_ghast",
    "parent": "minecraft:adventure/spyglass_at_parrot",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Is It a Balloon?",
      "ru": "Это аэростат?"
    },
    "desc": {
      "en": "Look at a Ghast through a Spyglass",
      "ru": "Взгляните на гаста через подзорную трубу"
    }
  },
  {
    "id": "minecraft:adventure/summon_iron_golem",
    "parent": "minecraft:adventure/trade",
    "tab": "adventure",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Hired Help",
      "ru": "Три закона големотехники"
    },
    "desc": {
      "en": "Summon an Iron Golem to help defend a village",
      "ru": "Создайте железного голема для обороны деревни"
    }
  },
  {
    "id": "minecraft:adventure/throw_trident",
    "parent": "minecraft:adventure/kill_a_mob",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "A Throwaway Joke",
      "ru": "Попасть впросак"
    },
    "desc": {
      "en": "Throw a Trident at something.\nNote: Throwing away your only weapon is not a good idea.",
      "ru": "Метните трезубец в цель.\nПримечание: выбрасывать единственное оружие — это не лучшая затея."
    }
  },
  {
    "id": "minecraft:adventure/totem_of_undying",
    "parent": "minecraft:adventure/kill_a_mob",
    "tab": "adventure",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Postmortal",
      "ru": "Свет в конце тоннеля"
    },
    "desc": {
      "en": "Use a Totem of Undying to cheat death",
      "ru": "Воспользуйтесь тотемом бессмертия, чтобы перехитрить смерть"
    }
  },
  {
    "id": "minecraft:adventure/trade_at_world_height",
    "parent": "minecraft:adventure/trade",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Star Trader",
      "ru": "Звёздный торговец"
    },
    "desc": {
      "en": "Trade with a Villager at the build height limit",
      "ru": "Поторгуйтесь с крестьянином на самой высокой точке мира"
    }
  },
  {
    "id": "minecraft:adventure/trim_with_all_exclusive_armor_patterns",
    "parent": "minecraft:adventure/trim_with_any_armor_pattern",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 8,
    "title": {
      "en": "Smithing with Style",
      "ru": "Кузнец своего стиля"
    },
    "desc": {
      "en": "Apply these smithing templates at least once: Spire, Snout, Rib, Ward, Silence, Vex, Tide, Wayfinder",
      "ru": "Хотя бы раз используйте шаблоны: «Шпиль», «Рыло», «Ребро», «Хранитель», «Тишина», «Вредина», «Прилив» и «Искатель»"
    }
  },
  {
    "id": "minecraft:adventure/two_birds_one_arrow",
    "parent": "minecraft:adventure/ol_betsy",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Two Birds, One Arrow",
      "ru": "Двух птиц одним выстрелом"
    },
    "desc": {
      "en": "Kill two Phantoms with a piercing Arrow",
      "ru": "Убейте двух фантомов одной стрелой"
    }
  },
  {
    "id": "minecraft:adventure/under_lock_and_key",
    "parent": "minecraft:adventure/minecraft_trials_edition",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Under Lock and Key",
      "ru": "Золотой ключик"
    },
    "desc": {
      "en": "Unlock a Vault with a Trial Key",
      "ru": "Отоприте хранилище ключом испытаний"
    }
  },
  {
    "id": "minecraft:adventure/walk_on_powder_snow_with_leather_boots",
    "parent": "minecraft:adventure/sleep_in_bed",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Light as a Rabbit",
      "ru": "Прыткий как заяц"
    },
    "desc": {
      "en": "Walk on Powder Snow... without sinking in it",
      "ru": "Походите по рыхлому снегу... не проваливаясь"
    }
  },
  {
    "id": "minecraft:adventure/who_needs_rockets",
    "parent": "minecraft:adventure/minecraft_trials_edition",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Who Needs Rockets?",
      "ru": "Верхом на ветре"
    },
    "desc": {
      "en": "Use a Wind Charge to launch yourself upward 8 blocks",
      "ru": "Используйте заряд ветра, чтобы подлететь вверх на 8 блоков"
    }
  },
  {
    "id": "minecraft:adventure/whos_the_pillager_now",
    "parent": "minecraft:adventure/ol_betsy",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Who's the Pillager Now?",
      "ru": "И кто тут теперь разбойник?"
    },
    "desc": {
      "en": "Give a Pillager a taste of their own medicine",
      "ru": "Отплатите разбойнику той же монетой"
    }
  },
  {
    "id": "minecraft:adventure/bullseye",
    "parent": "minecraft:adventure/shoot_arrow",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Bullseye",
      "ru": "В яблочко!"
    },
    "desc": {
      "en": "Hit the bullseye of a Target block from at least 30 meters away",
      "ru": "Попадите прямо в яблочко мишени с расстояния 30 метров"
    }
  },
  {
    "id": "minecraft:adventure/revaulting",
    "parent": "minecraft:adventure/under_lock_and_key",
    "tab": "adventure",
    "frame": "goal",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Revaulting",
      "ru": "Непросто ларчик открывался"
    },
    "desc": {
      "en": "Unlock an Ominous Vault with an Ominous Trial Key",
      "ru": "Отоприте зловещее хранилище зловещим ключом испытаний"
    }
  },
  {
    "id": "minecraft:adventure/sniper_duel",
    "parent": "minecraft:adventure/shoot_arrow",
    "tab": "adventure",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Sniper Duel",
      "ru": "Снайперская дуэль"
    },
    "desc": {
      "en": "Kill a Skeleton from at least 50 meters away",
      "ru": "Убейте скелета с расстояния не ближе 50 метров"
    }
  },
  {
    "id": "minecraft:adventure/spyglass_at_dragon",
    "parent": "minecraft:adventure/spyglass_at_ghast",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Is It a Plane?",
      "ru": "Это самолёт?"
    },
    "desc": {
      "en": "Look at the Ender Dragon through a Spyglass",
      "ru": "Взгляните на Эндер-дракона через подзорную трубу"
    }
  },
  {
    "id": "minecraft:adventure/very_very_frightening",
    "parent": "minecraft:adventure/throw_trident",
    "tab": "adventure",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Very Very Frightening",
      "ru": "Грянул майский гром"
    },
    "desc": {
      "en": "Strike a Villager with lightning",
      "ru": "Поразите крестьянина молнией"
    }
  },
  {
    "id": "minecraft:husbandry/root",
    "parent": null,
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Husbandry",
      "ru": "Сельское хозяйство"
    },
    "desc": {
      "en": "The world is full of friends and food",
      "ru": "Мир друзей, добра и еды"
    }
  },
  {
    "id": "minecraft:husbandry/allay_deliver_item_to_player",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "You've Got a Friend in Me",
      "ru": "Просто так!"
    },
    "desc": {
      "en": "Have an Allay deliver items to you",
      "ru": "Заставьте тихоню доставлять вам предметы"
    }
  },
  {
    "id": "minecraft:husbandry/breed_an_animal",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The Parrots and the Bats",
      "ru": "Романтический ужин"
    },
    "desc": {
      "en": "Breed two animals together",
      "ru": "Сведите пару животных"
    }
  },
  {
    "id": "minecraft:husbandry/fishy_business",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Fishy Business",
      "ru": "На крючке"
    },
    "desc": {
      "en": "Catch a fish",
      "ru": "Поймайте рыбу"
    }
  },
  {
    "id": "minecraft:husbandry/make_a_sign_glow",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Glow and Behold!",
      "ru": "Чтенье — свет!"
    },
    "desc": {
      "en": "Make the text of any kind of sign glow",
      "ru": "Сделайте текст на любом виде таблички светящимся"
    }
  },
  {
    "id": "minecraft:husbandry/obtain_sniffer_egg",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Smells Interesting",
      "ru": "Легенда о нюхозавре"
    },
    "desc": {
      "en": "Obtain a Sniffer Egg",
      "ru": "Получите яйцо нюхача"
    }
  },
  {
    "id": "minecraft:husbandry/place_dried_ghast_in_water",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Stay Hydrated!",
      "ru": "Гастеприимство!"
    },
    "desc": {
      "en": "Place a Dried Ghast block into water",
      "ru": "Поместите высохшего гаста в воду"
    }
  },
  {
    "id": "minecraft:husbandry/plant_seed",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "A Seedy Place",
      "ru": "Поле чудес"
    },
    "desc": {
      "en": "Plant a seed and watch it grow",
      "ru": "Посадите в землю зерно и дождитесь, пока оно вырастет"
    }
  },
  {
    "id": "minecraft:husbandry/ride_a_boat_with_a_goat",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Whatever Floats Your Goat!",
      "ru": "Волк, коза и капуста"
    },
    "desc": {
      "en": "Get in a Boat and float with a Goat",
      "ru": "Залезьте в лодку и плывите вместе с козой"
    }
  },
  {
    "id": "minecraft:husbandry/safely_harvest_honey",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Bee Our Guest",
      "ru": "Пора подкрепиться"
    },
    "desc": {
      "en": "Use a Campfire to collect Honey from a Beehive using a Glass Bottle without aggravating the Bees",
      "ru": "Поставьте костёр под ульем и соберите мёд в бутылочку, не разозлив пчёл"
    }
  },
  {
    "id": "minecraft:husbandry/silk_touch_nest",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Total Beelocation",
      "ru": "Полосатый груз"
    },
    "desc": {
      "en": "Move a Bee Nest or Beehive, with 3 Bees inside, using Silk Touch",
      "ru": "С помощью «шёлкового касания» переместите пчелиное гнездо или улей с тремя пчёлами внутри"
    }
  },
  {
    "id": "minecraft:husbandry/tadpole_in_a_bucket",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Bukkit Bukkit",
      "ru": "Почётный пассажир"
    },
    "desc": {
      "en": "Catch a Tadpole in a Bucket",
      "ru": "Поймайте головастика в ведро"
    }
  },
  {
    "id": "minecraft:husbandry/tame_an_animal",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Best Friends Forever",
      "ru": "Друг человека"
    },
    "desc": {
      "en": "Tame an animal",
      "ru": "Приручите животное"
    }
  },
  {
    "id": "minecraft:husbandry/uh_oh",
    "parent": "minecraft:husbandry/root",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Uh Oh",
      "ru": "Ой-ой"
    },
    "desc": {
      "en": "Have a Sulfur Cube absorb a TNT block",
      "ru": "Дайте серному кубу поглотить динамит"
    }
  },
  {
    "id": "minecraft:husbandry/allay_deliver_cake_to_note_block",
    "parent": "minecraft:husbandry/allay_deliver_item_to_player",
    "tab": "husbandry",
    "frame": "task",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Birthday Song",
      "ru": "Только раз в году!"
    },
    "desc": {
      "en": "Have an Allay drop a Cake at a Note Block",
      "ru": "Заставьте тихоню бросить торт на нотный блок"
    }
  },
  {
    "id": "minecraft:husbandry/balanced_diet",
    "parent": "minecraft:husbandry/plant_seed",
    "tab": "husbandry",
    "frame": "challenge",
    "hidden": false,
    "steps": 40,
    "title": {
      "en": "A Balanced Diet",
      "ru": "Робин-Бобин"
    },
    "desc": {
      "en": "Eat everything that is edible, even if it's not good for you",
      "ru": "Попробуйте всё съестное, даже если это не пойдёт вам на пользу"
    }
  },
  {
    "id": "minecraft:husbandry/bred_all_animals",
    "parent": "minecraft:husbandry/breed_an_animal",
    "tab": "husbandry",
    "frame": "challenge",
    "hidden": false,
    "steps": 26,
    "title": {
      "en": "Two by Two",
      "ru": "Счастливый фермер"
    },
    "desc": {
      "en": "Breed all the animals!",
      "ru": "Вырастите все виды животных!"
    }
  },
  {
    "id": "minecraft:husbandry/complete_catalogue",
    "parent": "minecraft:husbandry/tame_an_animal",
    "tab": "husbandry",
    "frame": "challenge",
    "hidden": false,
    "steps": 11,
    "title": {
      "en": "A Complete Catalogue",
      "ru": "Полный котолог"
    },
    "desc": {
      "en": "Tame all Cat variants!",
      "ru": "Приручите все виды кошек!"
    }
  },
  {
    "id": "minecraft:husbandry/feed_snifflet",
    "parent": "minecraft:husbandry/obtain_sniffer_egg",
    "tab": "husbandry",
    "frame": "task",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Little Sniffs",
      "ru": "Нос не дорос"
    },
    "desc": {
      "en": "Feed a Snifflet",
      "ru": "Покормите нюхачонка"
    }
  },
  {
    "id": "minecraft:husbandry/leash_all_frog_variants",
    "parent": "minecraft:husbandry/tadpole_in_a_bucket",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 3,
    "title": {
      "en": "When the Squad Hops into Town",
      "ru": "Кто шагает дружно в ряд?"
    },
    "desc": {
      "en": "Get each Frog variant on a Lead",
      "ru": "Привяжите все виды лягушек на поводок"
    }
  },
  {
    "id": "minecraft:husbandry/obtain_netherite_hoe",
    "parent": "minecraft:husbandry/plant_seed",
    "tab": "husbandry",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Serious Dedication",
      "ru": "Заявка на победу"
    },
    "desc": {
      "en": "Use a Netherite Ingot to upgrade a Hoe, and then reevaluate your life choices",
      "ru": "Улучшите мотыгу с помощью незеритового слитка, а потом попробуйте переосмыслить свою жизнь"
    }
  },
  {
    "id": "minecraft:husbandry/remove_wolf_armor",
    "parent": "minecraft:husbandry/tame_an_animal",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Shear Brilliance",
      "ru": "И овцы сыты, и волки целы"
    },
    "desc": {
      "en": "Remove Wolf Armor from a Wolf using Shears",
      "ru": "Снимите броню с волка при помощи ножниц"
    }
  },
  {
    "id": "minecraft:husbandry/repair_wolf_armor",
    "parent": "minecraft:husbandry/tame_an_animal",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Good as New",
      "ru": "Как новенький"
    },
    "desc": {
      "en": "Fully repair damaged Wolf Armor using Armadillo Scutes",
      "ru": "Полностью почините повреждённую волчью броню щитками броненосца"
    }
  },
  {
    "id": "minecraft:husbandry/tactical_fishing",
    "parent": "minecraft:husbandry/fishy_business",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Tactical Fishing",
      "ru": "Рыбацкая хитрость"
    },
    "desc": {
      "en": "Catch a Fish... without a Fishing Rod!",
      "ru": "Поймайте рыбу... без удочки!"
    }
  },
  {
    "id": "minecraft:husbandry/wax_on",
    "parent": "minecraft:husbandry/safely_harvest_honey",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Wax On",
      "ru": "Навести воск"
    },
    "desc": {
      "en": "Apply Honeycomb to a Copper block!",
      "ru": "Нанесите воск на медный блок с помощью пчелиных сот!"
    }
  },
  {
    "id": "minecraft:husbandry/whole_pack",
    "parent": "minecraft:husbandry/tame_an_animal",
    "tab": "husbandry",
    "frame": "challenge",
    "hidden": false,
    "steps": 9,
    "title": {
      "en": "The Whole Pack",
      "ru": "Барбоскины"
    },
    "desc": {
      "en": "Tame one of each Wolf variant",
      "ru": "Приручите волков всех видов"
    }
  },
  {
    "id": "minecraft:husbandry/axolotl_in_a_bucket",
    "parent": "minecraft:husbandry/tactical_fishing",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The Cutest Predator",
      "ru": "Ласковый и нежный зверь"
    },
    "desc": {
      "en": "Catch an Axolotl in a Bucket",
      "ru": "Поймайте аксолотля в ведро"
    }
  },
  {
    "id": "minecraft:husbandry/froglights",
    "parent": "minecraft:husbandry/leash_all_frog_variants",
    "tab": "husbandry",
    "frame": "challenge",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "With Our Powers Combined!",
      "ru": "Перекрёсток семи болот"
    },
    "desc": {
      "en": "Have all Froglights in your inventory",
      "ru": "Соберите в инвентаре все виды квамп"
    }
  },
  {
    "id": "minecraft:husbandry/plant_any_sniffer_seed",
    "parent": "minecraft:husbandry/feed_snifflet",
    "tab": "husbandry",
    "frame": "task",
    "hidden": true,
    "steps": 1,
    "title": {
      "en": "Planting the Past",
      "ru": "Палеоботаника"
    },
    "desc": {
      "en": "Plant any Sniffer seed",
      "ru": "Посадите добытые нюхачом семена"
    }
  },
  {
    "id": "minecraft:husbandry/wax_off",
    "parent": "minecraft:husbandry/wax_on",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "Wax Off",
      "ru": "Убрать воск"
    },
    "desc": {
      "en": "Scrape Wax off of a Copper block!",
      "ru": "Соскребите воск с медного блока!"
    }
  },
  {
    "id": "minecraft:husbandry/kill_axolotl_target",
    "parent": "minecraft:husbandry/axolotl_in_a_bucket",
    "tab": "husbandry",
    "frame": "task",
    "hidden": false,
    "steps": 1,
    "title": {
      "en": "The Healing Power of Friendship!",
      "ru": "Дружба — это чудо!"
    },
    "desc": {
      "en": "Team up with an Axolotl and win a fight",
      "ru": "Скооперируйтесь с аксолотлем и выиграйте бой"
    }
  }
]
