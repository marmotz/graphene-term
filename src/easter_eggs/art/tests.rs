use super::*;

#[test]
fn art_lines_are_ascii_and_of_the_same_length() {
    let length = GRAPHENE_ART[0].len();
    assert!(GRAPHENE_ART.len() >= 6);
    for line in GRAPHENE_ART {
        assert!(line.is_ascii(), "{line:?}");
        assert_eq!(line.len(), length, "{line:?}");
    }
    assert!(GRAPHENE_ART.iter().any(|line| line.contains(r"\__/")));
    assert!(GRAPHENE_ART.iter().any(|line| line.trim() == "graphene"));
}
