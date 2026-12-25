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
