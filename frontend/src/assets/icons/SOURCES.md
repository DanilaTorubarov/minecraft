# Vista icons

Original Windows Vista icon artwork, hosted by the Frutiger Aero Archive.
The four primary assets were selected directly by the user. Personalization was
selected from the same supplied icon catalog for the theme selector.

Catalog: https://frutigeraeroarchive.org/icons

| Local PNG | Original resource |
| --- | --- |
| vista-search-globe.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_search_globe.ico |
| vista-firewall-on.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_firewall_status_1.ico |
| vista-firewall-off.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_firewall_status_2.ico |
| vista-firewall-warning.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_firewall_status_3.ico |
| vista-personalization.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_personalization.ico |
| vista-perf-center.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_perf_center.ico |
| minigames-gamepad.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_console.ico |
| vista-get-started.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_get_started.ico |
| vista-book-3.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_book_3.ico |
| vista-collab.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_collab.ico |
| vista-marketplace.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_marketplace.ico |
| vista-messenger.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_messenger.ico |
| vista-warning.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_warning.ico |
| vista-netcenter.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_netcenter.ico |
| vista-pc-1.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_pc_1.ico |
| vista-firewall-1.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_firewall_1.ico |
| vista-sticky-notes.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_sticky_notes.ico |
| vista-movie.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_movie.ico |
| vista-pc-2.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_pc_2.ico |
| vista-sidebar-1.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_sidebar_1.ico |
| vista-accessibility.webp | https://frutigeraeroarchive.org/images/icons/windows_vista/vista_accessibility.ico |
| game-lucky-chest.webp | https://icons.iconarchive.com/icons/iconarchive/seaside/256/Treasure-Chest-icon.png |
| game-minesweeper.png | https://icons.iconarchive.com/icons/everaldo/crystal-clear/128/App-core-bomb-icon.png |
| game-minefall.webp | https://raw.githubusercontent.com/microsoft/fluentui-emoji/main/assets/Pick/3D/pick_3d.png (Microsoft Fluent UI Emoji 3D, MIT, 256×256) |
| coin.webp | https://icons.iconarchive.com/icons/hopstarter/soft-scraps/256/Coin-icon.png |
| oxygen-settings.png | https://raw.githubusercontent.com/KDE/oxygen-icons/master/128x128/categories/preferences-system.png (KDE Oxygen Icons, LGPL-3.0) |
| oxygen-profile.png | https://raw.githubusercontent.com/KDE/oxygen-icons/master/128x128/apps/preferences-desktop-user.png (KDE Oxygen Icons, LGPL-3.0) |
| oxygen-profiles-manage.png | https://raw.githubusercontent.com/KDE/oxygen-icons/master/128x128/apps/system-users.png (KDE Oxygen Icons, LGPL-3.0) |
| oxygen-notifications.png | https://raw.githubusercontent.com/KDE/oxygen-icons/master/128x128/apps/preferences-desktop-notification-bell.png (KDE Oxygen Icons, LGPL-3.0) |
| oxygen-close-all.png | https://raw.githubusercontent.com/KDE/oxygen-icons/master/48x48/actions/dialog-close.png (KDE Oxygen Icons, LGPL-3.0) |

Each PNG is the original 256×256, 32-bit RGBA PNG frame extracted byte-for-byte
from its ICO container, with no redraw, generation, resizing, or pixel changes.
The full Search Globe ICO is also used as `frontend/public/favicon.ico`.
Original artwork rights remain with their owners; archival hosting is not a license.

Usage: globe = site identity; firewall on = linked / privacy assurance; firewall
off = not linked; firewall warning = error/retry notices. Text communicates each
state explicitly; these icons do not claim to report an actual firewall status.
The Performance Center artwork marks Global Statistics; like the
Personalization icon it was selected from the same supplied Vista catalog.


## Minecraft nickname skin heads

