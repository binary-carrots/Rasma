use super::*;

#[test]
fn the_article_of_a_type() {
    assert_eq!(type_phrase("Gtk.Box"), "a `Gtk.Box`");
    assert_eq!(type_phrase("Adw.Bin"), "an `Adw.Bin`");
}

#[test]
fn a_long_list_of_values_is_cut_off() {
    let known = |count| (0..count).map(|n| n.to_string()).collect::<Vec<_>>();
    assert!(choices(&known(12)).ends_with("`10` or `11`"));
    assert!(choices(&known(13)).ends_with("`11` and 1 other"));
    assert!(choices(&known(14)).ends_with("`11` and 2 others"));
}
