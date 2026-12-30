//! The user guide embedded in the binary: the pages of `docs/<lang>/`, the language
//! shown for each interface language, the anchors added to their headings and the
//! targets of their links.

use std::collections::HashMap;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::i18n::Lang;

/// Where the guide is read online: the development branch of the repository.
pub const ONLINE: &str = "https://github.com/marmotz/graphene-term/blob/develop";

/// The first page of the guide, its index.
pub const INDEX: &str = "README.md";

/// The welcome page, linked from the first steps window.
pub const WELCOME: &str = "welcome.md";

/// A page of the guide: its file name in `docs/<lang>/` and its Markdown.
type Page = (&'static str, &'static str);

/// Embeds the pages of `docs/$folder/`, in the order of its index.
macro_rules! pages {
    ($folder:literal) => {
        [
            (
                "README.md",
                include_str!(concat!("../../docs/", $folder, "/README.md")),
            ),
            (
                "welcome.md",
                include_str!(concat!("../../docs/", $folder, "/welcome.md")),
            ),
            (
                "installation.md",
                include_str!(concat!("../../docs/", $folder, "/installation.md")),
            ),
            (
                "getting-started.md",
                include_str!(concat!("../../docs/", $folder, "/getting-started.md")),
            ),
            (
                "command-blocks.md",
                include_str!(concat!("../../docs/", $folder, "/command-blocks.md")),
            ),
            (
                "input-editor.md",
                include_str!(concat!("../../docs/", $folder, "/input-editor.md")),
            ),
            (
                "tabs-and-panes.md",
                include_str!(concat!("../../docs/", $folder, "/tabs-and-panes.md")),
            ),
            (
                "profiles-and-layouts.md",
                include_str!(concat!("../../docs/", $folder, "/profiles-and-layouts.md")),
            ),
            (
                "selection-and-clipboard.md",
                include_str!(concat!(
                    "../../docs/",
                    $folder,
                    "/selection-and-clipboard.md"
                )),
            ),
            (
                "images-and-links.md",
                include_str!(concat!("../../docs/", $folder, "/images-and-links.md")),
            ),
            (
                "hints.md",
                include_str!(concat!("../../docs/", $folder, "/hints.md")),
            ),
            (
                "triggers.md",
                include_str!(concat!("../../docs/", $folder, "/triggers.md")),
            ),
            (
                "snippets.md",
                include_str!(concat!("../../docs/", $folder, "/snippets.md")),
            ),
            (
                "snippet-editor.md",
                include_str!(concat!("../../docs/", $folder, "/snippet-editor.md")),
            ),
            (
                "quick-terminal.md",
                include_str!(concat!("../../docs/", $folder, "/quick-terminal.md")),
            ),
            (
                "assistant.md",
                include_str!(concat!("../../docs/", $folder, "/assistant.md")),
            ),
            (
                "tmux.md",
                include_str!(concat!("../../docs/", $folder, "/tmux.md")),
            ),
            (
                "remote-control.md",
                include_str!(concat!("../../docs/", $folder, "/remote-control.md")),
            ),
            (
                "configuration.md",
                include_str!(concat!("../../docs/", $folder, "/configuration.md")),
            ),
            (
                "themes.md",
                include_str!(concat!("../../docs/", $folder, "/themes.md")),
            ),
            (
                "effects.md",
                include_str!(concat!("../../docs/", $folder, "/effects.md")),
            ),
            (
                "keybindings.md",
                include_str!(concat!("../../docs/", $folder, "/keybindings.md")),
            ),
        ]
    };
}

const EN: [Page; 22] = pages!("en");
const FR: [Page; 22] = pages!("fr");
const ES: [Page; 22] = pages!("es");
const DE: [Page; 22] = pages!("de");
const IT: [Page; 22] = pages!("it");

/// A language the guide is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuideLang {
    En,
    Fr,
    Es,
    De,
    It,
}

