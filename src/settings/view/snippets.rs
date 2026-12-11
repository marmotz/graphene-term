//! The snippets section: the switch of the project folders, the folders added by the
//! user, then one box per root with its tree of folders, files and snippets, and the
//! form of a snippet.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use egui::{
    Align, Button, CollapsingHeader, Frame, Grid, Layout, Margin, RichText, TextEdit, TextStyle, Ui,
};

use super::{BOX_MARGIN, Edits, FIELD_WIDTH, View, error_label, field_hint, warn_label};
use crate::i18n::{self, Lang, Msg, SettingsField as Field, SnippetHint, SnippetLabel, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Input, SettingsModel};
use crate::settings::snippets::{
    Draft, FolderError, NameProblem, ParamDraft, Root, RootKind, SnippetOp, check_name,
};
use crate::snippets::tree::{FileNode, Notice, Tree};

/// Width of the multi-line command field, in points.
const COMMAND_WIDTH: f32 = FIELD_WIDTH * 2.0;
/// Rows of the command field.
const COMMAND_ROWS: usize = 4;
/// Space under a box of the tree, in points.
const BOX_GAP: f32 = 8.0;

/// What a typed name is for.
#[derive(Debug, Clone, PartialEq)]
enum NameTarget {
    NewFolder(PathBuf),
    NewFile(PathBuf),
    RenameFolder(PathBuf),
    RenameFile(PathBuf),
}

/// A name being typed, with its error.
#[derive(Debug)]
struct Naming {
    target: NameTarget,
    text: String,
    error: Option<NameProblem>,
    /// Whether the field still has to take the focus.
    focus: bool,
}

/// A deletion waiting for its confirmation.
#[derive(Debug, Clone, PartialEq)]
enum Confirm {
    Folder(PathBuf),
    File(PathBuf),
    Snippet { file: PathBuf, name: String },
}

/// State of the section kept between frames.
#[derive(Debug, Default)]
pub struct SnippetsUi {
    /// The folder being typed in the field that adds one.
    pub(super) folder: String,
    pub(super) folder_error: Option<FolderError>,
    naming: Option<Naming>,
    confirm: Option<Confirm>,
    /// The snippet form.
    pub(super) draft: Option<Draft>,
    pub(super) draft_error: Option<NameProblem>,
    /// The folders of the tree the user closed, kept when the section is left.
    pub(super) closed: BTreeSet<PathBuf>,
}

impl SnippetsUi {
    /// Drops what is pending: a name, a deletion, a form.
    pub fn clear(&mut self) {
        let closed = std::mem::take(&mut self.closed);
        *self = Self {
            closed,
            ..Self::default()
        };
    }

    /// Dismisses what is pending, for `Escape`; `false` when nothing was.
    pub fn escape(&mut self) -> bool {
        let pending = self.naming.is_some() || self.confirm.is_some() || self.draft.is_some();
        self.naming = None;
        self.confirm = None;
        self.draft = None;
        self.draft_error = None;
        pending
    }

    fn start_naming(&mut self, target: NameTarget, text: String) {
        self.escape();
        self.naming = Some(Naming {
            target,
            text,
            error: None,
            focus: true,
        });
    }

