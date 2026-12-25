-- One-off launch reset of the economy controller's rolling averages.
--
-- Pre-launch testing left test money in the averages that set marketplace fees,
-- minigame returns and daily quest budgets. They decay slowly, so they would
-- distort all three for weeks. This clears only those averages.
--
-- It does NOT touch balances, the coin ledger, quests, the casino pool or the
-- history of past reviews.
--
-- Run once, before launch, after a backup:
--   docker compose --env-file .env.docker exec -T db \
--     psql -v ON_ERROR_STOP=1 -U postgres -d project_db < scripts/reset-economy-averages.sql
--
-- It stops with an error, changing nothing, unless the average is clearly
-- leftover test money, so running it again later cannot wipe real data.
DO $$
DECLARE
    stored BIGINT;
    actual BIGINT;
BEGIN
    SELECT money_ema INTO STRICT stored FROM economy_policy WHERE singleton FOR UPDATE;
    SELECT (SELECT coalesce(sum(coins), 0) FROM player_stats)
         + (SELECT coalesce(sum(bank_coins), 0) FROM users)
         + (SELECT coalesce(sum(coins), 0) FROM clans)
      INTO actual;
    IF stored <= 1000000 OR stored <= actual * 10 THEN
        RAISE EXCEPTION 'Not reset: the money average (%) is plausible for the % coins that exist.', stored, actual;
    END IF;
    UPDATE economy_policy
       SET level = 0, commission_bps = 200, active_ema = 0, money_ema = 0,
           burn_ema = 0, signal = 0, signal_days = 0
     WHERE singleton;
    RAISE NOTICE 'Economy averages cleared (the money average was %, real coins %).', stored, actual;
END $$;