impl GuideLang {
    /// Every language of the guide.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "only the tests go through every language")
    )]
    pub const ALL: [GuideLang; 5] = [
        GuideLang::En,
        GuideLang::Fr,
        GuideLang::Es,
        GuideLang::De,
        GuideLang::It,
    ];

    /// The guide shown in the interface language `lang`: the one of its language.
    pub fn of(lang: Lang) -> GuideLang {
        match lang {
            Lang::EnUs | Lang::EnGb => GuideLang::En,
            Lang::Fr | Lang::FrCa => GuideLang::Fr,
            Lang::Es => GuideLang::Es,
            Lang::De => GuideLang::De,
            Lang::It => GuideLang::It,
        }
    }

    /// The folder of the guide in `docs/`.
    pub fn folder(self) -> &'static str {
        match self {
            GuideLang::En => "en",
            GuideLang::Fr => "fr",
            GuideLang::Es => "es",
            GuideLang::De => "de",
            GuideLang::It => "it",
        }
    }

    /// The pages, in the order of the index.
    pub fn pages(self) -> &'static [Page] {
        match self {
            GuideLang::En => &EN,
            GuideLang::Fr => &FR,
            GuideLang::Es => &ES,
            GuideLang::De => &DE,
            GuideLang::It => &IT,
        }
    }

    /// The Markdown of the page `file`, and the name of the page as the guide holds it.
    pub fn page(self, file: &str) -> Option<Page> {
        self.pages().iter().copied().find(|(name, _)| *name == file)
    }

    /// The address of the page `file` online.
    pub fn online(self, file: &str) -> String {
        format!("{ONLINE}/docs/{}/{file}", self.folder())
    }
}

/// The address online of the journal of the versions, in English for every language.
pub fn changelog_online() -> String {
    format!("{ONLINE}/CHANGELOG.md")
}

/// The title of a page: the text of its first top-level heading.
pub fn title(markdown: &str) -> Option<String> {
    headings(markdown)
        .into_iter()
        .find(|heading| heading.level == 1)
        .map(|heading| heading.text)
}

/// A heading of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Heading {
    level: u8,
    /// Its text, without the Markdown marks.
    text: String,
    /// Byte offset of the end of its first line, where its anchor goes.
    line_end: usize,
}

/// The headings of `markdown`, in order. Read by a Markdown parser: a line of a code
/// block that looks like a heading is not one.
fn headings(markdown: &str) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut current: Option<Heading> = None;
    for (event, range) in Parser::new(markdown).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                let start = range.start;
                let line_end = markdown[start..]
                    .find('\n')
                    .map_or(markdown.len(), |end| start + end);
                current = Some(Heading {
                    level: level as u8,
                    text: String::new(),
                    line_end,
                });
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some(heading) = current.as_mut() {
                    heading.text.push_str(&text);
                }
            }
            Event::End(TagEnd::Heading(_)) => headings.extend(current.take()),
            _ => {}
        }
    }
    headings
}

/// The anchor GitHub gives a heading of `text`: lowercase, the punctuation dropped but
/// `-` and `_`, each space a `-`.
pub fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// `markdown` with the anchor GitHub gives each heading written after it (`{#slug}`),
/// the second heading of the same slug suffixed `-1`, the third `-2`: the form the
/// Markdown view scrolls to. The files of the repository have none, GitHub would show
/// them.
pub fn with_anchors(markdown: &str) -> String {
    let mut text = String::with_capacity(markdown.len() + 1024);
    let mut copied = 0;
    for (heading, anchor) in anchored(markdown) {
        let line = markdown[copied..heading.line_end].trim_end();
        text.push_str(line);
        text.push_str(" {#");
        text.push_str(&anchor);
        text.push('}');
        copied = heading.line_end;
    }
    text.push_str(&markdown[copied..]);
    text
}

/// The headings of `markdown`, each with the anchor GitHub gives it: its slug, the
/// second heading of the same slug suffixed `-1`, the third `-2`.
fn anchored(markdown: &str) -> Vec<(Heading, String)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    headings(markdown)
        .into_iter()
        .map(|heading| {
            let base = slug(&heading.text);
            let count = seen.entry(base.clone()).or_default();
            let anchor = match *count {
                0 => base,
                n => format!("{base}-{n}"),
            };
            *count += 1;
            (heading, anchor)
        })
        .collect()
}