Linked nickname apps, their menu/dock launchers, leaderboard entries, and
statistics account headings use remote avatars from [MCHeads](https://mc-heads.net/),
following its documented texture-hash and size API:
`https://mc-heads.net/avatar/<texture hash>/64`.
The image is requested directly with `referrerPolicy="no-referrer"`. MCHeads
encourages attribution but does not require it. Skin artwork rights remain with
their respective owners.

LinkBridge reports SkinsRestorer's selected texture. The panel does not guess a
Mojang identity from an offline UUID or nickname. These images do not establish
identity; client skin mods may render another skin. When no server skin is
reported yet or remote image loading fails, `PlayerHead.tsx` and `SkinPage.tsx`
fall back to the official Mojang Steve skin (`frontend/src/assets/skins/steve.png`
extracted directly from Minecraft `26.3` client assets, and
`frontend/src/assets/skins/steve-head.png` cropped from its 8×8 head + hat
layers). Mojang's skin artwork rights remain with their respective owners. Nicknames
remain visible.

The player app's Skin page loads the actual PNG from
`https://textures.minecraft.net/texture/<texture hash>` without a referrer.
`SkinFigure.tsx` draws its front and outer layer locally, respecting Classic/Slim
arms. Selected-upload previews use a local object URL. Uploaded skins are
user-provided artwork, not generated project assets. The server strips PNG
metadata before sending an unlisted image to MineSkin for signing.


## Minecraft item icons

The Inventory page draws each item with the texture the game itself uses.
LinkBridge reads the PNG straight out of the running server's own asset files —
`assets/minecraft/textures/item/<name>.png`, `…/block/<name>.png`, or
`…/item/armor/<name>.png` — and uploads it once per item key, so the picture
always matches the Minecraft version that produced the snapshot. The panel keeps
the first upload for a key and serves it as a data URL; nothing is redrawn,
generated, substituted or fetched from a third party. Mojang's texture artwork
rights remain with their owners.

Many items are assembled from a model rather than one flat PNG (heads, potions,
some blocks). When no texture file is readable for an item key, the bubble shows
the sourced `vista-sidebar-1.webp` above with the item's name; offline, unknown,
or failing icons never invent a picture. The item's name, amount, wear and
enchantments are always stated in text.

The Protection Cores, fuel crystals, Raid TNT, and Breach Charges use official Minecraft client textures extracted directly from the Mojang `26.4` client jar (`lodestone_side.png`, `raw_copper.png`, `prismarine_crystals.png`, `redstone.png`, `echo_shard.png`, `tnt.png`, and `crying_obsidian.png`). Mojang's texture artwork rights remain with their owners.

The Lucky Chest mini-game uses the official Minecraft item textures from the client assets for its marine theme (`diamond.png`, `heart_of_the_sea.png`, `trident.png`, `nautilus_shell.png`, `prismarine_crystals.png`, `prismarine_shard.png`, `pufferfish.png`, `tropical_fish.png`). Mojang's texture artwork rights remain with their owners.

The Minesweeper mini-game uses the official Minecraft textures from client assets for its mining theme (`tnt.png` block texture for mines, `iron_ingot.png`, `gold_ingot.png`, and `diamond.png` for safe treasure ores). Mojang's texture artwork rights remain with their owners.


The Minefall mini-game uses the official Minecraft tool and block textures from client assets (`wooden_pickaxe.png`, `stone_pickaxe.png`, `iron_pickaxe.png`, `golden_pickaxe.png`, `diamond_pickaxe.png`, `netherite_pickaxe.png`, `stone.png`, `deepslate.png`, `obsidian.png`, `bedrock.png`, `crafting_table_front.png`, `tnt_side.png`, `coal_ore.png`, `copper_ore.png`, `iron_ore.png`, `gold_ore.png`, `redstone_ore.png`, `lapis_ore.png`, `diamond_ore.png`, `emerald_ore.png`, `ancient_debris_side.png`). Mojang's texture artwork rights remain with their owners.

`frontend/public/mail-logo.png` is `vista-search-globe.webp` scaled to 72px. Account emails load it from the site.
