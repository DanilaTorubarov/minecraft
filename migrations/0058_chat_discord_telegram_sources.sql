ALTER TABLE chat_messages
    DROP CONSTRAINT IF EXISTS chat_messages_source_check;

ALTER TABLE chat_messages
    ADD CONSTRAINT chat_messages_source_check
    CHECK (source IN ('game', 'web', 'system', 'discord', 'telegram'));

DROP INDEX IF EXISTS chat_messages_pending_game;

CREATE INDEX chat_messages_pending_game
    ON chat_messages(id)
    WHERE (source IN ('web', 'discord', 'telegram') AND broadcasted_in_game = FALSE);
