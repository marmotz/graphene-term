//! Dialog, command palette and context menus of a session.

use super::panes::PaneStart;
use crate::i18n::ActionMsg;
use crate::renderer::chrome::context_menu::TabColors;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::settings::OpenRequest;
use crate::theme::tab_color::TabColor;
use std::path::PathBuf;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;

use crate::assistant::Action as Asked;
use crate::config::edit::ConfigEdit;
use crate::config::{self, ConfigError, ConfigErrorKind, OnClose, layouts, profiles, ssh_config};
use crate::easter_eggs;
use crate::easter_eggs::secrets::{self, Secret};
use crate::i18n::{ConfigMsg, Lang, Msg};
use crate::input::keybindings::{Command as KeyCommand, Keybindings, Launch};
use crate::input::{Action, mouse};
use crate::platform::clipboard;
use crate::platform::opener;
use crate::renderer::UiFont;
use crate::renderer::banner::Banner;
use crate::renderer::chrome::command_palette::{
    self, Command, CommandPalette, HostSplits, Outcome,
};
use crate::renderer::chrome::context_menu::AssistantState;
use crate::renderer::chrome::context_menu::GroupChoices;
use crate::renderer::chrome::context_menu::{
    self, BlockTarget, Command as MenuCommand, ContextMenu, MenuContext, MenuHit,
};
use crate::renderer::chrome::dialog::guard::GuardAction;
use crate::renderer::chrome::dialog::{Answer, GuardRequest, Target};
use crate::renderer::chrome::name_box::{NameBox, NameOutcome};
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::chrome::tab_bar::{self, TabBarHit, TabBarLayout};
use crate::snippets::fill::{FillOutcome, SnippetFill};
use crate::snippets::{self, Snippet};
use crate::terminal::PaneId;
use crate::terminal::layout::Hit;
use crate::terminal::pane::{self, Pane};
use crate::theme;
use crate::timeline::BlockId;
use crate::timeline::rerun::RunIn;
use crate::timeline::structured::copy::Extract;
use crate::workspace::tree::Axis;

use super::toast::ToastNotice;
use super::{Drag, MenuTheme, MenuThemeStep, Overlay, Session, menu_theme_step};

impl Session {
    /// Applies the user's `answer` to the open dialog and closes it. With "Don't ask
    /// again" checked, the answer becomes `window.on_close` in the configuration file.
    pub(super) fn answer_dialog(&mut self, answer: Answer, event_loop: &ActiveEventLoop) {
        let confirm = match self.overlay.take() {
            Some(Overlay::Confirm(confirm)) => confirm,
            Some(Overlay::SshMode(request)) => {
                self.window.request_redraw();
                self.update_pointer();
                self.answer_ssh(&request, answer);
                return;
            }
            Some(Overlay::ReplaceLayout(name)) => {
                self.window.request_redraw();
                self.update_pointer();
                if answer == Answer::Replace {
                    self.write_layout(&name);
                }
                return;
            }
            Some(Overlay::Guard(request)) => {
                self.window.request_redraw();
                self.update_pointer();
                self.answer_guard(request, answer);
                return;
            }
            Some(Overlay::RerunDirectory(request)) => {
                self.window.request_redraw();
                self.update_pointer();
                let place = match answer {
                    Answer::RunHere => RunIn::Here,
                    Answer::RunOriginal => RunIn::Original,
                    _ => return,
                };
                self.run_block(request.pane, request.block, place);
                return;
            }
            other => {
                self.overlay = other;
                return;
            }
        };
        self.window.request_redraw();
        self.update_pointer();
        if let Some(choice) = confirm.remembered(answer) {
            self.remember_on_close(choice);
        }
        match answer {
            Answer::Keep => self.close_keeping(event_loop),
            Answer::Stop => self.close(&confirm.target, event_loop),
            Answer::Cancel
            | Answer::Ssh(_)
            | Answer::Replace
            | Answer::Accept
            | Answer::RunHere
            | Answer::RunOriginal => {}
        }
    }

    /// Does the action of `request` when the user allowed it.
    fn answer_guard(&mut self, request: GuardRequest, answer: Answer) {
        if answer != Answer::Accept {
            return;
        }
        if request.stops_paste_questions(answer) {
            self.stop_paste_questions();
        }
        match request.action {
            GuardAction::OpenLinks { addresses, .. } => {
                for address in addresses {
                    opener::open(&address);
                }
            }
            GuardAction::ClipboardWrite { text, .. } => {
                if self.set_clipboard(Some(text)) {
                    self.show_toast(ToastNotice::Copied);
                }
            }
            GuardAction::Paste { text, targets } => {
                self.reset_blink();
                self.send_paste_to(&text, &targets);
            }
        }
    }

    /// Checks or unchecks "Don't ask again" in the open dialog.
    pub(super) fn toggle_dont_ask(&mut self) {
        match &mut self.overlay {
            Some(Overlay::Confirm(confirm)) => confirm.toggle_dont_ask(),
            Some(Overlay::Guard(request)) => request.toggle_dont_ask(),
            _ => return,
        }
        self.window.request_redraw();
    }