    /// Takes the typed name: a valid one gives its operation, a refused one stays shown
    /// with its error. A rename to the same name changes nothing.
    fn confirm_naming(&mut self, edits: &mut Edits) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let (parent, extension, current): (PathBuf, Option<&str>, Option<&PathBuf>) =
            match &naming.target {
                NameTarget::NewFolder(parent) => (parent.clone(), None, None),
                NameTarget::NewFile(folder) => (folder.clone(), Some("toml"), None),
                NameTarget::RenameFolder(folder) => (parent_of(folder), None, Some(folder)),
                NameTarget::RenameFile(file) => (parent_of(file), Some("toml"), Some(file)),
            };
        match check_name(
            &parent,
            &naming.text,
            extension,
            current.map(PathBuf::as_path),
        ) {
            Ok(name) => {
                let unchanged = current.is_some_and(|path| {
                    let stem = if extension.is_some() {
                        path.file_stem()
                    } else {
                        path.file_name()
                    };
                    stem.is_some_and(|stem| stem.to_string_lossy() == name)
                });
                if !unchanged {
                    edits.snippet_ops.push(match &naming.target {
                        NameTarget::NewFolder(parent) => SnippetOp::CreateFolder {
                            parent: parent.clone(),
                            name,
                        },
                        NameTarget::NewFile(folder) => SnippetOp::CreateFile {
                            folder: folder.clone(),
                            name,
                        },
                        NameTarget::RenameFolder(folder) => SnippetOp::RenameFolder {
                            folder: folder.clone(),
                            name,
                        },
                        NameTarget::RenameFile(file) => SnippetOp::RenameFile {
                            file: file.clone(),
                            name,
                        },
                    });
                }
                self.naming = None;
            }
            Err(problem) => naming.error = Some(problem),
        }
    }

    /// Deletes what was confirmed.
    fn confirm_delete(&mut self, edits: &mut Edits) {
        edits
            .snippet_ops
            .extend(self.confirm.take().map(|target| match target {
                Confirm::Folder(folder) => SnippetOp::DeleteFolder(folder),
                Confirm::File(file) => SnippetOp::DeleteFile(file),
                Confirm::Snippet { file, name } => SnippetOp::DeleteSnippet { file, name },
            }));
    }

    /// The name field of a creation or a rename that `here` selects, with its buttons and
    /// its error; `Enter` confirms.
    fn naming_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        here: impl Fn(&NameTarget) -> bool,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let Some(naming) = self.naming.as_mut().filter(|naming| here(&naming.target)) else {
            return;
        };
        let (mut confirm, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.show_label(label(Msg::SnippetLabel(SnippetLabel::Name)));
            let response =
                ui.add(TextEdit::singleline(&mut naming.text).desired_width(FIELD_WIDTH));
            if std::mem::take(&mut naming.focus) {
                response.request_focus();
            }
            confirm =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            confirm |= ui.show_button(label(Msg::Confirm)).clicked();
            cancel = ui.show_button(label(Msg::Cancel)).clicked();
        });
        if let Some(problem) = naming.error {
            error_label(ui, label(name_msg(problem)));
        }
        if cancel {
            self.naming = None;
        } else if confirm {
            self.confirm_naming(edits);
        }
    }

    /// The confirmation of the deletion that `here` selects.
    fn confirm_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        here: impl Fn(&Confirm) -> bool,
        name: &str,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        if !self.confirm.as_ref().is_some_and(here) {
            return;
        }
        warn_label(ui, label(Msg::SnippetsConfirmDelete(name.to_owned())));
        ui.horizontal(|ui| {
            if ui.show_button(label(Msg::Delete)).clicked() {
                self.confirm_delete(edits);
            }
            if ui.show_button(label(Msg::Cancel)).clicked() {
                self.confirm = None;
            }
        });
    }

    /// The field adding a folder to `snippets.folders`, with what it accepts.
    fn add_folder_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.show_label(label(Msg::SnippetsAddFolder).strong());
        ui.horizontal(|ui| {
            let response =
                ui.add(TextEdit::singleline(&mut self.folder).desired_width(FIELD_WIDTH));
            let enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if ui.show_button(label(Msg::Add)).clicked() || enter {
                match model.add_snippet_folder(&self.folder) {
                    Ok(change) => {
                        edits.changes.extend(change);
                        self.folder.clear();
                        self.folder_error = None;
                    }
                    Err(error) => self.folder_error = Some(error),
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.show_label(label(Msg::SnippetsAddFolderHint).weak().small());
            let more = label(Msg::HelpLearnMore).small();
            if ui.show_link(more).clicked() {
                edits.guide = Some((EDITOR_PAGE, "snippet-editor"));
            }
        });
        if self.folder_error == Some(FolderError::Missing) {
            error_label(ui, label(Msg::SnippetsFolderMissing));
        }
    }

    /// The box of a root: its title, its path, and its tree.
    fn root_box(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        root: &Root,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let home = model.snippet_env().home.as_deref();
        Frame::group(ui.style())
            .inner_margin(Margin::same(BOX_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let title = match root.kind {
                        RootKind::Global => Msg::SnippetGlobal,
                        RootKind::Project => Msg::SnippetsProjectRoot,
                        RootKind::Folder => Msg::SnippetsFolderRoot,
                    };
                    ui.show_label(label(title).strong());
                    ui.show_label(UiText::user(shown_path(&root.base, home)).weak().small());
                    if let Some(entry) = &root.configured
                        && small_button(ui, label(Msg::Remove))
                    {
                        edits.changes.push(model.remove_snippet_folder(entry));
                    }
                });
                ui.add_space(6.0);
                if root.dir.is_dir() {
                    self.folder_body(ui, lang, &root.tree, true, edits);
                } else if root.kind == RootKind::Folder {
                    warn_label(ui, label(Msg::SnippetsFolderMissing));
                } else {
                    // The global folder is created by its first file or folder.
                    self.folder_actions(ui, lang, &root.tree, true, edits);
                }
            });
        ui.add_space(BOX_GAP);
    }

    /// The buttons of a folder, then its naming row and its confirmation.
    fn folder_actions(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        tree: &Tree,
        is_root: bool,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.horizontal_wrapped(|ui| {
            if small_button(ui, label(Msg::SnippetsNewFolder)) {
                self.start_naming(NameTarget::NewFolder(tree.path.clone()), String::new());
            }
            if small_button(ui, label(Msg::SnippetsNewFile)) {
                self.start_naming(NameTarget::NewFile(tree.path.clone()), String::new());
            }
            if !is_root {
                if small_button(ui, label(Msg::Rename)) {
                    let name = tree
                        .path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.start_naming(NameTarget::RenameFolder(tree.path.clone()), name);
                }
                if small_button(ui, label(Msg::Delete)) {
                    self.escape();
                    self.confirm = Some(Confirm::Folder(tree.path.clone()));
                }
            }
        });
        let path = &tree.path;
        self.naming_row(
            ui,
            lang,
            |target| {
                matches!(
                    target,
                    NameTarget::NewFolder(p) | NameTarget::NewFile(p) | NameTarget::RenameFolder(p)
                        if p == path
                )
            },
            edits,
        );
        let name = file_name(path);
        self.confirm_row(
            ui,
            lang,
            |c| *c == Confirm::Folder(path.clone()),
            &name,
            edits,
        );
    }

    /// A folder: its buttons, its subfolders, then its files.
    fn folder_body(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        tree: &Tree,
        is_root: bool,
        edits: &mut Edits,
    ) {
        self.folder_actions(ui, lang, tree, is_root, edits);
        if tree.is_empty() {
            ui.show_label(i18n::text(lang, &Msg::SnippetsEmpty).weak().small());
        }
        for folder in &tree.folders {
            let header = CollapsingHeader::new(UiText::user(file_name(&folder.path)))
                .id_salt(&folder.path)
                .default_open(!self.closed.contains(&folder.path))
                .show(ui, |ui| self.folder_body(ui, lang, folder, false, edits));
            if header.header_response.clicked() && !self.closed.remove(&folder.path) {
                self.closed.insert(folder.path.clone());
            }
        }
        for file in &tree.files {
            ui.push_id(&file.path, |ui| self.file_body(ui, lang, file, edits));
        }
    }

    /// A file: its buttons, what is wrong in it, and its snippets.
    fn file_body(&mut self, ui: &mut Ui, lang: Lang, file: &FileNode, edits: &mut Edits) {
        ui.add_space(4.0);
        Frame::group(ui.style())
            .inner_margin(Margin::same(6))
            .show(ui, |ui| self.file_frame(ui, lang, file, edits));
    }

    /// The content of the frame of a file: its title with its buttons on the right,
    /// what is wrong in it, then its snippets, indented under the title.
    fn file_frame(&mut self, ui: &mut Ui, lang: Lang, file: &FileNode, edits: &mut Edits) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.show_label(UiText::user(&file.stem).strong());
            ui.show_label(UiText::user(".toml").weak().small());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if small_button(ui, label(Msg::Delete)) {
                    self.escape();
                    self.confirm = Some(Confirm::File(file.path.clone()));
                }
                if small_button(ui, label(Msg::Rename)) {
                    self.start_naming(NameTarget::RenameFile(file.path.clone()), file.stem.clone());
                }
                if small_button(ui, label(Msg::SnippetsNewSnippet)) {
                    self.escape();
                    self.draft = Some(Draft::new(file.path.clone()));
                }
            });
        });
        let path = &file.path;
        self.naming_row(
            ui,
            lang,
            |t| *t == NameTarget::RenameFile(path.clone()),
            edits,
        );
        self.confirm_row(
            ui,
            lang,
            |c| *c == Confirm::File(path.clone()),
            &file.stem,
            edits,
        );
        for notice in &file.notices {
            let text = notice_text(lang, notice);
            if notice.is_error() {
                error_label(ui, text);
            } else {
                warn_label(ui, text);
            }
        }
        let taken: Vec<String> = file.snippets.iter().map(|s| s.name.clone()).collect();
        // Indented under the title of the file, to tell its snippets from it.
        ui.indent(("snippets", &file.path), |ui| {
            if file.snippets.is_empty() {
                ui.show_label(label(Msg::SnippetsEmpty).weak().small());
            }
            for snippet in &file.snippets {
                let editing = self.draft.as_ref().is_some_and(|draft| {
                    draft.file == file.path && draft.current.as_deref() == Some(&snippet.name)
                });
                if editing {
                    self.form(ui, lang, &taken, edits);
                    continue;
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.show_label(UiText::user(&snippet.name));
                        if !snippet.description.is_empty() {
                            ui.show_label(UiText::user(&snippet.description).weak().small());
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if small_button(ui, label(Msg::Delete)) {
                            self.escape();
                            self.confirm = Some(Confirm::Snippet {
                                file: file.path.clone(),
                                name: snippet.name.clone(),
                            });
                        }
                        if small_button(ui, label(Msg::Edit)) {
                            self.escape();
                            self.draft = Some(Draft::of(file.path.clone(), snippet));
                        }
                    });
                });
                let wanted = Confirm::Snippet {
                    file: file.path.clone(),
                    name: snippet.name.clone(),
                };
                self.confirm_row(ui, lang, |c| *c == wanted, &snippet.name, edits);
            }
            if self
                .draft
                .as_ref()
                .is_some_and(|draft| draft.file == file.path && draft.current.is_none())
            {
                self.form(ui, lang, &taken, edits);
            }
        });
    }

    /// The form of the snippet being edited, `taken` being the names of the file.
    fn form(&mut self, ui: &mut Ui, lang: Lang, taken: &[String], edits: &mut Edits) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let field = |kind: SnippetLabel| label(Msg::SnippetLabel(kind));
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let error = self.draft_error;
        let (mut save, mut cancel) = (false, false);
        Frame::group(ui.style())
            .inner_margin(Margin::same(BOX_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                Grid::new("snippet_form")
                    .num_columns(2)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        ui.show_label(field(SnippetLabel::Name));
                        ui.vertical(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut draft.name).desired_width(FIELD_WIDTH),
                            );
                            hint(ui, lang, SnippetHint::Name);
                        });
                        ui.end_row();
                        ui.show_label(field(SnippetLabel::Command));
                        ui.vertical(|ui| {
                            let command = ui.add(
                                TextEdit::multiline(&mut draft.command)
                                    .font(TextStyle::Monospace)
                                    .desired_rows(COMMAND_ROWS)
                                    .desired_width(COMMAND_WIDTH),
                            );
                            if command.changed() {
                                draft.sync_params();
                            }
                            hint(ui, lang, SnippetHint::Command);
                        });
                        ui.end_row();
                        ui.show_label(field(SnippetLabel::Description));
                        ui.vertical(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut draft.description)
                                    .desired_width(FIELD_WIDTH),
                            );
                            hint(ui, lang, SnippetHint::Description);
                        });
                        ui.end_row();
                        ui.show_label(field(SnippetLabel::Tags));
                        ui.vertical(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut draft.tags).desired_width(FIELD_WIDTH),
                            );
                            hint(ui, lang, SnippetHint::Tags);
                        });
                        ui.end_row();
                        for (kind, text) in [
                            (SnippetLabel::Author, &mut draft.author),
                            (SnippetLabel::Url, &mut draft.url),
                            (SnippetLabel::Mail, &mut draft.mail),
                        ] {
                            ui.show_label(field(kind));
                            ui.vertical(|ui| {
                                ui.add(TextEdit::singleline(text).desired_width(FIELD_WIDTH));
                                if kind == SnippetLabel::Mail {
                                    hint(ui, lang, SnippetHint::Credits);
                                }
                            });
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                ui.show_label(field(SnippetLabel::Params).strong());
                if draft.params.is_empty() {
                    ui.show_label(label(Msg::SnippetParamsHint).weak().small());
                } else {
                    hint(ui, lang, SnippetHint::Params);
                    params_grid(ui, lang, &mut draft.params);
                }
                if let Some(problem) = error {
                    ui.add_space(4.0);
                    error_label(ui, label(name_msg(problem)));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    save = ui.show_button(label(Msg::SnippetSave)).clicked();
                    cancel = ui.show_button(label(Msg::Cancel)).clicked();
                    let more = label(Msg::HelpLearnMore).small();
                    if ui.show_link(more).clicked() {
                        edits.guide = Some((EDITOR_PAGE, "the-snippet-form"));
                    }
                });
            });
        if cancel {
            self.draft_error = None;
            return;
        }
        if save {
            match draft.op(taken) {
                Ok(op) => {
                    edits.snippet_ops.push(op);
                    self.draft_error = None;
                    return;
                }
                Err(problem) => self.draft_error = Some(problem),
            }
        }
        self.draft = Some(draft);
    }
}

