package dev.mcpanel.linkbridge;



/** The server's log stream, formatted as the console terminal shows it. */
final class AdminConsoleAppender
    extends org.apache.logging.log4j.core.appender.AbstractAppender {
    private final LinkBridgePlugin plugin;

    AdminConsoleAppender(LinkBridgePlugin plugin) {
        super("LinkBridgeAdminConsole", null, null, false);
        this.plugin = plugin;
    }

    @Override
    public void append(org.apache.logging.log4j.core.LogEvent event) {
        if (event == null || event.getMessage() == null) return;
        String message = event.getMessage().getFormattedMessage();
        if (message == null || message.isBlank()) return;
        plugin.adminConsole.queueAdminLog("[" + event.getLevel().name() + "] " + message);
        plugin.adminConsole.captureCommandOutput(message);
    }
}