    /// Makes `choice` the `window.on_close` setting, at once for this window and in the
    /// configuration file for the next ones. A failed write shows in the config banner.
    fn remember_on_close(&mut self, choice: OnClose) {
        self.on_close = choice;
        let Some(file) = config::config_file() else {
            let error = ConfigError::read(PathBuf::from("config.toml"), ConfigMsg::NoConfigDir);
            self.show_config_error(error);
            return;
        };
        if let Err(error) = write_on_close(&file, choice) {
            self.show_config_error(error);
        }
    }

    /// Turns `clipboard.confirm_paste` off, at once for this window and in the
    /// configuration file for the next ones. A failed write shows in the config banner.
    fn stop_paste_questions(&mut self) {
        self.confirm_paste = false;
        let Some(file) = config::config_file() else {
            let error = ConfigError::read(PathBuf::from("config.toml"), ConfigMsg::NoConfigDir);
            self.show_config_error(error);
            return;
        };
        if let Err(error) = write_confirm_paste(&file, false) {
            self.show_config_error(error);
        }
    }

    /// The snippets of the directory of the active pane.
    fn snippets_here(&self) -> Vec<Snippet> {
        let cwd = self
            .workspace
            .active_pane()
            .and_then(|pane| pane.terminal.current_dir());
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let global = snippets::discovery::global_dir();
        let found = snippets::discovery::discover(
            cwd.as_deref(),
            &self.snippets,
            global.as_deref(),
            home.as_deref(),
        );
        for problem in &found.problems {
            log::warn!("{}: {:?}", problem.file.display(), problem.problem);
        }
        found.snippets
    }

    /// Opens the command palette on the snippets only, resolved from the directory of
    /// the active pane.
    pub(super) fn open_snippets(&mut self) {
        let snippets = self.snippets_here();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let entries = command_palette::snippet_entries(&snippets, self.lang, home.as_deref());
        let palette = CommandPalette::new(self.lang, entries, Vec::new())
            .with_placeholder(Msg::Action(ActionMsg::SnippetsPlaceholder));
        self.open_palette_box(palette, snippets, None);
    }

    /// Opens the list of the marked blocks of the active pane; nothing without one.
    pub(super) fn open_bookmarks(&mut self) {
        let Some(pane) = self.workspace.active_pane() else {
            return;
        };
        let entries = command_palette::bookmark_entries(pane.id, &pane.bookmarked_blocks());
        if entries.is_empty() {
            return;
        }
        let palette = CommandPalette::new(self.lang, entries, Vec::new())
            .with_placeholder(Msg::Action(ActionMsg::BookmarksPlaceholder));
        self.open_palette_box(palette, Vec::new(), None);
    }

    /// Opens the command palette over the window, its recent actions read from the
    /// recent file.
    pub(super) fn open_palette(&mut self) {
        self.tips.palette_opened();
        let recent = command_palette::recent_path()
            .map(|path| command_palette::load_recent(&path))
            .unwrap_or_default();
        let base_font_size = self
            .workspace
            .active_pane_id()
            .map_or(self.font_size, |id| self.base_font_size(id));
        let moves = self.move_targets(self.workspace.active_index());
        let mut pane = self.workspace.active_pane().map(Pane::palette_context);
        if let Some(pane) = &mut pane {
            pane.compare_previous |= self.targeted_can_search_history();
        }
        let context = command_palette::Context {
            comparisons: self.compares.tabs().len(),
            comparing: self.comparing(),
            compare_with_marked: self.targeted_can_compare_with_marked(),
            pane,
            paste: self
                .clipboard
                .as_mut()
                .and_then(|c| clipboard::text_or_log(c.get_text(), log::Level::Debug))
                .is_some_and(|text| !text.is_empty()),
            font_size: self.workspace.active_pane().map_or(self.font_size, |pane| {
                pane::pane_font_size(base_font_size, pane.font_offset)
            }),
            default_font_size: base_font_size,
            any_pane_font_changed: self
                .workspace
                .panes()
                .any(|(_, pane)| pane.font_offset != 0.0),
            quick: self.quick,
            assistant: self.assistant.enabled(),
            reopen: !self.closed.is_empty(),
            move_to_new_window: moves.new_window,
            move_to_window: !moves.windows.is_empty(),
        };
        let snippets = self.snippets_here();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut entries = command_palette::entries(
            &self.workspace,
            self.geometry(),
            &context,
            self.lang,
            &self.keybindings,
            &snippets,
            home.as_deref(),
        );
        let (profiles, layouts) = launch_names();
        entries.extend(command_palette::launch_entries(
            self.lang,
            &self.keybindings,
            &profiles,
            &layouts,
            // tmux starts the programs of its panes, whatever the profile.
            |action| {
                self.active_tmux_pane().is_none()
                    && command_palette::available(
                        action,
                        &self.workspace,
                        self.geometry(),
                        &context,
                    )
            },
        ));
        entries.extend(command_palette::mode_entries(self.lang, &self.keybindings));
        // Read at each opening, as the other entries.
        let hosts = home.as_deref().map(ssh_config::hosts).unwrap_or_default();
        entries.extend(command_palette::host_entries(self.lang, hosts));
        // A tab of tmux is not split with a pane of Graphene.
        let splits = |action| {
            self.active_tmux_pane().is_none()
                && command_palette::available(action, &self.workspace, self.geometry(), &context)
        };
        let splits = HostSplits {
            right: splits(Action::SplitRight),
            down: splits(Action::SplitDown),
        };
        let palette = CommandPalette::new(self.lang, entries, recent)
            .grouped()
            .with_hosts(splits);
        self.open_palette_box(palette, snippets, None);
    }

