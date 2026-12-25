# Oasis Aero — Minecraft-сервер, веб-панель и боты

**Язык / Language:** [English](README.md) | **Русский**

Полноценная платформа для Minecraft-сервера: веб-панель на **Rust (Axum) + React 19 + PostgreSQL 18** за прокси **Caddy (TLS)**, игровой стек **Velocity + Purpur `26.4.1` (Java 25)** с плагинами **AuthMe** и **LinkBridge `1.18.0`**, а также боты **Discord** (`bot/`) и **Telegram** (`tg-bot/`).

Контейнер `proxy` (Caddy) завершает HTTPS и является единственным публичным веб-сервисом (порты `80`/`443`). Контейнер `app` запускает Rust API (`245` маршрутов, `migrations/0001`–`0061`, `70` таблиц PostgreSQL) и отдаёт собранный React-фронтенд (`22` страницы). База данных `db` работает на PostgreSQL 18 (том `pgdata`).

## Структура репозитория

| Путь | Описание |
| --- | --- |
| `src/` | Rust API, по файлу на раздел (`245` маршрутов) — авторизация, безопасность, привязки, статистика, инвентарь, скины, экономика, маркетплейс, приваты, кланы, чаты, почта, новости, репорты (с двусторонними ответами), миниигры, админка, внутренние API ботов |
| `migrations/` | SQL-схема (`0001_users.sql` – `0067_shared_deliveries.sql`), применяется sqlx автоматически при старте |
| `frontend/` | React 19 + Vite 8 (`22` страницы) — темы Aero Light/Dark, локализация RU/EN, Кабинет, Статистика, Инвентарь, Скин, Маркетплейс, Приваты, Кланы, Чаты, Почта, Новости, Репорты, Миниигры (`Lucky Chest`, `Minesweeper`, `Minefall`), Карта, Гайд, Админка |
| `bot/` | Discord-бот (привязка аккаунта, мост чата, синдикация новостей, уведомления, аудит, единые репорты и ответы) |
| `tg-bot/` | Telegram-бот (привязка, `/stats`, баланс, приваты, клан, почта, поиск по маркетплейсу, синдикация новостей в ТГК, мост чата, единые репорты и ответы) |
| `Dockerfile` | Мультистейдж-сборка: npm build → cargo build → минимальный runtime-образ |
| `compose.yaml` | Весь стек — `proxy`, `app`, `db`, `velocity`, `purpur`, профили `bot`/`tg-bot` и `tests` |
| `Caddyfile` | TLS, заголовки безопасности, проксирование карты BlueMap (`/map/*`), блокировка `/internal/*` |
| `mc-config/` | Шаблоны конфигов Minecraft (зеркалируются 1:1 в директорию сервера) |
| `plugin/` | Исходники Java-плагина **LinkBridge `1.18.0`**, сборка через `./scripts/build-plugin.sh` |
| `scripts/` | `mc-init.sh`, `build-plugin.sh`, `deploy.sh`, `auto-backup.sh`, `export.sh`, `simulate-economy.sh`, `trust-localhost.sh`, `gen-minecraft-names.mjs` |

`mc/` (мир, плагины, секреты и данные игроков), `target/`, `frontend/dist/`, `.plugin-build/` и `plugin/build/` не коммитятся.

## Связанная документация

- [STATE.md](STATE.md) — актуальный срез состояния проекта, проверок и деплоя.
- [AGENTS.md](AGENTS.md) — инженерные правила, архитектура, инварианты и известные ловушки.
- [DESIGN.md](DESIGN.md) и [PRODUCT.md](PRODUCT.md) — дизайн-система и продуктовые ограничения.
- [ECONOMY.md](ECONOMY.md) — экономическая модель, аудит и симуляция.
- [DEPLOYMENT.md](DEPLOYMENT.md) — CI/CD и деплой на Ubuntu.
- [EMAIL.md](EMAIL.md) — настройка SMTP и писем подтверждения/сброса пароля.

## Ключевые особенности (актуально на 2026-12-23)

