package dev.mcpanel.linkbridge;

import java.util.List;

record CommandResult(String requestId, List<String> output, boolean success) {}
