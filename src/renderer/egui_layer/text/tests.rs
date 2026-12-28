use super::*;

#[test]
fn a_highlight_splits_the_text_and_keeps_its_format() {
    let mut format = egui::TextFormat::simple(egui::FontId::monospace(9.0), Color32::RED);
    format.italics = true;
    let mut job = LayoutJob::default();
    job.append("Le th\u{e8}me", 5.0, format.clone());
    job.append(" clair", 0.0, format.clone());
    // Across the two sections.
    let marked = highlight(job.clone(), &[3..7, 9..12], Color32::BLUE);
    let parts: Vec<_> = marked
        .sections
        .iter()
        .map(|section| {
            let range = section.byte_range.start.0..section.byte_range.end.0;
            let found = section.format.background == Color32::BLUE;
            assert!(section.format.italics && section.format.color == Color32::RED);
            (&marked.text[range], found, section.leading_space)
        })
        .collect();
    assert_eq!(
        parts,
        [
            ("Le ", false, 5.0),
            ("th\u{e8}", true, 0.0),
            ("me", false, 0.0),
            (" cl", true, 0.0),
            ("air", false, 0.0),
        ]
    );
    assert_eq!(highlight(job.clone(), &[], Color32::BLUE), job);
}
