package dev.mcpanel.linkbridge;

import org.bukkit.event.entity.EntityRemoveEvent;

/** A free pickaxe is given only for one that no longer exists, or players could copy it. */
final class PickaxeReturnTest {
    static void run() {
        var gone = java.util.EnumSet.noneOf(EntityRemoveEvent.Cause.class);
        for (var cause : EntityRemoveEvent.Cause.values()) {
            if (PickaxeRules.goneForGood(cause.name())) gone.add(cause);
        }
        var expected = java.util.EnumSet.of(EntityRemoveEvent.Cause.DEATH, EntityRemoveEvent.Cause.DESPAWN,
            EntityRemoveEvent.Cause.EXPLODE, EntityRemoveEvent.Cause.OUT_OF_WORLD);
        if (!gone.equals(expected)) throw new AssertionError("a pickaxe is returned after: " + gone);
    }
}