/// The page of the guide on the snippet editor.
const EDITOR_PAGE: &str = "snippet-editor.md";

/// A short help under a field of the form.
fn hint(ui: &mut Ui, lang: Lang, hint: SnippetHint) {
    ui.show_label(i18n::text(lang, &Msg::SnippetHint(hint)).weak().small());
}

/// The parameters of the form: each with its default and its help.
fn params_grid(ui: &mut Ui, lang: Lang, params: &mut [ParamDraft]) {
    let label = |msg: Msg| i18n::text(lang, &msg);
    Grid::new("snippet_params")
        .num_columns(3)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            ui.show_label(UiText::default());
            ui.show_label(
                label(Msg::SnippetLabel(SnippetLabel::ParamDefault))
                    .weak()
                    .small(),
            );
            ui.show_label(
                label(Msg::SnippetLabel(SnippetLabel::ParamHelp))
                    .weak()
                    .small(),
            );
            ui.end_row();
            for param in params {
                ui.show_label(UiText::user(&param.name));
                ui.add(TextEdit::singleline(&mut param.default).desired_width(FIELD_WIDTH * 0.6));
                ui.add(TextEdit::singleline(&mut param.help).desired_width(FIELD_WIDTH));
                ui.end_row();
            }
        });
}

impl View {
    /// The snippets section: the switch of the project folders above the rest, the
    /// field adding a folder, then the tree of every root.
    pub(super) fn snippets_section(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let field = Field::SnippetsProject;
        let mut on = model.on(field);
        let text = RichText::new(i18n::text(lang, &Msg::Field(field))).strong();
        if ui.checkbox(&mut on, text).changed() {
            self.write_input(model, field, Input::Toggle(on), &mut edits.changes);
        }
        ui.indent("snippets_project_hint", |ui| {
            field_hint(ui, lang, field, &mut edits.help)
        });
        ui.add_space(12.0);
        self.snippets.add_folder_row(ui, lang, model, edits);
        if let Some(dir) = model.creatable_project() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .show_button(i18n::text(lang, &Msg::SnippetsCreateProjectDir))
                    .clicked()
                {
                    edits
                        .snippet_ops
                        .push(SnippetOp::CreateProjectDir(dir.clone()));
                }
                let home = model.snippet_env().home.as_deref();
                ui.show_label(UiText::user(shown_path(&dir, home)).weak().small());
            });
        }
        ui.add_space(12.0);
        for (index, root) in model.snippet_roots().iter().enumerate() {
            ui.push_id(("snippet_root", index), |ui| {
                self.snippets.root_box(ui, lang, model, root, edits);
            });
        }
    }
}

