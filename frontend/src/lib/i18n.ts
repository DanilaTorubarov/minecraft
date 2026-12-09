export type Locale = 'ru' | 'en'

export const LOCALE_STORAGE_KEY = 'oasis.locale.v1'

export const TRANSLATIONS: Record<Locale, Record<string, string>> = {
  en: {
    // Menu bar, dock, windows, auth & alerts
    'brand.caption': 'Your world, connected.',
    'nav.closeAll': 'Close all',
    'nav.logout': 'Log out',
    'nav.loggingOut': 'Logging out…',
    'nav.apps': 'Apps',
    'nav.music': 'Music',
    'nav.hideMusic': 'Hide music',
    'nav.applications': 'Applications',
    'app.account': 'Account',
    'app.stats': 'Global Statistics',
    'app.leaderboards': 'Leaderboard Tables',
    'app.profile': 'Players',
    'app.casino': 'Minigames',
    'app.market': 'Marketplace',
    'app.chat': 'Chat',
    'app.chatWindow': 'Server Chat',
    'app.reports': 'Reports',
    'app.map': 'Live Map',
    'app.mapWindow': 'Live World Map',
    'app.clan': 'Clans',
    'app.clanWindow': 'Clans & Factions',
    'app.player': 'Player Controls',
    'app.admin': 'Admin Panel',
    'app.guide': 'Guide',
    'app.guideWindow': 'Server Guide',
    'app.settings': 'Settings',

    'account.welcomeTitle': 'Welcome to your account',
    'account.identityTitle': 'Your Minecraft identity',
    'account.register': 'Register',
    'account.login': 'Log in',
    'account.overview': 'Overview',
    'account.security': 'Security',
    'account.sceneTitle': 'Welcome to Oasis Aero.',
    'account.sceneBody': 'Connect your Minecraft account. Keep your next adventure close.',
    'account.sceneSecurityTitle': 'Your game password stays in the game.',
    'account.sceneSecurityBody': 'Link securely with a single-use code.',
    'account.onboardingTitle': 'New here?',
    'account.onboardingBody': 'Open the interactive guide for a 5-step setup & /help commands.',
    'account.onboardingOpen': 'Open Guide',
    'account.onboardingDismiss': 'Dismiss',

    'auth.disclaimerTitle': 'Standalone Oasis Aero server account',
    'auth.disclaimerBody': 'Use a password created specifically for oasisaero.ru. Never enter your Microsoft, Mojang, or email inbox password here. Oasis Aero is an independent community server and is not affiliated with Mojang AB or Microsoft.',
    'auth.loginTitle': 'Log in to Oasis Aero',
    'auth.loginSub': 'Sign in with your Oasis Aero panel account to manage your in-game profile.',
    'auth.justRegistered': 'Account created. Log in to link your in-game character with a one-time /link code.',
    'auth.identifierLabel': 'Oasis Aero login or email',
    'auth.passwordLabel': 'Oasis Aero panel password',
    'auth.passwordHint': 'Only your oasisaero.ru panel password — never your Microsoft/Mojang password.',
    'auth.loginBtn': 'Log in',
    'auth.loggingInBtn': 'Logging in…',
    'auth.forgotLink': 'Forgot password?',
    'auth.noAccount': 'No Oasis Aero account yet?',
    'auth.registerLink': 'Register',
    'auth.noAccountTail': ', then link your in-game character via /link.',
    'auth.errInvalidLogin': 'Those sign-in details do not match an account.',
    'auth.errGeneric': 'Something went wrong. Try again.',

    'auth.registerTitle': 'Create Oasis Aero account',
    'auth.registerSub': 'Confirm your email with a 6-digit code (valid for 15 minutes), then link your character in game via /link.',
    'auth.nicknameLabel': 'Displayed nickname',
    'auth.loginFieldLabel': 'Oasis Aero login',
    'auth.loginFieldHint': 'Letters, digits, and _ ! @',
    'auth.emailLabel': 'Email address',
    'auth.newPasswordLabel': 'Create Oasis Aero password',
    'auth.newPasswordHint': 'At least 6 characters. Create a unique password for this server panel.',
    'auth.repeatPasswordLabel': 'Repeat password',
    'auth.sendCodeBtn': 'Send confirmation code',
    'auth.sendingCodeBtn': 'Sending confirmation…',
    'auth.alreadyRegistered': 'Already have an Oasis Aero account?',
    'auth.confirmEmailTitle': 'Confirm your email',
    'auth.confirmEmailSub': 'Enter the six-digit code sent to {email}. Your Oasis Aero account is created after confirmation.',
    'auth.confirmCodeLabel': 'Confirmation code',
    'auth.confirmBtn': 'Confirm email & create account',
    'auth.pleaseWait': 'Please wait…',
    'auth.resendIn': 'Resend code in {seconds}s',
    'auth.resendBtn': 'Resend code',
    'auth.changeDetailsBtn': 'Change registration details',

    'auth.forgotTitle': 'Recover Oasis Aero password',
    'auth.forgotSub': 'Enter your Oasis Aero email or login to receive a six-digit recovery code.',
    'auth.sendRecoveryBtn': 'Send code',
    'auth.sendingRecoveryBtn': 'Sending code…',
    'auth.backToLogin': 'Back to log in',

    'alerts.badge': '{count} Alerts',
    'alerts.badgeSingle': '1 Alert',
    'alerts.dismiss': 'Dismiss',
    'alerts.copyCoords': 'Copy coords',
    'alerts.copied': 'Copied!',
    'alerts.showOnMap': 'Show on Map',
    'alerts.openPlayer': 'View in Player Controls →',

    'settings.title': 'Settings',
    'settings.subtitle': 'Make this desktop yours.',
    'settings.language': 'Language',
    'settings.languageDesc': 'Choose the display language for the website interface.',
    'settings.languageLabel': 'Display language',
    'settings.appearance': 'Appearance',
    'settings.appearanceDesc': 'Choose a theme for the website. System follows your device’s appearance.',
    'settings.performance': 'Performance',
    'settings.performanceDesc': 'Optimize for gaming while Minecraft is running by pausing live WebGL shaders and disabling heavy blurs.',
    'settings.sound': 'Sound',
    'settings.soundDesc': 'Small interface sounds for windows, buttons, and confirmations. The music player beside the dock keeps its own volume.',
    'settings.footnote': 'Your choices are saved automatically in this browser.',

    // Window footers
    'footer.account.0': 'Oasis Aero',
    'footer.account.1': 'No game passwords shared',
    'footer.settings.0': 'Website preferences',
    'footer.settings.1': 'Saved on this device',
    'footer.stats.0': 'Server-measured activity',
    'footer.stats.1': 'No invented numbers',
    'footer.player.0': 'Minecraft player',
    'footer.player.1': 'Statistics, inventory & skin',
    'footer.casino.0': 'Server Mini Games',
    'footer.casino.1': 'Play and test your luck',
    'footer.marketplace.0': 'Player marketplace',
    'footer.marketplace.1': 'Items held by the server',
    'footer.admin.0': 'Administration Center',
    'footer.admin.1': 'Privileged operator controls',
    'footer.chat.0': 'Server Chat',
    'footer.chat.1': 'Direct messages, groups & realm bridge',
    'footer.map.0': 'Live World Map',
    'footer.map.1': '2000×2000 Core Terrain Radar',
    'footer.clan.0': 'Clans & Factions',
    'footer.clan.1': 'Alliances, treasury & joint private defense',
    'footer.leaderboards.0': 'Leaderboard Tables',
    'footer.leaderboards.1': 'Top server player rankings & statistics',
    'footer.reports.0': 'Player & Bug Reports',
    'footer.reports.1': '/report in game, this window on the web',
    'footer.profile.0': 'Player Profile',
    'footer.profile.1': 'Stats, presence & direct actions',
    'footer.guide.0': 'Server Guide',
    'footer.guide.1': 'Interactive newcomer onboarding & commands',

    // PlayerApp tabs
    'player.tab.statistics': 'Statistics',
    'player.tab.inventory': 'Inventory',
    'player.tab.privates': 'Privates',
    'player.tab.mail': 'Mail',
    'player.tab.skin': 'Skin',

    // Guide page
    'guide.title': 'Newcomer Interactive Guide',
    'guide.subtitle': 'Follow the 5 steps below or type /help in Minecraft for interactive chat commands.',
    'guide.progress': '{done} / {total} completed ({percent}%)',
    'guide.reset': 'Reset checklist',
    'guide.commandsTitle': 'In-Game Command Reference ({count} categories)',
    'guide.commandsSubtitle': 'Click any command to copy it to your clipboard, or type /help inside Minecraft.',
    'guide.cat.all': 'All commands',
    'guide.cat.basics': 'Basics',
    'guide.cat.privates': 'Privates',
    'guide.cat.economy': 'Economy',
    'guide.cat.clans': 'Clans',
    'guide.cat.chat': 'Chat & HUD',
    'guide.copy': 'Copy',
    'guide.copied': 'Copied!',
    'guide.status.linked': 'Linked',
    'guide.status.done': 'Done',
    'guide.status.markDone': 'Mark done',

    // Marketplace
    'market.title': 'Marketplace',
    'market.subtitle': 'Trade items with other players for coins. Every listing is backed by items the game server has received.',
    'market.searchLabel': 'Find items or sellers',
    'market.searchPlaceholder': 'Search Marketplace',
    'market.tab.browse': 'Browse',
    'market.tab.mine': 'My listings',
    'market.tab.history': 'Balance history',
    'market.cat.all': 'All items',
    'market.cat.fuel': 'Fuel & Cores',
    'market.cat.tools': 'Tools',
    'market.cat.armor': 'Armor',
    'market.cat.blocks': 'Resources',
    'market.cat.other': 'Other',
    'market.sortLabel': 'Sort:',
    'market.sort.newest': 'Newest first',
    'market.sort.price_asc': 'Cheapest first',
    'market.sort.price_desc': 'Most expensive',
    'market.historyTitle': 'Recent Balance History',
    'market.historySubtitle': 'Latest pocket and Web Bank transactions across your linked accounts.',
    'market.historyAll': 'All ledgers',
    'market.historyPocket': 'Pocket',
    'market.historyBank': 'Web Bank',
    'market.historyRefresh': 'Refresh',
    'market.historyRefreshing': 'Refreshing…',

    // Privates
    'privates.title': 'Private Territory Cores',
    'privates.subtitle': 'Manage private zones, boundaries, and fuel levels for {username}.',
    'privates.clustersTitle': 'Multi-Core Clusters ({count})',
    'privates.clustersHint': 'Place 2 or 3 Protection Cores close together to merge them into one shared-fuel zone.',
    'privates.membersLabel': 'Members:',
    'privates.membersNone': 'None (Owner only)',
    'privates.addMemberPlaceholder': 'Add trusted player…',
    'privates.addMemberBtn': 'Add',
    'privates.addingMemberBtn': 'Adding…',
    'privates.copyCoords': 'Copy coords',
    'privates.copiedCoords': 'Copied coords!',
    'privates.showOnMap': 'Show on Map',

    // Map
    'map.view': 'View:',
    'map.camera': 'Camera:',
    'map.perspective': 'Perspective',
    'map.free': 'Free-Flight',
    'map.centerSpawn': 'Center Spawn',
    'map.refresh': 'Refresh',
    'map.fullWindow': 'Full Window',

    // Inventory
    'inv.title': 'Inventory',
    'inv.subtitle': 'Live equipment and backpack snapshot for {username}.',
    'inv.lastSeen': 'Synced {time}',
    'inv.awaitingSync': 'Waiting for in-game snapshot',
    'inv.occupiedSlots': '{used} / {total} slots',
    'inv.totalItems': '{count} items',
    'inv.equippedBadge': 'Armor & Hand: {count}/5',
    'inv.refresh': 'Refresh',
    'inv.searchPlaceholder': 'Filter items or enchantments…',
    'inv.clearFilter': 'Clear',
    'inv.filter.all': 'All',
    'inv.filter.gear': 'Gear & Tools',
    'inv.filter.enchanted': 'Enchanted',
    'inv.filter.damaged': 'Worn',
    'inv.section.equipment': 'Armor & Off-Hand',
    'inv.section.equipmentMeta': '5 loadout slots',
    'inv.section.main': 'Main Storage',
    'inv.section.mainMeta': '27 slots · 3×9',
    'inv.section.hotbar': 'Quick Hotbar',
    'inv.section.hotbarMeta': 'Slots 1–9',
    'inv.armor.helmet': 'Helmet',
    'inv.armor.chestplate': 'Chestplate',
    'inv.armor.leggings': 'Leggings',
    'inv.armor.boots': 'Boots',
    'inv.armor.offhand': 'Off hand',
    'inv.slotTag.hotbar': 'Hotbar #{num}',
    'inv.slotTag.storage': 'Backpack #{num}',
    'inv.inspector.emptyTitle': 'Select a slot to inspect or transfer',
    'inv.inspector.emptyBody':
      'Click any item tile to inspect durability and enchantments, list it on the Marketplace with a live commission quote, or send an offline Mail Parcel.',
    'inv.inspector.durability': 'Durability',
    'inv.inspector.stackSize': 'Stack quantity',
    'inv.inspector.enchantments': 'Enchantments',
    'inv.inspector.summaryTitle': 'Snapshot overview',
    'inv.inspector.summaryUsed': 'Occupied slots',
    'inv.inspector.summaryEnchanted': 'Enchanted gear',
    'inv.inspector.summaryWorn': 'Needs repair',
    'inv.tab.market': 'Sell on Marketplace',
    'inv.tab.parcel': 'Send Mail Parcel',
    'inv.market.hint':
      'Items leave {username}’s inventory once the game server confirms the transfer. Cancel anytime on Marketplace to return unsold items.',
    'inv.market.qty': 'Quantity',
    'inv.market.unitPrice': 'Unit price (coins)',
    'inv.market.lotPrice': 'Whole-lot price (coins)',
    'inv.market.optional': 'Optional',
    'inv.market.priceHint': 'Set unit price, whole-lot price, or both for a bulk discount.',
    'inv.market.commission': 'Seller commission: {rate}% (charged only when sold)',
    'inv.market.unitProceeds': 'Unit sale net: {proceeds} coins (fee {fee})',
    'inv.market.lotProceeds': 'Whole-lot net: {proceeds} coins (fee {fee})',
    'inv.market.submit': 'List on Marketplace',
    'inv.market.submitting': 'Sending…',
    'inv.parcel.hint':
      'Deliver directly to any player, online or offline. They receive it via /mail claim or in the Mail tab.',
    'inv.parcel.recipient': 'Recipient username',
    'inv.parcel.coins': 'Attach coins (optional)',
    'inv.parcel.note': 'Message / note (optional)',
    'inv.parcel.notePlaceholder': 'e.g. Here is that sword you needed!',
    'inv.parcel.submit': 'Send Parcel',
    'inv.parcel.submitting': 'Dispatching…',
    'inv.cancel': 'Close',
    'inv.noSnapshot':
      'The game server has not reported this player’s inventory yet. Join the server once and it refreshes automatically every few seconds.',
    'inv.loading': 'Loading player inventory…',
    'inv.retry': 'Retry',
  },
  ru: {
    // Menu bar, dock, windows, auth & alerts
    'brand.caption': 'Твой мир на связи.',
    'nav.closeAll': 'Закрыть все',
    'nav.logout': 'Выйти',
    'nav.loggingOut': 'Выход…',
    'nav.apps': 'Приложения',
    'nav.music': 'Музыка',
    'nav.hideMusic': 'Скрыть музыку',
    'nav.applications': 'Приложения',
    'app.account': 'Аккаунт',
    'app.stats': 'Статистика',
    'app.leaderboards': 'Рейтинги',
    'app.profile': 'Игроки',
    'app.casino': 'Мини-игры',
    'app.market': 'Маркетплейс',
    'app.chat': 'Чат',
    'app.chatWindow': 'Чат сервера',
    'app.reports': 'Репорты',
    'app.map': 'Карта',
    'app.mapWindow': 'Живая карта мира',
    'app.clan': 'Кланы',
    'app.clanWindow': 'Кланы и фракции',
    'app.player': 'Управление игроком',
    'app.admin': 'Админ-панель',
    'app.guide': 'Гайд',
    'app.guideWindow': 'Гайд по серверу',
    'app.settings': 'Настройки',

    'account.welcomeTitle': 'Добро пожаловать в аккаунт',
    'account.identityTitle': 'Ваш профиль Minecraft',
    'account.register': 'Регистрация',
    'account.login': 'Вход',
    'account.overview': 'Обзор',
    'account.security': 'Безопасность',
    'account.sceneTitle': 'Добро пожаловать в Oasis Aero.',
    'account.sceneBody': 'Привяжите аккаунт Minecraft и управляйте своим миром прямо с сайта.',
    'account.sceneSecurityTitle': 'Пароль от игры остаётся только в игре.',
    'account.sceneSecurityBody': 'Безопасная привязка по одноразовому коду.',
    'account.onboardingTitle': 'Впервые здесь?',
    'account.onboardingBody': 'Откройте интерактивный гайд: 5 шагов старта и команды /help.',
    'account.onboardingOpen': 'Открыть гайд',
    'account.onboardingDismiss': 'Скрыть',

    'auth.disclaimerTitle': 'Автономный аккаунт сервера Oasis Aero',
    'auth.disclaimerBody': 'Используйте отдельный пароль, созданный специально для панели oasisaero.ru. Никогда не вводите здесь пароль от Microsoft, Mojang или вашей почты. Oasis Aero — независимый игровой сервер и не связан с Mojang AB или Microsoft.',
    'auth.loginTitle': 'Вход в Oasis Aero',
    'auth.loginSub': 'Войдите в аккаунт веб-панели Oasis Aero для управления игровым профилем.',
    'auth.justRegistered': 'Аккаунт создан. Войдите, чтобы привязать персонажа одноразовым кодом /link.',
    'auth.identifierLabel': 'Логин или email Oasis Aero',
    'auth.passwordLabel': 'Пароль панели Oasis Aero',
    'auth.passwordHint': 'Только пароль от сайта oasisaero.ru — мы никогда не запрашиваем пароль Microsoft/Mojang.',
    'auth.loginBtn': 'Войти',
    'auth.loggingInBtn': 'Вход…',
    'auth.forgotLink': 'Забыли пароль?',
    'auth.noAccount': 'Ещё нет аккаунта Oasis Aero?',
    'auth.registerLink': 'Зарегистрируйтесь',
    'auth.noAccountTail': ', а затем привяжите персонажа командой /link в игре.',
    'auth.errInvalidLogin': 'Неверный логин/email или пароль.',
    'auth.errGeneric': 'Что-то пошло не так. Попробуйте ещё раз.',

    'auth.registerTitle': 'Регистрация в Oasis Aero',
    'auth.registerSub': 'Подтвердите почту 6-значным кодом (действует 15 минут), а затем привяжите персонажа в игре командой /link.',
    'auth.nicknameLabel': 'Отображаемый никнейм',
    'auth.loginFieldLabel': 'Логин на сайте Oasis Aero',
    'auth.loginFieldHint': 'Латинские буквы, цифры и символы _ ! @',
    'auth.emailLabel': 'Электронная почта',
    'auth.newPasswordLabel': 'Придумайте пароль для Oasis Aero',
    'auth.newPasswordHint': 'Минимум 6 символов. Используйте уникальный пароль специально для этого сайта.',
    'auth.repeatPasswordLabel': 'Повторите пароль',
    'auth.sendCodeBtn': 'Отправить код подтверждения',
    'auth.sendingCodeBtn': 'Отправка кода…',
    'auth.alreadyRegistered': 'Уже есть аккаунт Oasis Aero?',
    'auth.confirmEmailTitle': 'Подтвердите почту',
    'auth.confirmEmailSub': 'Введите 6-значный код, отправленный на {email}. Аккаунт Oasis Aero будет создан после подтверждения.',
    'auth.confirmCodeLabel': 'Код подтверждения',
    'auth.confirmBtn': 'Подтвердить почту и создать аккаунт',
    'auth.pleaseWait': 'Подождите…',
    'auth.resendIn': 'Повторно через {seconds} с',
    'auth.resendBtn': 'Отправить код повторно',
    'auth.changeDetailsBtn': 'Изменить данные регистрации',

    'auth.forgotTitle': 'Восстановление пароля Oasis Aero',
    'auth.forgotSub': 'Введите email или логин аккаунта Oasis Aero, чтобы получить 6-значный код для входа и смены пароля.',
    'auth.sendRecoveryBtn': 'Отправить код',
    'auth.sendingRecoveryBtn': 'Отправка…',
    'auth.backToLogin': 'Назад ко входу',

    'alerts.badge': 'Уведомления: {count}',
    'alerts.badgeSingle': '1 тревога',
    'alerts.dismiss': 'Закрыть',
    'alerts.copyCoords': 'Копир. коорд.',
    'alerts.copied': 'Скопировано!',
    'alerts.showOnMap': 'На карте',
    'alerts.openPlayer': 'Открыть в управлении →',

    'settings.title': 'Настройки',
    'settings.subtitle': 'Настройте рабочий стол под себя.',
    'settings.language': 'Язык',
    'settings.languageDesc': 'Выберите язык интерфейса сайта.',
    'settings.languageLabel': 'Язык интерфейса',
    'settings.appearance': 'Оформление',
    'settings.appearanceDesc': 'Выберите тему сайта. Системная повторяет настройки вашего устройства.',
    'settings.performance': 'Производительность',
    'settings.performanceDesc': 'Оптимизация для игры: отключает тяжёлые WebGL-шейдеры и размытие, пока вы в Minecraft.',
    'settings.sound': 'Звук',
    'settings.soundDesc': 'Тихие звуки интерфейса для окон, кнопок и уведомлений. У плеера отдельная громкость.',
    'settings.footnote': 'Настройки сохраняются автоматически в этом браузере.',

    // Window footers
    'footer.account.0': 'Oasis Aero',
    'footer.account.1': 'Игровой пароль не передаётся',
    'footer.settings.0': 'Параметры сайта',
    'footer.settings.1': 'Сохранено на этом устройстве',
    'footer.stats.0': 'Статистика с сервера',
    'footer.stats.1': 'Только реальные данные',
    'footer.player.0': 'Игрок Minecraft',
    'footer.player.1': 'Статистика, инвентарь и скин',
    'footer.casino.0': 'Мини-игры сервера',
    'footer.casino.1': 'Испытайте удачу',
    'footer.marketplace.0': 'Игровой маркетплейс',
    'footer.marketplace.1': 'Предметы на хранении сервера',
    'footer.admin.0': 'Панель администратора',
    'footer.admin.1': 'Инструменты модерации',
    'footer.chat.0': 'Чат сервера',
    'footer.chat.1': 'Личные сообщения, группы и связь с игрой',
    'footer.map.0': 'Живая карта мира',
    'footer.map.1': 'Радар местности 2000×2000',
    'footer.clan.0': 'Кланы и фракции',
    'footer.clan.1': 'Союзы, казна и общая оборона',
    'footer.leaderboards.0': 'Таблицы лидеров',
    'footer.leaderboards.1': 'Топ игроков сервера и рекорды',
    'footer.reports.0': 'Репорты и жалобы',
    'footer.reports.1': '/report в игре или прямо здесь',
    'footer.profile.0': 'Профиль игрока',
    'footer.profile.1': 'Статистика, онлайн и быстрые действия',
    'footer.guide.0': 'Гайд по серверу',
    'footer.guide.1': 'Интерактивный старт для новичков',

    // PlayerApp tabs
    'player.tab.statistics': 'Статистика',
    'player.tab.inventory': 'Инвентарь',
    'player.tab.privates': 'Приваты',
    'player.tab.mail': 'Почта',
    'player.tab.skin': 'Скин',

    // Guide page
    'guide.title': 'Интерактивный гайд новичка',
    'guide.subtitle': 'Выполните 5 шагов ниже или введите /help в Minecraft для интерактивного меню в чате.',
    'guide.progress': 'Выполнено: {done} / {total} ({percent}%)',
    'guide.reset': 'Сбросить чеклист',
    'guide.commandsTitle': 'Справочник команд ({count} разделов)',
    'guide.commandsSubtitle': 'Нажмите на любую команду, чтобы скопировать её, или введите /help в игре.',
    'guide.cat.all': 'Все команды',
    'guide.cat.basics': 'Основы',
    'guide.cat.privates': 'Приваты',
    'guide.cat.economy': 'Экономика',
    'guide.cat.clans': 'Кланы',
    'guide.cat.chat': 'Чат и HUD',
    'guide.copy': 'Копировать',
    'guide.copied': 'Скопировано!',
    'guide.status.linked': 'Привязано',
    'guide.status.done': 'Готово',
    'guide.status.markDone': 'Отметить',

    // Marketplace
    'market.title': 'Маркетплейс',
    'market.subtitle': 'Торгуйте предметами с игроками за монеты. Каждый лот подтверждён сервером.',
    'market.searchLabel': 'Поиск предметов или продавцов',
    'market.searchPlaceholder': 'Поиск по маркетплейсу',
    'market.tab.browse': 'Все лоты',
    'market.tab.mine': 'Мои лоты',
    'market.tab.history': 'История баланса',
    'market.cat.all': 'Все',
    'market.cat.fuel': 'Топливо и ядра',
    'market.cat.tools': 'Инструменты',
    'market.cat.armor': 'Броня',
    'market.cat.blocks': 'Ресурсы',
    'market.cat.other': 'Прочее',
    'market.sortLabel': 'Сортировка:',
    'market.sort.newest': 'Сначала новые',
    'market.sort.price_asc': 'Сначала дешёвые',
    'market.sort.price_desc': 'Сначала дорогие',
    'market.historyTitle': 'История баланса',
    'market.historySubtitle': 'Последние операции по карманному балансу и Web-банку.',
    'market.historyAll': 'Все счета',
    'market.historyPocket': 'Карман',
    'market.historyBank': 'Web-банк',
    'market.historyRefresh': 'Обновить',
    'market.historyRefreshing': 'Обновление…',

    // Privates
    'privates.title': 'Ядра привата',
    'privates.subtitle': 'Управление приватными зонами, границами и топливом для {username}.',
    'privates.clustersTitle': 'Мульти-ядерные кластеры ({count})',
    'privates.clustersHint': 'Поставьте 2 или 3 ядра рядом, чтобы объединить их в одну зону с общим топливом.',
    'privates.membersLabel': 'Участники:',
    'privates.membersNone': 'Нет (только владелец)',
    'privates.addMemberPlaceholder': 'Ник доверенного игрока…',
    'privates.addMemberBtn': 'Добавить',
    'privates.addingMemberBtn': 'Добавление…',
    'privates.copyCoords': 'Копир. коорд.',
    'privates.copiedCoords': 'Скопировано!',
    'privates.showOnMap': 'Показать на карте',

    // Map
    'map.view': 'Режим:',
    'map.camera': 'Камера:',
    'map.perspective': 'Перспектива',
    'map.free': 'Свободная',
    'map.centerSpawn': 'На спавн',
    'map.refresh': 'Обновить',
    'map.fullWindow': 'На весь экран',

    // Inventory
    'inv.title': 'Инвентарь',
    'inv.subtitle': 'Актуальное снаряжение и рюкзак игрока {username}.',
    'inv.lastSeen': 'Синхр.: {time}',
    'inv.awaitingSync': 'Ожидание снимка из игры',
    'inv.occupiedSlots': '{used} / {total} слотов',
    'inv.totalItems': '{count} предм.',
    'inv.equippedBadge': 'Экипировка: {count}/5',
    'inv.refresh': 'Обновить',
    'inv.searchPlaceholder': 'Поиск предмета или чар…',
    'inv.clearFilter': 'Сбросить',
    'inv.filter.all': 'Все',
    'inv.filter.gear': 'Снаряжение',
    'inv.filter.enchanted': 'С чарами',
    'inv.filter.damaged': 'С износом',
    'inv.section.equipment': 'Броня и вторая рука',
    'inv.section.equipmentMeta': '5 слотов экипировки',
    'inv.section.main': 'Основной рюкзак',
    'inv.section.mainMeta': '27 слотов · 3×9',
    'inv.section.hotbar': 'Быстрая панель',
    'inv.section.hotbarMeta': 'Слоты 1–9',
    'inv.armor.helmet': 'Шлем',
    'inv.armor.chestplate': 'Нагрудник',
    'inv.armor.leggings': 'Поножи',
    'inv.armor.boots': 'Ботинки',
    'inv.armor.offhand': 'Левая рука',
    'inv.slotTag.hotbar': 'Хотбар #{num}',
    'inv.slotTag.storage': 'Рюкзак #{num}',
    'inv.inspector.emptyTitle': 'Выберите слот для осмотра или отправки',
    'inv.inspector.emptyBody':
      'Нажмите на любую заполненную ячейку, чтобы увидеть прочность и чары, выставить лот на Маркетплейс с расчётом комиссии или отправить посылку игроку.',
    'inv.inspector.durability': 'Прочность',
    'inv.inspector.stackSize': 'В стаке',
    'inv.inspector.enchantments': 'Зачарования',
    'inv.inspector.summaryTitle': 'Сводка по рюкзаку',
    'inv.inspector.summaryUsed': 'Занято слотов',
    'inv.inspector.summaryEnchanted': 'С зачарованиями',
    'inv.inspector.summaryWorn': 'Требуют починки',
    'inv.tab.market': 'Продать на Маркете',
    'inv.tab.parcel': 'Отправить посылкой',
    'inv.market.hint':
      'Предметы спишутся из инвентаря {username} после подтверждения сервером. Отмените лот на Маркетплейсе, чтобы вернуть остаток.',
    'inv.market.qty': 'Количество',
    'inv.market.unitPrice': 'Цена за 1 шт. (монеты)',
    'inv.market.lotPrice': 'Цена за весь лот (монеты)',
    'inv.market.optional': 'Необязательно',
    'inv.market.priceHint': 'Укажите цену за штуку, за весь лот или обе сразу (для скидки за опт).',
    'inv.market.commission': 'Комиссия: {rate}% (взимается только при продаже)',
    'inv.market.unitProceeds': 'Чистыми поштучно: {proceeds} монет (комиссия {fee})',
    'inv.market.lotProceeds': 'Чистыми за лот: {proceeds} монет (комиссия {fee})',
    'inv.market.submit': 'Выставить на Маркетплейс',
    'inv.market.submitting': 'Отправка…',
    'inv.parcel.hint':
      'Доставка любому игроку (онлайн или офлайн). Получатель заберёт предмет через /mail claim или во вкладке «Почта».',
    'inv.parcel.recipient': 'Ник получателя',
    'inv.parcel.coins': 'Приложить монеты (опц.)',
    'inv.parcel.note': 'Сообщение к посылке (опц.)',
    'inv.parcel.notePlaceholder': 'Напр.: Держи кирку для шахты!',
    'inv.parcel.submit': 'Отправить посылку',
    'inv.parcel.submitting': 'Отправка…',
    'inv.cancel': 'Закрыть',
    'inv.noSnapshot':
      'Игровой сервер ещё не прислал снимок инвентаря. Зайдите на сервер — синхронизация включается автоматически каждые несколько секунд.',
    'inv.loading': 'Загрузка инвентаря игрока…',
    'inv.retry': 'Повторить',
  },
}

