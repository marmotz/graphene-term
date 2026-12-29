//! ASCII drawing of graphene: its text, shown by `egui_layer::art_box`, opened from the
//! `graphene` secret of the command palette.

/// A honeycomb lattice and its name, in pure ASCII, every line of the same length.
pub const GRAPHENE_ART: &[&str] = &[
    r"   __    __    __   ",
    r"  /  \__/  \__/  \  ",
    r"  \__/  \__/  \__/  ",
    r"  /  \__/  \__/  \  ",
    r"  \__/  \__/  \__/  ",
    r"     \__/  \__/     ",
    r"                    ",
    r"      graphene      ",
];

#[cfg(test)]
mod tests;