/// The anchor of the reference of the setting `key` of the table `table` in `markdown`,
/// the configuration page of a language: the heading of the table (`` `[font]` `` for
/// `["font"]`), written the same in every language; for a key outside any table
/// (`language`), the heading above the first row of its table, whose text is
/// translated.
pub fn setting_anchor(markdown: &str, table: &[&str], key: &str) -> Option<String> {
    let anchored = anchored(markdown);
    if !table.is_empty() {
        let text = format!("[{}]", table.join("."));
        return anchored
            .into_iter()
            .find(|(heading, _)| heading.text == text)
            .map(|(_, anchor)| anchor);
    }
    let row = format!("| `{key}`");
    let mut offset = 0;
    let row_start = markdown.split_inclusive('\n').find_map(|line| {
        let start = offset;
        offset += line.len();
        line.trim_start().starts_with(&row).then_some(start)
    })?;
    anchored
        .into_iter()
        .take_while(|(heading, _)| heading.line_end < row_start)
        .last()
        .map(|(_, anchor)| anchor)
}

/// The anchor, in `markdown`, of the heading at the place `anchor` has in `english`:
/// the same page in two languages has the same headings, at the same levels and in the
/// same order. `None` when `english` has no such heading, or `markdown` none at its
/// place and level.
pub fn translated_anchor(english: &str, markdown: &str, anchor: &str) -> Option<String> {
    let english = anchored(english);
    let index = english.iter().position(|(_, found)| found == anchor)?;
    let level = english[index].0.level;
    anchored(markdown)
        .into_iter()
        .nth(index)
        .filter(|(heading, _)| heading.level == level)
        .map(|(_, anchor)| anchor)
}

/// Where a link of the guide leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// A page of the guide, at a heading.
    Page {
        page: &'static str,
        anchor: Option<String>,
    },
    /// An address opened in the browser.
    Browser(String),
}

/// Anchors of headings renamed since a release, which the journal of the released
/// versions still links: page, former anchor, new one. `scripts/changeset.mjs` has the
/// same list.
const RENAMED_ANCHORS: [(&str, &str, &str); 1] =
    [("configuration.md", "settings-tab", "settings-window")];

/// `anchor` of `page`, under its name of today.
fn current_anchor(page: &str, anchor: Option<String>) -> Option<String> {
    anchor.map(|anchor| {
        RENAMED_ANCHORS
            .iter()
            .find(|(renamed, former, _)| *renamed == page && *former == anchor)
            .map_or(anchor, |(_, _, new)| (*new).to_owned())
    })
}

/// Where the link `url` of the page `page` of the guide in `lang` leads: a page of the
/// same guide opens in the panel; any other file of the repository (a page in another
/// language, the contributor documentation) opens online; an address opens as is.
pub fn resolve(lang: GuideLang, page: &'static str, url: &str) -> LinkTarget {
    if url.contains("://") || url.starts_with("mailto:") {
        return LinkTarget::Browser(url.to_owned());
    }
    let (path, anchor) = match url.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.to_owned())),
        None => (url, None),
    };
    if path.is_empty() {
        let anchor = current_anchor(page, anchor);
        return LinkTarget::Page { page, anchor };
    }
    let mut parts: Vec<&str> = vec!["docs", lang.folder()];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let in_repository = parts.join("/");
    let own = format!("docs/{}/", lang.folder());
    if let Some(file) = in_repository.strip_prefix(&own)
        && let Some((page, _)) = lang.page(file)
    {
        let anchor = current_anchor(page, anchor);
        return LinkTarget::Page { page, anchor };
    }
    let mut online = format!("{ONLINE}/{in_repository}");
    if path.ends_with('/') {
        online.push('/');
    }
    if let Some(anchor) = anchor {
        online.push('#');
        online.push_str(&anchor);
    }
    LinkTarget::Browser(online)
}

#[cfg(test)]
mod tests;
