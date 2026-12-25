package dev.mcpanel.linkbridge;

import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.TranslatableComponent;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;

/** The role stands before the name; what the player typed is never read as formatting. */
final class ChatRoleTest {
    static void run() {
        Component name = Component.text("Player_1"), message = Component.text("<red>hi");
        for (String animation : new String[] {"none", "flow", "pulse", "rainbow"}) {
            Component line = Chat.withRole(new PlayerPrefixInfo("[OWNER]", "#ff0000", "#0000ff", animation, 1), name, message, 1234L);
            String role = PlainTextComponentSerializer.plainText().serialize(line.children().get(0));
            TranslatableComponent chat = (TranslatableComponent) line.children().get(2);
            if (!role.equals("[OWNER]") || !chat.key().equals("chat.type.text")
                || !chat.arguments().get(0).asComponent().equals(name) || !chat.arguments().get(1).asComponent().equals(message)) {
                throw new AssertionError("chat line with a role (" + animation + "): " + line);
            }
        }
    }
}
