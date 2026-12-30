#![allow(clippy::unwrap_used)]

use super::*;

fn placement(monitor: &str) -> Placement {
    Placement {
        x: 40,
        y: 60,
        monitor: Some(monitor.to_owned()),
    }
}

fn file(name: &str) -> PathBuf {
    std::env::temp_dir()
        .join(format!("graphene-geometry-{name}-{}", std::process::id()))
        .join(GEOMETRY_FILE)
}

#[test]
fn the_window_comes_back_with_its_size_and_place() {
    let file = file("saved");
    let mut geometry = Geometry::default();
    geometry.follow(
        LogicalSize::new(800, 600),
        Some(placement("DP-1")),
        false,
        false,
    );
    geometry.save(&file).unwrap();

    let loaded = Geometry::load(&file);

    assert_eq!(loaded, geometry);
    assert_eq!((loaded.state.width, loaded.state.height), (800, 600));
    assert_eq!(loaded.position(["DP-1"].into_iter()), Some((40, 60)));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn a_screen_unplugged_leaves_the_place_to_the_system() {
    let geometry = Geometry {
        placement: Some(placement("DP-2")),
        ..Geometry::default()
    };

    assert_eq!(geometry.position(["DP-1"].into_iter()), None);
}

#[test]
fn a_maximized_window_keeps_the_size_and_place_it_had() {
    let mut geometry = Geometry::default();
    geometry.follow(
        LogicalSize::new(800, 600),
        Some(placement("DP-1")),
        false,
        false,
    );

    geometry.follow(
        LogicalSize::new(1920, 1080),
        Some(placement("DP-3")),
        true,
        false,
    );

    assert!(geometry.state.maximized);
    assert_eq!((geometry.state.width, geometry.state.height), (800, 600));
    assert_eq!(geometry.placement, Some(placement("DP-1")));
}

#[test]
fn a_platform_without_positions_keeps_the_saved_one() {
    let mut geometry = Geometry {
        placement: Some(placement("DP-1")),
        ..Geometry::default()
    };

    geometry.follow(LogicalSize::new(900, 500), None, false, false);

    assert_eq!(geometry.placement, Some(placement("DP-1")));
    assert_eq!((geometry.state.width, geometry.state.height), (900, 500));
}

#[test]
fn an_unusable_file_gives_the_default() {
    let file = file("unusable");
    assert_eq!(Geometry::load(&file), Geometry::default());

    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    for text in ["nonsense", r#"{"width":0,"height":0,"maximized":false}"#] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(Geometry::load(&file), Geometry::default(), "{text}");
    }
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}