### Игровой сервер (Purpur `26.4.1`, Java 25)
- **Настройки выживания (`compose.yaml` и `server.properties`)**:
  - `MODE=survival`, `FORCE_GAMEMODE=false`, `DIFFICULTY=hard`
  - `MAX_PLAYERS=50`, `ALLOW_FLIGHT=true`
  - `VIEW_DISTANCE=16`, `SIMULATION_DISTANCE=6`
  - `ENABLE_WHITELIST=true` (в `paper-global.yml` выставлено `proxies.velocity.online-mode: false` для работы оффлайн `/whitelist add`)
- **Анти-Xray**: встроенный в Paper на `26.4.1` не работает, поэтому используется пропатченный **`Orebfuscator-5.6.2-26.4.1.jar`** (`ProtocolLib` build 776) + **`MinerTrack 2.1.2.0`** (для `overworld` и `the_nether`; `mine_world` и `the_end` без обфускации).
- **Персонал и карта**: группы LuckPerms `admin` и `moder` (авто-ваниш при входе, `moder` в Spectator). В BlueMap отображение всех игроков полностью отключено (`live-player-markers: false`, все режимы игры скрыты, `player-render-limit: 0`, `skin-download: false`).
- **Античит и защита**: **GrimAC** (Bedrock-игроки через Floodgate исключены из ложных срабатываний), **Sonar AntiBot** на Velocity, **AuthMe `6.1.0-Paper`**.

### Плагин LinkBridge `1.18.0`
- **Спавн (240×240)**: защита от ломания/строек (`linkbridge.spawn.bypass`), отключение урона от падения, постоянный снег для игроков на спавне, `respawn_radius 0` на `(0, 194, 0)`, `keepInventory` и `keepLevel` (сундуки смерти `GravesSystem` не спавнятся), отключён естественный спавн мобов (стойки для брони разрешены), отталкивание на границе спавна в 30-секундном PvP-бою.
- **PvP-арена на спавне**: `(-62, 150, -46) → (-14, 170, -14)` с уведомлениями о входе/выходе в чат.
- **Портал Шрека**: зона `(-24, 157, -3) → (-19, 158, 3)` с красно-зелёными частицами и телепортом `/rtp far`.
- **Телепорты**: `/rtp` (`200–950`), `/rtp far` (`1100–4800`), `/spawn`, `/bed` — избегают приватов и построек, общий кулдаун (`10м` для RTP, `1м` для spawn/bed), `5с` ожидания на месте и блокировка в PvP-бою (30с).
- **Казино в игре**: `/casino [roulette|mines]` на спавне + ПКМ по игровым автоматам (`7 157..159 -38`, `7 157..159 -36`) и столу рулетки (`3..4 157..158 -43..-40`); для админов работает обход `Shift + ПКМ`.
- **Двуязычные голограммы и NPC**: 12 персональных `TextDisplay`-голограмм RU/EN (переключаются мгновенно по `/lang ru|en`, авто-респавн каждые 5с с предзагрузкой чанков) + 5 двуязычных `FancyNpcs`.
- **Экономика и соцфункции**: `/balance`, `/sell`, `/market` (`/ah`), `/quests`, `/ps` (`/home`), `/mine`, `/minershop`, `/raid`, `/mail`, `/clan`, `/bank`, `/report`, `/scoreboard` (`/sb`), `/tell`/`/reply`, `/menu` (окно со всеми функциями), `/help` (гайд по темам), `/lang`, `/inspect`.

