-- Migration 0038: Expand Starter Journey to 36 quests and Daily Contracts to 7 kinds
ALTER TABLE economy_contracts DROP CONSTRAINT IF EXISTS economy_contracts_kind_check;
ALTER TABLE economy_contracts ADD CONSTRAINT economy_contracts_kind_check
    CHECK (kind = ANY (ARRAY[
        'hunting'::text,
        'fishing'::text,
        'farming'::text,
        'mining'::text,
        'lumberjack'::text,
        'smelting'::text,
        'ranching'::text,
        'starter_wood'::text,
        'starter_bed'::text,
        'starter_iron'::text,
        'starter_private'::text,
        'starter_05'::text,
        'starter_06'::text,
        'starter_07'::text,
        'starter_08'::text,
        'starter_09'::text,
        'starter_10'::text,
        'starter_11'::text,
        'starter_12'::text,
        'starter_13'::text,
        'starter_14'::text,
        'starter_15'::text,
        'starter_16'::text,
        'starter_17'::text,
        'starter_18'::text,
        'starter_19'::text,
        'starter_20'::text,
        'starter_21'::text,
        'starter_22'::text,
        'starter_23'::text,
        'starter_24'::text,
        'starter_25'::text,
        'starter_26'::text,
        'starter_27'::text,
        'starter_28'::text,
        'starter_29'::text,
        'starter_30'::text,
        'starter_31'::text,
        'starter_32'::text,
        'starter_33'::text,
        'starter_34'::text,
        'starter_35'::text,
        'starter_36'::text
    ]));

ALTER TABLE economy_players DROP CONSTRAINT IF EXISTS economy_players_starter_step_check;
ALTER TABLE economy_players ADD CONSTRAINT economy_players_starter_step_check
    CHECK (starter_step BETWEEN 1 AND 37);

UPDATE economy_players SET starter_step = 37 WHERE starter_completed = true;
