use std::collections::BTreeSet;

use crate::i18n::{ActionMsg, Direction, Lang, Msg, text};
use crate::input::keybindings::Launch;
use crate::input::{Action, ActionGroup};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::theme::tab_color::{NamedTabColor, TabColorChoice};

/// Every choice of a tab color.
pub(in crate::i18n) fn tab_color_choices() -> [TabColorChoice; 8] {
    let [red, green, yellow, blue, magenta, cyan] = NamedTabColor::ALL.map(TabColorChoice::Named);
    [
        red,
        green,
        yellow,
        blue,
        magenta,
        cyan,
        TabColorChoice::Custom,
        TabColorChoice::Default,
    ]
}

/// Every choice of a tab icon.
pub(in crate::i18n) fn tab_icon_choices() -> Vec<Option<TabIcon>> {
    TabIcon::ALL.map(Some).into_iter().chain([None]).collect()
}

/// A message of every variant, and of every value which has its own identifier: the
/// tests of `i18n` check their texts.
#[expect(clippy::too_many_lines, reason = "one sample per variant")]
pub(in crate::i18n) fn all_messages() -> Vec<ActionMsg> {
    let mut messages = vec![
        ActionMsg::ToggleAssistant,
        ActionMsg::Copy,
        ActionMsg::Paste,
        ActionMsg::ScrollPageUp,
        ActionMsg::ScrollPageDown,
        ActionMsg::ScrollLineUp,
        ActionMsg::ScrollLineDown,
        ActionMsg::MoveTabLeft,
        ActionMsg::MoveTabRight,
        ActionMsg::ScrollToTop,
        ActionMsg::ScrollToBottom,
        ActionMsg::FontSizeIncrease,
        ActionMsg::FontSizeDecrease,
        ActionMsg::FontSizeReset,
        ActionMsg::FontSizeResetAll,
        ActionMsg::PreviousBlock,
        ActionMsg::NextBlock,
        ActionMsg::SelectAllBlocks,
        ActionMsg::ClearBlockSelection,
        ActionMsg::SelectBlock,
        ActionMsg::DeselectBlock,
        ActionMsg::SelectUpToHere,
        ActionMsg::CopyCommand,
        ActionMsg::CopyOutput,
        ActionMsg::CopyBlock,
        ActionMsg::ToggleFold,
        ActionMsg::ToggleFoldAll,
        ActionMsg::OpenSearch,
        ActionMsg::Hints,
        ActionMsg::HintOpen,
        ActionMsg::HintCheck,
        ActionMsg::HintInsert,
        ActionMsg::NewTab,
        ActionMsg::CloseTab,
        ActionMsg::ClosePane,
        ActionMsg::NextTab,
        ActionMsg::PreviousTab,
        ActionMsg::SplitRight,
        ActionMsg::SplitDown,
        ActionMsg::NextPane,
        ActionMsg::PreviousPane,
        ActionMsg::ToggleZoom,
        ActionMsg::ToggleBroadcastAll,
        ActionMsg::TogglePanePrivate,
        ActionMsg::OpenHistory,
        ActionMsg::ToggleTabPrivate,
        ActionMsg::ZoomPane,
        ActionMsg::UnzoomPane,
        ActionMsg::SplitVertical,
        ActionMsg::SplitHorizontal,
        ActionMsg::Themes,
        ActionMsg::MoreThemes,
        ActionMsg::FoldBlock,
        ActionMsg::UnfoldBlock,
        ActionMsg::RerunBlock,
        ActionMsg::SshReconnect,
        ActionMsg::WatchBlock,
        ActionMsg::StopWatch,
        ActionMsg::BlockSubmenu,
        ActionMsg::DataSubmenu,
        ActionMsg::ToggleBookmark,
        ActionMsg::ToggleStructuredView,
        ActionMsg::ShowAsText,
        ActionMsg::ToggleFilter,
        ActionMsg::FilterOutput,
        ActionMsg::CopyResult,
        ActionMsg::CopyAsCommand,
        ActionMsg::CopyValue,
        ActionMsg::CopyRow,
        ActionMsg::CopySubtree,
        ActionMsg::CopyPath,
        ActionMsg::CopyAll,
        ActionMsg::CopyAllShown,
        ActionMsg::CopyAllData,
        ActionMsg::ExportData,
        ActionMsg::ExportShown,
        ActionMsg::ExportAllData,
        ActionMsg::NameBookmark,
        ActionMsg::PreviousBookmark,
        ActionMsg::NextBookmark,
        ActionMsg::ListBookmarks,
        ActionMsg::CreateTrigger,
        ActionMsg::BookmarkBlock,
        ActionMsg::RemoveBookmark,
        ActionMsg::CommandPalette,
        ActionMsg::InsertSnippet,
        ActionMsg::SnippetsPlaceholder,
        ActionMsg::BookmarksPlaceholder,
        ActionMsg::StartupPlaceholder,
        ActionMsg::RestoreLastSession,
        ActionMsg::EmptyWindow,
        ActionMsg::LayoutTag,
        ActionMsg::SnippetPopupKeys,
        ActionMsg::SnippetGlobal,
        ActionMsg::EqualisePanes,
        ActionMsg::DetachPane,
        ActionMsg::RenameTab,
        ActionMsg::TabColorMenu,
        ActionMsg::TabIconMenu,
        ActionMsg::TabColorHeading,
        ActionMsg::TabColorHint,
        ActionMsg::TabColorInvalid,
        ActionMsg::NewTabGroup,
        ActionMsg::RemoveTabFromGroup,
        ActionMsg::RenameTabGroup,
        ActionMsg::CollapseTabGroup,
        ActionMsg::ExpandTabGroup,
        ActionMsg::UngroupTabs,
        ActionMsg::TabGroupMenu,
        ActionMsg::TabGroupColorHeading,
        ActionMsg::TabGroupColorHint,
        ActionMsg::SaveAsLayout,
        ActionMsg::OpenSettings,
        ActionMsg::Quit,
        ActionMsg::QuitQuickTerminal,
        ActionMsg::RestartGraphene,
        ActionMsg::ToggleHelp,
        ActionMsg::ShowShortcuts,
        ActionMsg::ShowWelcome,
        ActionMsg::ShowOnboarding,
        ActionMsg::PaletteHelp,
        ActionMsg::PaletteRecent,
        ActionMsg::PaletteSnippets,
        ActionMsg::PaletteLaunch,
        ActionMsg::PaletteModes,
        ActionMsg::PaletteBookmarks,
        ActionMsg::PaletteHosts,
        ActionMsg::PaletteHostTab,
        ActionMsg::PaletteHostRight,
        ActionMsg::PaletteHostDown,
        ActionMsg::ConnectHost {
            host: "prod".into(),
        },
        ActionMsg::ModeResize,
        ActionMsg::ModePanes,
        ActionMsg::ModeTabs,
        ActionMsg::ModeScroll,
        ActionMsg::ModeCopy,
        ActionMsg::ExitMode,
        ActionMsg::ExportBlock,
        ActionMsg::PalettePlaceholder,
        ActionMsg::SecretAnswer,
        ActionMsg::SecretAuthor,
        ActionMsg::SecretGraphene,
        ActionMsg::Reopen,
        ActionMsg::ExportBlocks { count: 2 },
        ActionMsg::CompareBlocks,
        ActionMsg::ComparePreviousRun,
        ActionMsg::MarkForCompare,
        ActionMsg::CompareWithMarked,
        ActionMsg::GoToTab { tab: 3 },
        ActionMsg::ShowAsFormat {
            format: "JSON".into(),
        },
        ActionMsg::DefaultProfileEntry {
            name: "work".into(),
        },
        ActionMsg::SwitchToMode { name: "git".into() },
        ActionMsg::EnterMode { name: "git".into() },
        ActionMsg::TabEntry {
            tab: 2,
            title: "~/dev".into(),
        },
        ActionMsg::PaneEntry {
            tab: 2,
            pane: 3,
            title: "vim".into(),
        },
        ActionMsg::Launch(Launch::OpenLayout("dev".into())),
        ActionMsg::Launch(Launch::NewTab("work".into())),
        ActionMsg::Launch(Launch::SplitRight("work".into())),
        ActionMsg::Launch(Launch::SplitDown("work".into())),
        ActionMsg::Launch(Launch::SaveLayout),
        ActionMsg::NewWindow,
        ActionMsg::ToggleFullscreen,
        ActionMsg::TogglePresentationMode,
        ActionMsg::ReopenClosed,
        ActionMsg::MoveTabToNewWindow,
        ActionMsg::MoveTabToWindow,
        ActionMsg::MoveTab,
        ActionMsg::AddToTabGroup,
        ActionMsg::MoveToTabGroup,
        ActionMsg::MoveToNewWindow,
        ActionMsg::MoveToOtherWindow {
            title: "~/dev".into(),
            tabs: 2,
        },
        ActionMsg::MoveTabPlaceholder,
        ActionMsg::UntitledWindow,
    ];
    let directions = [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ];
    messages.extend(tab_color_choices().map(ActionMsg::TabColor));
    messages.extend(tab_color_choices().map(ActionMsg::TabColorName));
    messages.extend(NamedTabColor::ALL.map(|color| ActionMsg::TabGroupColor(Some(color))));
    messages.push(ActionMsg::TabGroupColor(None));
    messages.extend(tab_icon_choices().into_iter().map(ActionMsg::TabIcon));
    messages.extend(tab_icon_choices().into_iter().map(ActionMsg::TabIconName));
    messages.extend(directions.map(ActionMsg::FocusPane));
    messages.extend(directions.map(ActionMsg::ResizePane));
    messages.extend(ActionGroup::ALL.map(ActionMsg::ActionGroup));
    messages.extend(Action::ALL.map(ActionMsg::ActionDescription));
    messages.push(ActionMsg::CopyMode);
    messages.extend(Action::ALL.iter().filter_map(|action| match action {
        Action::CopyMove(motion) => Some(ActionMsg::CopyMove(*motion)),
        Action::CopySelect(kind) => Some(ActionMsg::CopySelect(*kind)),
        Action::CopyExtend(arrow) => Some(ActionMsg::CopyExtend(*arrow)),
        _ => None,
    }));
    messages
}

#[test]
fn all_messages_covers_every_variant() {
    let covered: BTreeSet<usize> = all_messages()
        .iter()
        .map(ActionMsg::variant_index)
        .collect();
    assert_eq!(
        covered.len(),
        ActionMsg::VARIANT_COUNT,
        "covered variants: {covered:?}"
    );
}

#[test]
fn tab_and_quit_action_texts() {
    assert_eq!(
        text(Lang::EnUs, &Msg::Action(ActionMsg::CloseTab)),
        "Close the tab"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Action(ActionMsg::CloseTab)),
        "Fermer l'onglet"
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::Action(ActionMsg::Quit)),
        "Quit Graphene"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Action(ActionMsg::Quit)),
        "Quitter Graphene"
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::Action(ActionMsg::RestartGraphene)),
        "Restart Graphene"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Action(ActionMsg::RestartGraphene)),
        "Redémarrer Graphene"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Action(ActionMsg::QuitQuickTerminal)),
        "Quitter le quick terminal"
    );
}
