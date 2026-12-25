package dev.mcpanel.linkbridge;



record LocalizedHoloSpec(
        double x, double y, double z, float yaw, float pitch,
        float scale, boolean shadow, org.bukkit.entity.Display.Billboard billboard,
        String ruMini, String enMini) {}