export function parseLocale(raw: unknown): Locale | null {
  if (raw === 'ru' || raw === 'en') return raw
  return null
}

export function detectDefaultLocale(navLang?: string): Locale {
  if (navLang && navLang.toLowerCase().startsWith('en')) {
    return 'en'
  }
  return 'ru'
}

export function readLocale(
  storage?: Pick<Storage, 'getItem'> | null,
  navLang?: string,
): Locale {
  try {
    const store = storage ?? (typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null)
    if (store) {
      const saved = parseLocale(store.getItem(LOCALE_STORAGE_KEY))
      if (saved) return saved
    }
  } catch {
    // ignore storage errors
  }
  const detected = navLang ?? (typeof globalThis.navigator !== 'undefined' ? globalThis.navigator.language : undefined)
  return detectDefaultLocale(detected)
}

export function writeLocale(locale: Locale, storage?: Pick<Storage, 'setItem'> | null): void {
  try {
    const store = storage ?? (typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null)
    if (!store) return
    store.setItem(LOCALE_STORAGE_KEY, locale)
  } catch {
    // ignore storage errors
  }
}

export function translate(
  locale: Locale,
  key: string,
  vars?: Record<string, string | number>,
): string {
  const raw = TRANSLATIONS[locale]?.[key] ?? TRANSLATIONS.en[key] ?? key
  if (!vars) return raw
  return raw.replace(/\{([a-zA-Z0-9_]+)\}/g, (_, name: string) =>
    name in vars ? String(vars[name]) : `{${name}}`,
  )
}

let currentLocale: Locale = readLocale()
const listeners = new Set<() => void>()
let storageBound = false

function ensureStorageListener() {
  if (storageBound || typeof window === 'undefined') return
  storageBound = true
  window.addEventListener('storage', (event) => {
    if (event.key === LOCALE_STORAGE_KEY || event.key === null) {
      const next = readLocale()
      if (next !== currentLocale) {
        currentLocale = next
        if (typeof document !== 'undefined') {
          document.documentElement.lang = next
        }
        for (const fn of listeners) fn()
      }
    }
  })
}

export function getAppLocale(): Locale {
  return currentLocale
}

export function setAppLocale(next: Locale): void {
  currentLocale = next
  writeLocale(next)
  if (typeof document !== 'undefined') {
    document.documentElement.lang = next
  }
  for (const fn of listeners) fn()
}

export function subscribeLocale(listener: () => void): () => void {
  ensureStorageListener()
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
