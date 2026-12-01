-- Persistent Falling Pickaxe miss streak for 7-miss pity guarantee (8th spin guarantees a pickaxe).
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS minefall_miss_streak INTEGER NOT NULL DEFAULT 0
  CHECK (minefall_miss_streak >= 0);
