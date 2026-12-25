package dev.mcpanel.linkbridge;



record AdminOnlinePlayerDto(
    String uuid,
    String username,
    int ping,
    String world,
    int x,
    int y,
    int z,
    double health,
    boolean is_muted
) {}
