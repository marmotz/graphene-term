use super::*;
use crate::renderer::chrome::tip::{TipContent, TipLayout};
use crate::renderer::chrome::toast::{self, ToastEntry, ToastLevel};
use crate::renderer::chrome::tooltip::TooltipLayout;

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

fn boxes() -> Boxes {
    let area = Rect::from_size(1000, 600);
    let measure = |text: &str| text.chars().count() as f32 * 8.0;
    let content = TipContent {
        badge: "Tip".to_owned(),
        title: "Title".to_owned(),
        text: "Text".to_owned(),
        rows: Vec::new(),
        learn_more: "More".to_owned(),
    };
    Boxes {
        banners: Vec::new(),
        tooltip: TooltipLayout::new("uri", (10.0, 10.0), area, METRICS, measure),
        key_hints: None,
        tip: TipLayout::new(&content, area, METRICS, METRICS, |_, t| measure(t)),
        toasts: toast::stack(
            &[0, 1].map(|id| ToastEntry {
                id,
                level: ToastLevel::Info,
                message: "Done",
            }),
            area,
            METRICS,
            measure,
        ),
    }
}

fn names(bubbles: &[Bubble<'_>]) -> Vec<&'static str> {
    bubbles
        .iter()
        .map(|bubble| match bubble {
            Bubble::KeyHints(_) => "keys",
            Bubble::Tip(_) => "tip",
            Bubble::Toast(_) => "toast",
            Bubble::Tooltip(_) => "tooltip",
        })
        .collect()
}

#[test]
fn the_tooltip_alone_goes_over_the_views() {
    let boxes = boxes();
    let (under, over) = bubble_order(&boxes, false);
    assert_eq!(names(&under), ["tip", "toast", "toast"]);
    assert_eq!(names(&over), ["tooltip"]);
}

#[test]
fn in_the_hint_mode_the_tip_goes_over_the_views_too() {
    let boxes = boxes();
    let (under, over) = bubble_order(&boxes, true);
    assert_eq!(names(&under), ["toast", "toast"]);
    assert_eq!(names(&over), ["tip", "tooltip"]);
}
