use super::*;

#[test]
fn the_egui_pointer_shapes_become_the_winit_ones() {
    use winit::window::CursorIcon as Winit;
    assert_eq!(
        winit_cursor(egui::CursorIcon::Default),
        Some(Winit::Default)
    );
    assert_eq!(winit_cursor(egui::CursorIcon::Text), Some(Winit::Text));
    assert_eq!(
        winit_cursor(egui::CursorIcon::PointingHand),
        Some(Winit::Pointer)
    );
    assert_eq!(
        winit_cursor(egui::CursorIcon::ResizeHorizontal),
        Some(Winit::EwResize)
    );
    assert_eq!(winit_cursor(egui::CursorIcon::None), None);
}

#[test]
fn opened_links_are_taken_and_the_other_commands_kept() {
    let mut output = egui::PlatformOutput {
        commands: vec![
            egui::OutputCommand::CopyText("text".to_owned()),
            egui::OutputCommand::OpenUrl(egui::OpenUrl::same_tab("themes.md")),
            egui::OutputCommand::OpenUrl(egui::OpenUrl::new_tab("https://toml.io")),
        ],
        ..Default::default()
    };
    assert_eq!(take_links(&mut output), ["themes.md", "https://toml.io"]);
    assert_eq!(
        output.commands,
        [egui::OutputCommand::CopyText("text".to_owned())]
    );
}

#[test]
fn the_frame_is_laid_out_in_its_area_in_points() {
    let area = Rect {
        x: 0.0,
        y: 60.0,
        width: 2000.0,
        height: 1140.0,
    };
    let rect = rect_in_points(area, 2.0);
    assert_eq!(rect.min, egui::pos2(0.0, 30.0));
    assert_eq!(rect.size(), egui::vec2(1000.0, 570.0));
    assert_eq!(rect_in_points(area, 1.0).min, egui::pos2(0.0, 60.0));
}

#[test]
fn recoloring_draws_the_layer_with_the_given_colors() {
    let ctx = egui::Context::default();
    let palette = Palette {
        background: alacritty_terminal::vte::ansi::Rgb {
            r: 250,
            g: 250,
            b: 240,
        },
        ..Palette::default()
    };
    recolor(&ctx, &palette);
    assert_eq!(ctx.theme(), egui::Theme::Light);
    assert_eq!(
        ctx.style_of(egui::Theme::Light).visuals,
        visuals::visuals(&palette)
    );
}