### Веб-панель и боты
- **Локализация**: полная поддержка RU/EN (по умолчанию русский), синхронизация языка между сайтом, почтой и игрой (`migrations/0043_user_locale.sql`).
- **Миниигры**: **Lucky Chest**, **Minesweeper** и **Minefall** (с общим балансом монет сервера).
- **Единые репорты и ответы (`0059_unified_reports.sql`, `0061_report_comments.sql`)**: двусторонняя переписка (`report_comments`) синхронизирована между сайтом, игрой (`/report reply <text>`), Discord-ботом (`bot/`) и Telegram-ботом (`tg-bot/`).
- **Лента новостей и синдикация (`0060_news_posts.sql`)**: окно новостей (`NewsPage.tsx`, `AdminNewsTab.tsx`) с Markdown-разметкой, категориями (`update`/`event`/`maintenance`/`announcement`), закреплением, изображениями и автопубликацией в Discord (`DISCORD_CHANNEL_NEWS_ID`) и отдельный Telegram-канал (`TELEGRAM_NEWS_CHANNEL_ID`).
- **Журнал для админов**: входы, покупки, сделки, действия кланов и модерации, ошибки, лаги и результаты бэкапов пишутся с категорией и уровнем. Смотреть: Админка → Безопасность (фильтр по категории или «Только проблемы»), Discord (`DISCORD_CHANNEL_MOD_LOG_ID`, отдельная ветка на категорию) или Telegram (`TELEGRAM_LOG_CHAT_ID` получает всё; без него владельцам приходят только предупреждения и ошибки; команда `/logs [problems|категория]`). Держите эти чаты закрытыми: в записях есть IP-адреса.
- **Личные сообщения остаются на сайте и в игре.** В Discord и Telegram пересылается только общий чат.
- **Экономика и гайд**: цены на приваты снижены до **`400 / 12 000 / 30 000`** монет (~2 недели на новое ядро), цены на рейды — **`10 000`** (Пробивной заряд) и **`4 000`** (Рейд-TNT) (~10–20 дней на рейд). Полностью обновлены гайд на сайте (`GuidePage.tsx`: первые шаги, темы и все команды) и `/help` в игре (`start|money|travel|privates|mine|market|spawn|raids|clans|chat|settings`). Команда `/menu` открывает одно окно со всеми функциями.
- **Обновлённый UI Oasis Aero**: переработаны просмотр инвентаря в админке и стеклянные ячейки, меню «Аккаунт» (`CabinetPage`) и «Безопасность» (`SecurityPage`).
- **Логи плагинов**: отключены апдейтеры `GrimAC` (`check-for-updates: false`) и `ProtocolLib` (`notify: false`).

## Быстрый старт

1. Войдите в Docker Hardened Images (для продакшн-стека):
   ```sh
   docker login dhi.io
   ```
2. Скопируйте файл переменных окружения и задайте свои пароли:
   ```sh
   cp -n .env.docker.example .env.docker
   ```
3. Сгенерируйте секреты Minecraft (`VELOCITY_SECRET`, `LINK_SERVICE_TOKEN`):
   ```sh
   ./scripts/mc-init.sh
   ```
4. Запустите стек:
   ```sh
   docker compose --env-file .env.docker up --build -d
   docker compose --env-file .env.docker ps
   ```
5. Только веб-панель (без Minecraft):
   ```sh
   docker compose --env-file .env.docker up --build -d app proxy
   ```
6. На macOS для доверия локальному сертификату Caddy:
   ```sh
   ./scripts/trust-localhost.sh
   ```

## Бекапы и эталонный снимок запуска

- Боевые бекапы на сервере `46.138.249.160` хранятся на HDD `/mnt/hdd250_back-1/backups` (`/dev/sdb1`, симлинк `/home/cyclicoff/backups`).
- Каждый запуск пишет результат в журнал админов, при сбое владельцы получают сообщение. Локальная история: миры — 14 дневных и 4 недельных копии, базы — 30 дневных и 12 недельных. Разовые шаги на сервере описаны в `DEPLOYMENT.md`.
- Чистый эталонный снимок для запуска **25 декабря в 18:30**: `/mnt/hdd250_back-1/release-25dec/` (`db-clean.dump`, `world/`, `luckperms-h2-v2.mv.db`), `restic`-снимок `036144c4` (тег `release-clean-25dec`) и архив на Google Диске `gdrive:oasis-backups/release-25dec.tar.gz` (`4.0G`, проверен `gzip -t`).

## Повседневные команды

```sh
# Тесты бэкенда (профиль tests)
docker compose --env-file .env.docker run --rm tests

# Быстрая проверка компиляции Rust (без БД)
cargo check --tests

# Сборка плагина LinkBridge (устанавливает jar в mc/purpur/plugins/)
./scripts/build-plugin.sh

# Логи и консоль Purpur (всегда с -u 1000)
docker logs -f --tail 100 minecraft-purpur-1
docker exec -u 1000 minecraft-purpur-1 mc-send-to-console "list"

# Подключение к PostgreSQL
docker compose --env-file .env.docker exec db psql -U postgres -d project_db

# Остановить контейнеры (НЕ используйте -v — удалит том БД!)
docker compose --env-file .env.docker down
```

Полный справочник по HTTPS, rate limiting, линковке аккаунтов, экономике, симуляции и переносу сервера находится в английской версии: [README.md](README.md).
