use super::*;

#[test]
fn every_refused_range_is_found_from_its_first_to_its_last_character() {
    let ranges = [
        (0x061C, 0x061C),
        (0x200E, 0x200F),
        (0x202A, 0x202E),
        (0x2066, 0x2069),
        (0x00AD, 0x00AD),
        (0x034F, 0x034F),
        (0x115F, 0x1160),
        (0x17B4, 0x17B5),
        (0x180B, 0x180F),
        (0x200B, 0x200B),
        (0x2028, 0x2029),
        (0x2060, 0x2065),
        (0x206A, 0x206F),
        (0x3164, 0x3164),
        (0xFEFF, 0xFEFF),
        (0xFFA0, 0xFFA0),
        (0xFFF0, 0xFFFB),
        (0x1BCA0, 0x1BCA3),
        (0x1D173, 0x1D17A),
        (0xE0000, 0xE00FF),
        (0xE01F0, 0xE0FFF),
    ];
    for (first, last) in ranges {
        for code in [first, last] {
            let c = char::from_u32(code).expect("a character");
            assert_eq!(find(&format!("ls {c}-a")), [3], "U+{code:04X}");
            // Even between characters beyond ASCII.
            assert_eq!(find(&format!("é{c}é")), [2], "U+{code:04X}");
        }
    }
}

#[test]
fn visible_text_and_legitimate_joiners_and_selectors_are_accepted() {
    for text in [
        "ls -la\n\techo ok",
        "echo déjà vu\u{a0}\u{202f}\u{3000}",
        // A family, a heart, a burning heart and a keycap.
        "👨\u{200D}👩\u{200D}👧",
        "❤\u{FE0F}",
        "❤\u{FE0F}\u{200D}🔥",
        "1\u{FE0F}\u{20E3} #\u{FE0F}\u{20E3}",
        "葛\u{E0100}",
        // Hindi and Persian.
        "क\u{94D}\u{200D}ष",
        "می\u{200C}روم",
        // Control characters keep their own rule.
        "a\x1bb\x07",
    ] {
        assert_eq!(find(text), Vec::<usize>::new(), "{text:?}");
    }
}

#[test]
fn a_joiner_or_a_selector_out_of_context_is_refused() {
    for (text, at) in [
        ("r\u{200D}m", vec![1]),
        ("r\u{200C}m", vec![1]),
        ("é\u{200D}a", vec![2]),
        ("a\u{200C}é", vec![1]),
        ("é\u{200D}", vec![2]),
        ("\u{200D}é", vec![0]),
        ("é\u{200D}\u{200D}é", vec![2, 5]),
        ("a\u{FE0F}", vec![1]),
        ("\u{FE00}", vec![0]),
        ("a\u{E0100}", vec![1]),
        ("é\u{FE0F}\u{FE0F}", vec![5]),
        // No selector right after a joiner, so the two cannot alternate.
        ("é\u{200D}\u{FE0F}é", vec![5]),
        // Subdivision flags are made of tags.
        ("🏴\u{E0067}\u{E007F}", vec![4, 8]),
    ] {
        assert_eq!(find(text), at, "{text:?}");
    }
}

#[test]
fn refused_characters_are_revealed() {
    assert_eq!(reveal("ls -la ❤\u{FE0F}"), "ls -la ❤\u{FE0F}");
    assert_eq!(
        reveal("a\u{202E}b\n\u{200B}\u{E0041}"),
        "a<U+202E>b\n<U+200B><U+E0041>"
    );
}

#[test]
fn an_excerpt_is_one_line_cut_around_the_first_refused_character() {
    assert_eq!(excerpt("ls\n\t\u{202E}x"), "ls  <U+202E>x");
    let long = format!("{}\u{200B}{}\u{200B}", "a".repeat(100), "b".repeat(100));
    assert_eq!(
        excerpt(&long),
        format!("…{}<U+200B>{}…", "a".repeat(BEFORE), "b".repeat(AFTER - 1))
    );
    // Nothing refused: the beginning.
    assert_eq!(excerpt("ls"), "ls");
}