    /// Opens `palette` in a modal box of egui; `snippets` are those its entries index,
    /// `picker` the layouts of the list asking what to open at launch.
    pub(super) fn open_palette_box(
        &mut self,
        palette: CommandPalette,
        snippets: Vec<Snippet>,
        picker: Option<Vec<String>>,
    ) {
        self.open_text_box(Overlay::Palette {
            palette: Box::new(palette),
            snippets,
            picker,
        });
    }

    /// Opens `overlay`, a modal box of egui with a text field, the window keeping the
    /// keyboard and the input method.
    pub(super) fn open_text_box(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.field_ime_area = None;
        self.clear_composition();
        // A field of egui may have left it off.
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
        self.update_hover(false);
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Drops what the box with a text field left behind, once it is closed.
    pub(super) fn text_box_closed(&mut self) {
        self.clear_composition();
        // The assistant lets egui allow it for its fields.
        self.window
            .set_ime_allowed(self.ime_allowed && !self.assistant.panel.focused);
        self.ime_area = None;
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Opens the box renaming the tab `index`, prefilled with its shown title.
    pub(super) fn open_rename_tab(&mut self, index: usize) {
        let Some(tab) = self.workspace.tabs().get(index) else {
            return;
        };
        let pane = tab.active;
        let title = self.workspace.tab_title(index).unwrap_or_default();
        self.open_name_box(NameBox::new(pane, &title));
    }

    /// Opens the box asking for the `#rrggbb` color of the tab `index`, prefilled with
    /// the free color it has.
    pub(super) fn open_tab_color(&mut self, index: usize) {
        let Some(tab) = self.workspace.tabs().get(index) else {
            return;
        };
        self.open_name_box(NameBox::tab_color(tab.active, tab.color));
    }

    /// Gives the tab `index` the color `color`, `None` for the default look.
    pub(super) fn set_tab_color(&mut self, index: usize, color: Option<TabColor>) {
        if self.workspace.set_tab_color(index, color) {
            self.window.request_redraw();
        }
    }

    /// Gives the tab `index` the icon `icon`, `None` for the automatic one.
    pub(super) fn set_tab_icon(&mut self, index: usize, icon: Option<TabIcon>) {
        if self.workspace.set_tab_icon(index, icon) {
            self.window.request_redraw();
        }
    }

    /// Opens the box naming the bookmark of block `block` of the active pane, prefilled
    /// with its name.
    pub(super) fn open_name_bookmark(&mut self, block: BlockId) {
        let Some(pane) = self.workspace.active_pane() else {
            return;
        };
        let Some(name) = pane.bookmark_name(block) else {
            return;
        };
        self.open_name_box(NameBox::bookmark(pane.id, block, &name));
    }

    /// Opens the box asking for a name.
    pub(super) fn open_name_box(&mut self, rename: NameBox) {
        self.open_text_box(Overlay::Name(rename));
    }

    /// Closes the box, then applies the name asked for, if any.
    pub(super) fn name_box_outcome(&mut self, outcome: NameOutcome) {
        if !matches!(self.overlay, Some(Overlay::Name(_))) {
            return;
        }
        self.overlay = None;
        self.text_box_closed();
        match outcome {
            NameOutcome::Rename { pane, title } => {
                if let Some(index) = self.workspace.tab_of(pane) {
                    self.rename_tab(index, &title);
                }
            }
            NameOutcome::TabColor { pane, color } => {
                if let Some(index) = self.workspace.tab_of(pane) {
                    self.set_tab_color(index, color);
                }
            }
            NameOutcome::NewGroup { pane, name } => self.create_group(pane, &name),
            NameOutcome::RenameGroup { group, name } => self.rename_group(group, &name),
            NameOutcome::GroupColor { group, color } => self.set_group_color(group, color),
            NameOutcome::SaveLayout { name } => self.save_layout(&name),
            NameOutcome::NameBookmark { pane, block, name } => {
                if let Some(pane) = self.workspace.pane_mut(pane) {
                    pane.name_bookmark(block, &name);
                }
            }
            NameOutcome::Cancel => {}
        }
    }

    /// Opens the ASCII drawing over the window.
    pub(super) fn open_art(&mut self) {
        self.overlay = Some(Overlay::Art);
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Closes the ASCII drawing.
    pub(super) fn close_art(&mut self) {
        if matches!(self.overlay, Some(Overlay::Art)) {
            self.overlay = None;
            self.window.request_redraw();
            self.update_pointer();
        }
    }

    /// How many themes a menu shows before "More...": as many as the window height holds.
    pub(super) fn theme_rows(&self) -> usize {
        let height = self.window.inner_size().height as f32 / self.window.scale_factor() as f32;
        context_menu::rows_fitting(height, self.menu_metrics())
    }

    /// Sizes of the texts of the context menu, in points.
    fn menu_metrics(&self) -> UiMetrics {
        let metrics = self.ui_metrics(UiFont::Palette);
        UiMetrics {
            line_height: metrics.line_height / metrics.scale,
            scale: 1.0,
        }
    }

    /// The context menu of `items` at the window pixel `anchor`.
    pub(super) fn new_menu(
        &self,
        (x, y): (f32, f32),
        mut items: Vec<context_menu::Item>,
    ) -> ContextMenu {
        context_menu::mask_labels(&mut items, self.screen_mask());
        let scale = self.window.scale_factor() as f32;
        ContextMenu::new((x / scale, y / scale), items)
            .with_line_height(self.menu_metrics().line_height)
    }

    /// The pointer in points, where the context menu is laid out.
    pub(super) fn menu_pointer(&self) -> (f32, f32) {
        let (x, y) = self.mouse_pixel();
        let scale = self.window.scale_factor() as f32;
        (x / scale, y / scale)
    }

    /// Opens a pane menu at the pointer, retaining the pane's text selection.
    pub(super) fn open_pane_menu(&mut self, pane_id: PaneId, hit: Hit) {
        let pointer = self.mouse_pixel();
        self.open_menu_of(pane_id, hit, pointer, context_menu::pane_menu);
    }

    /// Opens the menu of the block of `hit` at the window pixel `anchor`: its actions
    /// alone, not those of the pane.
    pub(super) fn open_block_menu_at(&mut self, pane_id: PaneId, hit: Hit, anchor: (f32, f32)) {
        self.open_menu_of(pane_id, hit, anchor, context_menu::block_menu);
    }

    /// Opens at `anchor` the menu `build` makes of what `hit` targets in the pane.
    fn open_menu_of(
        &mut self,
        pane_id: PaneId,
        hit: Hit,
        anchor: (f32, f32),
        build: fn(&MenuContext<'_>, &Keybindings, Lang) -> Vec<context_menu::Item>,
    ) {
        let tab_index = self
            .workspace
            .tab_of(pane_id)
            .unwrap_or(self.workspace.active_index());
        let Some(pane) = self.workspace.pane(pane_id) else {
            return;
        };
        let mut block = pane.block_at(&hit).and_then(|id| pane.block_menu_state(id));
        if let Some(block) = &mut block {
            block.compare_marked = self.can_compare_with_marked(pane_id, block.clicked);
            block.previous_run |= self.can_search_history(pane_id, block.clicked);
        }
        let view = pane.view_menu(&hit);
        let assistant = self.assistant.enabled().then(|| {
            let clicked = pane.block_at(&hit);
            // A click off the blocks only asks about a selection.
            let explain = (clicked.is_some() || pane.selected_text().is_some())
                && pane.assistant_target(Asked::Explain, clicked).is_some();
            explain.then(|| AssistantState {
                clicked,
                fix: clicked.is_some() && pane.assistant_target(Asked::Fix, clicked).is_some(),
            })
        });
        let items = {
            let tab = self.workspace.tabs().get(tab_index);
            let themes = theme::available(config::config_dir().as_deref(), &self.theme.unlocked);
            let theme_rows = self.theme_rows();
            let context = MenuContext {
                copyable: pane.copy_content().is_some(),
                create_trigger: pane.trigger_pattern().is_some(),
                last_pane: self
                    .workspace
                    .tabs()
                    .iter()
                    .map(|tab| tab.tree.leaves().len())
                    .sum::<usize>()
                    == 1,
                single_pane_tab: tab.is_some_and(|tab| tab.is_single()),
                zoomed: tab.is_some_and(|tab| tab.zoomed),
                only_tab: self.workspace.tabs().len() == 1,
                watching: pane.watched_root().is_some(),
                block,
                blocks_selected: pane.has_selected_blocks(),
                assistant: assistant.flatten(),
                view: view.as_ref().map(|(id, menu)| (*id, menu)),
                themes: &themes,
                theme_rows,
                quick: self.quick,
            };
            build(&context, &self.keybindings, self.lang)
        };
        self.open_menu_at(items, anchor);
    }

    /// Opens a tab menu at the pointer without selecting the clicked tab.
    pub(super) fn open_tab_menu(&mut self, index: usize) {
        let Some(tab) = self.workspace.tabs().get(index) else {
            return;
        };
        let themes = theme::available(config::config_dir().as_deref(), &self.theme.unlocked);
        let context = MenuContext {
            copyable: false,
            create_trigger: false,
            last_pane: self
                .workspace
                .tabs()
                .iter()
                .map(|tab| tab.tree.leaves().len())
                .sum::<usize>()
                == 1,
            single_pane_tab: tab.is_single(),
            zoomed: tab.zoomed,
            only_tab: self.workspace.tabs().len() == 1,
            watching: false,
            block: None,
            blocks_selected: false,
            assistant: None,
            view: None,
            themes: &themes,
            theme_rows: self.theme_rows(),
            quick: self.quick,
        };
        let moves = self.move_targets(index);
        let groups = GroupChoices {
            groups: self.workspace.groups(),
            current: tab.group,
        };
        let items = context_menu::tab_menu(
            index,
            &context,
            &moves,
            &groups,
            &self.keybindings,
            self.lang,
        );
        self.open_menu(items);
        let tab = &self.workspace.tabs()[index];
        let colors = TabColors::new(&self.palette, tab.color);
        let icon = tab.icon;
        if let Some(Overlay::Menu(menu)) = &mut self.overlay {
            menu.set_tab_colors(colors);
            menu.set_tab_icon(icon);
        }
    }

    pub(super) fn open_menu(&mut self, items: Vec<context_menu::Item>) {
        let pointer = self.mouse_pixel();
        self.open_menu_at(items, pointer);
    }

    fn open_menu_at(&mut self, items: Vec<context_menu::Item>, anchor: (f32, f32)) {
        self.close_hints();
        let active_theme = self.theme.active(self.appearance).to_owned();
        self.overlay = Some(Overlay::Menu(
            self.new_menu(anchor, items).with_active_theme(active_theme),
        ));
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Applies a menu outcome, closing the menu before running its command.
    #[expect(clippy::too_many_lines, reason = "one arm per menu command")]
    pub(super) fn menu_outcome(
        &mut self,
        outcome: context_menu::Outcome,
        event_loop: &ActiveEventLoop,
    ) {
        if !matches!(self.overlay, Some(Overlay::Menu(_))) {
            return;
        }
        self.overlay = None;
        self.window.request_redraw();
        self.update_pointer();
        let hint = self.hints.menu.take();
        let context_menu::Outcome::Run(command) = outcome else {
            if let Some((id, _)) = hint {
                self.back_to_hints(id);
            }
            return;
        };
        match command {
            MenuCommand::Action(action) => self.run_action(action, event_loop),
            MenuCommand::Assistant(action, clicked) => self.ask_about(action, clicked),
            MenuCommand::Hint(action) => {
                if let Some((id, targets)) = hint {
                    self.run_hint_action(id, action, &targets);
                }
            }
            MenuCommand::Launch(launch) => self.run_launch(launch),
            MenuCommand::CloseTab(index) => {
                if let Some(target) = Target::tab(&self.workspace, index) {
                    self.request_close(target, event_loop);
                }
            }
            MenuCommand::RenameTab(index) => self.open_rename_tab(index),
            MenuCommand::SetTabColor { tab, color } => self.set_tab_color(tab, color),
            MenuCommand::CustomTabColor(index) => self.open_tab_color(index),
            MenuCommand::SetTabIcon { tab, icon } => self.set_tab_icon(tab, icon),
            MenuCommand::NewTabGroup(index) => self.open_new_group(index),
            MenuCommand::AddTabToGroup { tab, group, .. } => self.add_tab_to_group(tab, group),
            MenuCommand::RemoveTabFromGroup(index) => self.remove_tab_from_group(index),
            MenuCommand::RenameGroup(group) => self.open_rename_group(group),
            MenuCommand::SetGroupColor { group, color } => self.set_group_color(group, color),
            MenuCommand::CustomGroupColor(group) => self.open_group_color(group),
            MenuCommand::SetGroupCollapsed { group, collapsed } => {
                self.set_group_collapsed(group, collapsed);
            }
            MenuCommand::Ungroup(group) => self.ungroup(group),
            MenuCommand::MoveTab { tab, to } => self.move_tab_away(tab, to, None, event_loop),
            MenuCommand::BlockSelect(block) => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    pane.toggle_block(block);
                }
            }
            MenuCommand::BlockSelectUntil(block) => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    pane.select_blocks_until(block);
                }
            }
            MenuCommand::BlockCopy(target, part) => {
                let text = self.workspace.active_pane().and_then(|pane| match target {
                    BlockTarget::Selection => pane.block_part_text(part),
                    BlockTarget::One(id) => pane.block_text_of(id, part),
                });
                self.set_clipboard(text);
            }
            MenuCommand::BlockCopyWhole(target) => {
                let text = self.workspace.active_pane().and_then(|pane| match target {
                    BlockTarget::Selection => pane.whole_blocks_text(),
                    BlockTarget::One(id) => pane.whole_block_text_of(id),
                });
                self.set_clipboard(text);
            }
            MenuCommand::BlockFold(target) => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    match target {
                        BlockTarget::Selection => pane.toggle_fold(),
                        BlockTarget::One(id) => {
                            pane.toggle_fold_of(id);
                        }
                    }
                }
            }
            MenuCommand::BlockWatch(block) => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.open_watch_box(pane, Some(block));
                }
            }
            MenuCommand::StopWatch => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.stop_watch(pane);
                }
            }
            MenuCommand::BlockRerun(block) => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.rerun_block(pane, Some(block));
                }
            }
            MenuCommand::BlockBookmark(target) => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    match target {
                        BlockTarget::Selection => pane.toggle_bookmark(),
                        BlockTarget::One(id) => pane.toggle_bookmark_of(id),
                    }
                }
            }
            MenuCommand::BlockNameBookmark(block) => self.open_name_bookmark(block),
            MenuCommand::BlockCompare => self.compare_selected_blocks(),
            MenuCommand::BlockComparePrevious(block) => self.compare_with_previous(block),
            MenuCommand::BlockMarkForCompare(block) => self.mark_for_compare(block),
            MenuCommand::BlockCompareMarked(block) => self.compare_with_marked(block),
            MenuCommand::BlockStructured(block) => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    pane.toggle_structured_view_of(block);
                }
            }
            MenuCommand::BlockFilter(block) => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    pane.toggle_filter_of(block);
                }
            }
            MenuCommand::FilterCopy(block, what) => {
                let text = self
                    .workspace
                    .active_pane()
                    .and_then(|pane| pane.filter_copy(block, what));
                if text.is_none() {
                    log::warn!("nothing to copy from the filter: {what:?}");
                }
                self.set_clipboard(text);
            }
            MenuCommand::ViewCopy(block, what) => self.copy_from_view(block, what),
            MenuCommand::BlockExport(target) => self.open_export(target),
            MenuCommand::Theme(name) => {
                if self.write_theme(&name) {
                    // The previewed colors stay until the reload shows the same ones.
                    self.menu_theme = None;
                }
            }
        }
    }

    /// Copies `what` from the structured view of block `block` of the active pane, on the
    /// `structured` thread for a large output.
    fn copy_from_view(&mut self, block: BlockId, what: Extract) {
        let Some(job) = self
            .workspace
            .active_pane()
            .and_then(|pane| pane.view_copy(block, what))
        else {
            return;
        };
        if job.large() {
            self.structured.copy(job);
            return;
        }
        let text = job.run();
        if text.is_none() {
            log::warn!("nothing to copy: {:?}", job.what);
        }
        self.set_clipboard(text);
    }

    /// Makes `name` the active theme in the configuration file; returns whether it was
    /// written.
    pub(super) fn write_theme(&mut self, name: &str) -> bool {
        let Some(file) = config::config_file() else {
            let error = ConfigError::read(PathBuf::from("config.toml"), ConfigMsg::NoConfigDir);
            self.show_config_error(error);
            return false;
        };
        let key = self.theme.active_key(self.appearance);
        match config::edit::write(
            &file,
            config::edit::default_file_text,
            |edit: &mut ConfigEdit| edit.set(key, name),
        ) {
            Ok(()) => {
                self.theme_picked |= self.theme.follows_appearance();
                true
            }
            Err(error) => {
                self.show_config_error(error);
                false
            }
        }
    }

    /// Shows the theme the context menu points at in the terminal, and the colors from
    /// before once it points at no theme or closes.
    pub(super) fn sync_menu_theme(&mut self) {
        let wanted = match &self.overlay {
            Some(Overlay::Menu(menu)) => menu.previewed_theme(),
            _ => None,
        };
        let shown = self.menu_theme.as_ref().map(|theme| theme.name.as_str());
        match menu_theme_step(shown, wanted) {
            MenuThemeStep::Keep => {}
            MenuThemeStep::Show(name) => {
                let name = name.to_owned();
                let (palette, _) = theme::load(&name, config::config_dir().as_deref());
                let (saved, saved_effect) = self.menu_theme.take().map_or_else(
                    || (self.palette.clone(), self.renderer.theme_effect()),
                    |theme| (theme.saved, theme.saved_effect),
                );
                self.renderer
                    .set_theme_effect(easter_eggs::window_effect(&name));
                self.preview_palette(&palette);
                self.menu_theme = Some(MenuTheme {
                    name,
                    saved,
                    saved_effect,
                });
            }
            MenuThemeStep::Restore => {
                if let Some(theme) = self.menu_theme.take() {
                    self.renderer.set_theme_effect(theme.saved_effect);
                    self.preview_palette(&theme.saved);
                }
            }
        }
    }

    /// Writes the palette's recent file; a failure is logged and shown.
    fn save_recent(&mut self, recent: &[String]) {
        let Some(path) = command_palette::recent_path() else {
            return;
        };
        if let Err(error) = command_palette::save_recent(&path, recent) {
            log::warn!("cannot write {}: {error}", path.display());
            self.show_toast(ToastNotice::FileNotWritten {
                file: path.display().to_string(),
                error: error.to_string(),
            });
        }
    }

    pub(super) fn show_config_error(&mut self, error: ConfigError) {
        log::warn!("{}", error.text(Lang::EnUs));
        self.banners.config = Banner::config_errors(std::slice::from_ref(&error), self.lang);
        self.relayout();
    }

    /// Applies what a key or a click on the open palette asks: closes it, then runs the
    /// chosen entry or opens the help panel on the topic asked. An action run is
    /// remembered in the recent file.
    pub(super) fn palette_outcome(&mut self, outcome: Outcome, event_loop: &ActiveEventLoop) {
        let Some(Overlay::Palette {
            palette,
            snippets,
            picker,
        }) = self.overlay.take()
        else {
            return;
        };
        self.text_box_closed();
        let command = match outcome {
            Outcome::Run(command) => command,
            Outcome::Help(topic) => {
                self.open_help();
                self.help.show_topic(&topic);
                return;
            }
            Outcome::Close => return,
        };
        match command {
            Command::Action(action) => {
                self.save_recent(&command_palette::remember(palette.recent(), action));
                self.run_action(action, event_loop);
            }
            Command::Launch(launch) => {
                self.save_recent(&command_palette::remember(palette.recent(), launch.clone()));
                self.run_launch(launch);
            }
            Command::Mode(name) => {
                // Looked up again: a reload may have removed it meanwhile.
                if let Some(id) = self.keybindings.mode_id(&name) {
                    self.save_recent(&command_palette::remember_mode(palette.recent(), &name));
                    self.run_command(KeyCommand::SwitchMode(id), event_loop);
                }
            }
            Command::Tab(index) => self.change_tab(|workspace| workspace.select(index)),
            Command::MoveTab(window) => {
                self.move_tab_away(
                    self.workspace.active_index(),
                    Some(window),
                    None,
                    event_loop,
                );
            }
            Command::Pane(id) => self.focus_pane(id),
            Command::Snippet(index) => {
                if let Some(snippet) = snippets.get(index) {
                    self.insert_snippet(snippet);
                }
            }
            Command::Secret(Secret::Answer) => opener::open(secrets::answer_url(self.lang)),
            Command::Secret(Secret::Author) => opener::open(secrets::AUTHOR_URL),
            Command::Secret(Secret::Graphene) => self.open_art(),
            Command::Host(host, place) => {
                self.save_recent(&command_palette::remember_host(palette.recent(), &host));
                self.open_host(&host, place);
            }
            Command::Bookmark(pane, block) => {
                if let Some(pane) = self.workspace.pane_mut(pane) {
                    pane.show_bookmark(block);
                }
            }
            Command::Startup(choice) => {
                self.run_startup_choice(choice, &picker.unwrap_or_default())
            }
        }
    }

    /// Opens or saves what `launch` asks for. A profile without a file shows in the
    /// banner and opens nothing.
    pub(super) fn run_launch(&mut self, launch: Launch) {
        match launch {
            Launch::OpenLayout(name) => {
                self.open_layout(&name, false);
            }
            Launch::NewTab(name) => {
                if self.profile_found(&name) {
                    self.new_tab_with(PaneStart::profile(&name));
                }
            }
            Launch::SplitRight(name) => {
                if self.profile_found(&name) {
                    self.split_with(Axis::Horizontal, 0.5, PaneStart::profile(&name));
                }
            }
            Launch::SplitDown(name) => {
                if self.profile_found(&name) {
                    self.split_with(Axis::Vertical, 0.5, PaneStart::profile(&name));
                }
            }
            Launch::SaveLayout => self.open_save_layout(),
        }
    }

    /// Whether the profile `name` has a file; its absence shows in the banner.
    fn profile_found(&mut self, name: &str) -> bool {
        let dir = config::config_dir().unwrap_or_default();
        if profiles::list(&dir).iter().any(|profile| profile == name) {
            return true;
        }
        self.show_config_error(ConfigError {
            file: dir.join(profiles::PROFILES_DIR),
            line: None,
            key: None,
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::UnknownProfile(name.to_owned())),
        });
        false
    }

    /// Opens the menu of the button next to the `+` of the tab bar: the profiles, the
    /// layouts and saving the window as one.
    pub(super) fn open_new_tab_menu(&mut self) {
        let (profiles, layouts) = launch_names();
        let items = context_menu::new_tab_menu(
            &profiles,
            self.default_profile.as_deref(),
            &layouts,
            &self.keybindings,
            self.lang,
        );
        self.open_menu(items);
    }

    /// Inserts `snippet` at the cursor of the prompt, as a paste; a snippet with
    /// parameters opens the popup that fills them first.
    fn insert_snippet(&mut self, snippet: &Snippet) {
        if let Some(command) = snippet.insertion() {
            let targets = self.workspace.input_targets();
            self.insert_untyped(&command, &targets);
            return;
        }
        self.open_text_box(Overlay::SnippetPopup(SnippetFill::new(snippet)));
    }

    /// Closes the snippet popup, then inserts the filled command, if asked.
    pub(super) fn snippet_popup_outcome(&mut self, outcome: FillOutcome) {
        if !matches!(self.overlay, Some(Overlay::SnippetPopup(_))) {
            return;
        }
        self.overlay = None;
        self.text_box_closed();
        if let FillOutcome::Insert(command) = outcome {
            let targets = self.workspace.input_targets();
            self.insert_untyped(&command, &targets);
        }
    }

    /// Handles a press while an overlay is open: the context menu takes it. The modal
    /// boxes of egui take their presses there; a press closes the ASCII drawing even
    /// before its first frame.
    pub(super) fn overlay_press(&mut self, button: mouse::Button, event_loop: &ActiveEventLoop) {
        if matches!(self.overlay, Some(Overlay::Art)) {
            self.close_art();
            return;
        }
        let (x, y) = self.menu_pointer();
        if let Some(Overlay::Menu(menu)) = &self.overlay {
            let hit = menu.hit_at(x, y);
            // A press beside the menu of the hint mode leaves the mode.
            if hit == MenuHit::Outside && self.hints.menu.is_some() {
                self.close_hints();
                return;
            }
            let outcome = match &self.overlay {
                Some(Overlay::Menu(menu))
                    if button == mouse::Button::Left || hit == MenuHit::Outside =>
                {
                    menu.choose(hit)
                }
                _ => None,
            };
            if let Some(outcome) = outcome {
                self.menu_outcome(outcome, event_loop);
            }
        }
    }

    /// Handles a press on the tab bar: a tab is shown and grabbed, a double click on it
    /// opens its rename box instead of grabbing it, its close button or a middle click
    /// closes it, the `+` button opens a tab.
    pub(super) fn tab_bar_press(
        &mut self,
        button: mouse::Button,
        hit: TabBarHit,
        bar: &TabBarLayout,
        event_loop: &ActiveEventLoop,
    ) {
        match (button, hit) {
            (mouse::Button::Left, TabBarHit::Settings) => {
                self.settings_requested = Some(OpenRequest::default());
            }
            (mouse::Button::Left, TabBarHit::Comparison(index)) => self.show_comparison(index),
            (mouse::Button::Left, TabBarHit::CloseComparison(index))
            | (
                mouse::Button::Middle,
                TabBarHit::Comparison(index) | TabBarHit::CloseComparison(index),
            ) => self.close_comparison(index),
            (mouse::Button::Left, TabBarHit::Tab(index)) => {
                self.leave_comparison();
                self.change_tab(|workspace| workspace.select(index));
                if tab_bar::opens_rename(self.tab_bar_clicks.click(index, Instant::now())) {
                    self.drag = None;
                    self.open_rename_tab(index);
                    return;
                }
                let (x, y) = self.mouse_pixel();
                if let Some(tab) = bar.tab(index).map(|tab| tab.rect) {
                    self.drag = Some(Drag::Tab {
                        index,
                        grab_offset: bar.along(x, y) - bar.along(tab.x, tab.y),
                    });
                }
            }
            (mouse::Button::Left, TabBarHit::Close(index))
            | (mouse::Button::Middle, TabBarHit::Tab(index) | TabBarHit::Close(index)) => {
                if let Some(target) = Target::tab(&self.workspace, index) {
                    self.request_close(target, event_loop);
                }
            }
            (mouse::Button::Left, TabBarHit::Group(id)) => self.group_press(id, bar),
            (mouse::Button::Right, TabBarHit::Group(id)) => self.open_group_menu(id),
            (mouse::Button::Left, TabBarHit::NewTab) => self.new_tab(),
            (mouse::Button::Left, TabBarHit::NewTabMenu) => self.open_new_tab_menu(),
            (mouse::Button::Right, TabBarHit::Tab(index) | TabBarHit::Close(index)) => {
                self.open_tab_menu(index);
            }
            _ => {}
        }
    }
}

