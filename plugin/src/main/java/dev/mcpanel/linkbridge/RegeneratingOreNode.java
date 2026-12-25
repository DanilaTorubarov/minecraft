package dev.mcpanel.linkbridge;

import org.bukkit.Material;

final class RegeneratingOreNode {
    final Material originalMaterial;
    final long regenAtMs;
    RegeneratingOreNode(Material originalMaterial, long regenAtMs) {
        this.originalMaterial = originalMaterial;
        this.regenAtMs = regenAtMs;
    }
}