fn small_button(ui: &mut Ui, text: UiText) -> bool {
    ui.add(Button::new(text).small()).clicked()
}

fn name_msg(problem: NameProblem) -> Msg {
    match problem {
        NameProblem::Invalid => Msg::SnippetsNameInvalid,
        NameProblem::Taken => Msg::SnippetsNameTaken,
    }
}

fn notice_text(lang: Lang, notice: &Notice) -> UiText {
    match notice {
        Notice::Problem(problem) => UiText::user(problem.to_string()),
        Notice::Duplicate(name) => i18n::text(lang, &Msg::SnippetNoticeDuplicate(name.clone())),
        Notice::UnusedParam { snippet, param } => i18n::text(
            lang,
            &Msg::SnippetNoticeUnused {
                snippet: snippet.clone(),
                param: param.clone(),
            },
        ),
    }
}

fn parent_of(path: &Path) -> PathBuf {
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `path` with the home folder written `~`.
pub(super) fn shown_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_is_written_as_a_tilde() {
        let home = Path::new("/home/me");
        assert_eq!(shown_path(Path::new("/home/me"), Some(home)), "~");
        assert_eq!(
            shown_path(Path::new("/home/me/work/app"), Some(home)),
            "~/work/app"
        );
        assert_eq!(shown_path(Path::new("/srv/app"), Some(home)), "/srv/app");
        assert_eq!(shown_path(Path::new("/home/me/x"), None), "/home/me/x");
    }

    #[test]
    fn a_new_name_gives_the_operation_of_its_target() {
        let dir = std::env::temp_dir().join(format!("graphene-snippets-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("taken")).unwrap();
        let mut ui = SnippetsUi::default();
        let mut edits = Edits::default();

        ui.start_naming(NameTarget::NewFolder(dir.clone()), "taken".into());
        ui.confirm_naming(&mut edits);
        // Refused: the field stays, with its error.
        assert!(edits.snippet_ops.is_empty());
        assert_eq!(ui.naming.as_ref().unwrap().error, Some(NameProblem::Taken));

        ui.naming.as_mut().unwrap().text = " fresh ".into();
        ui.confirm_naming(&mut edits);
        assert_eq!(
            edits.snippet_ops,
            [SnippetOp::CreateFolder {
                parent: dir.clone(),
                name: "fresh".into()
            }]
        );
        assert!(ui.naming.is_none());

        // A rename that keeps the name changes nothing.
        ui.start_naming(NameTarget::RenameFolder(dir.join("taken")), "taken".into());
        ui.confirm_naming(&mut edits);
        assert_eq!(edits.snippet_ops.len(), 1);
        assert!(ui.naming.is_none());

        ui.start_naming(NameTarget::NewFile(dir.clone()), "git".into());
        ui.confirm_naming(&mut edits);
        assert_eq!(
            edits.snippet_ops[1],
            SnippetOp::CreateFile {
                folder: dir.clone(),
                name: "git".into()
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_confirmed_deletion_gives_its_operation_and_escape_drops_it() {
        let mut edits = Edits::default();
        let mut ui = SnippetsUi {
            confirm: Some(Confirm::Snippet {
                file: PathBuf::from("/s/a.toml"),
                name: "up".into(),
            }),
            ..SnippetsUi::default()
        };
        assert!(ui.escape());
        assert!(ui.confirm.is_none());
        assert!(!ui.escape());

        ui.confirm = Some(Confirm::File(PathBuf::from("/s/a.toml")));
        ui.confirm_delete(&mut edits);
        ui.confirm = Some(Confirm::Folder(PathBuf::from("/s/docker")));
        ui.confirm_delete(&mut edits);
        assert_eq!(
            edits.snippet_ops,
            [
                SnippetOp::DeleteFile(PathBuf::from("/s/a.toml")),
                SnippetOp::DeleteFolder(PathBuf::from("/s/docker")),
            ]
        );
    }

    #[test]
    fn starting_a_form_or_a_name_drops_what_was_pending() {
        let mut ui = SnippetsUi {
            confirm: Some(Confirm::File(PathBuf::from("/s/a.toml"))),
            ..SnippetsUi::default()
        };
        ui.start_naming(NameTarget::NewFile(PathBuf::from("/s")), String::new());
        assert!(ui.confirm.is_none() && ui.naming.is_some());
        ui.draft = Some(Draft::new(PathBuf::from("/s/a.toml")));
        assert!(ui.escape());
        assert!(ui.naming.is_none() && ui.draft.is_none());
    }
}
