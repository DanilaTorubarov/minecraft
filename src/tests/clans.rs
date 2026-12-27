use super::*;

#[test]
fn clan_tag_and_name_validation_enforces_clean_standards() {
    assert!(is_valid_clan_tag("AERO"));
    assert!(is_valid_clan_tag("OASIS"));
    assert!(is_valid_clan_tag("GG"));
    assert!(!is_valid_clan_tag("A"));
    assert!(!is_valid_clan_tag("LONGERTAG"));
    assert!(!is_valid_clan_tag("AE RO"));
    assert!(!is_valid_clan_tag("AE-RO"));

    assert!(is_valid_clan_name("Aero Clan"));
    assert!(is_valid_clan_name("The_Defenders"));
    assert!(!is_valid_clan_name("A"));
    assert!(!is_valid_clan_name("This Clan Name Is Way Way Too Long To Be Accepted"));
    assert!(!is_valid_clan_name("Clan@Hack$"));
}

#[test]
fn clan_level_table_and_perks_scale_cleanly() {
    assert_eq!(CLAN_LEVELS.len(), 5);
    assert_eq!(clan_level_spec(1).max_members, 5);
    assert_eq!(clan_level_spec(2).max_members, 8);
    assert_eq!(clan_level_spec(3).max_members, 12);
    assert_eq!(clan_level_spec(4).max_members, 16);
    assert_eq!(clan_level_spec(5).max_members, 24);
    assert_eq!(clan_level_spec(99).level, 5);
    assert_eq!(clan_level_spec(0).level, 1);

    let next_from_1 = next_clan_level_spec(1).expect("lv2 exists");
    assert_eq!(next_from_1.level, 2);
    assert_eq!(next_from_1.xp_required, 500);
    assert_eq!(next_from_1.upgrade_cost, 5_000);
    assert!(next_clan_level_spec(5).is_none());

    // Monotonic XP, cost, member cap, discount and quest bonus.
    for w in CLAN_LEVELS.windows(2) {
        assert!(w[1].xp_required > w[0].xp_required);
        assert!(w[1].upgrade_cost > w[0].upgrade_cost);
        assert!(w[1].max_members > w[0].max_members);
        assert!(w[1].home_cooldown_secs < w[0].home_cooldown_secs);
        assert!(w[1].market_fee_discount_pct > w[0].market_fee_discount_pct);
        assert!(w[1].quest_bonus_pct > w[0].quest_bonus_pct);
    }
}

#[test]
fn clan_tag_colors_respect_unlock_levels() {
    assert!(is_valid_clan_tag_color_for_level("default", 1));
    assert!(!is_valid_clan_tag_color_for_level("aqua", 1));
    assert!(is_valid_clan_tag_color_for_level("aqua", 2));
    assert!(!is_valid_clan_tag_color_for_level("purple", 2));
    assert!(is_valid_clan_tag_color_for_level("purple", 3));
    assert!(!is_valid_clan_tag_color_for_level("grad_oasis", 3));
    assert!(is_valid_clan_tag_color_for_level("grad_oasis", 4));
    assert!(!is_valid_clan_tag_color_for_level("grad_aurora", 4));
    assert!(is_valid_clan_tag_color_for_level("grad_aurora", 5));
    assert!(!is_valid_clan_tag_color_for_level("unknown", 5));
}