/// The names of the profiles and of the layouts, read from their folders.
fn launch_names() -> (Vec<String>, Vec<String>) {
    config::config_dir()
        .map(|dir| (profiles::list(&dir), layouts::list(&dir)))
        .unwrap_or_default()
}

/// Writes `choice` as `window.on_close` in the configuration `file`, keeping the rest
/// of it as it is.
pub(super) fn write_on_close(file: &std::path::Path, choice: OnClose) -> Result<(), ConfigError> {
    #[expect(clippy::expect_used, reason = "`OnClose::VALUES` lists every choice")]
    let name = OnClose::VALUES
        .iter()
        .find(|(_, value)| *value == choice)
        .map(|(name, _)| *name)
        .expect("every choice has a name");
    config::edit::write(
        file,
        config::edit::default_file_text,
        |edit: &mut ConfigEdit| edit.set(&["window", "on_close"], name),
    )
}

/// Writes `confirm` as `clipboard.confirm_paste` in the configuration `file`, keeping
/// the rest of it as it is.
fn write_confirm_paste(file: &std::path::Path, confirm: bool) -> Result<(), ConfigError> {
    config::edit::write(
        file,
        config::edit::default_file_text,
        |edit: &mut ConfigEdit| edit.set(&["clipboard", "confirm_paste"], confirm),
    )
}

#[cfg(test)]
mod tests;
