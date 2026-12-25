package dev.mcpanel.linkbridge;

import java.util.UUID;

record PvpCombatTag(long expiresAtMs, UUID opponentUuid, String opponentName) {}
