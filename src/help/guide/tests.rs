use std::collections::BTreeSet;

use super::*;

#[test]
fn the_journal_online_is_the_english_file_of_the_repository() {
    assert_eq!(changelog_online(), format!("{ONLINE}/CHANGELOG.md"));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("CHANGELOG.md");
    assert!(path.exists());
}

const REFERENCE: &str = "# Configuration

## Settings reference

### General

| Setting    | Default |
|------------|---------|
| `language` | `auto`  |

### `[font]`

| Setting | Default |
|---------|---------|
| `size`  | `14`    |

#### `[notifications.rate_limit]`

```toml
| `language` | in a code block |
```

### `[font]`
";

#[test]
fn a_translated_heading_is_found_at_the_place_of_the_english_one() {
    let english = "# Tabs\n\n## Panes\n\n```\n## Not a heading\n```\n\n## Zoom\n";
    let german = "# Tabs\n\n## Bereiche\n\n## Zoomen\n";
    assert_eq!(
        translated_anchor(english, german, "zoom").as_deref(),
        Some("zoomen")
    );
    assert_eq!(
        translated_anchor(english, german, "panes").as_deref(),
        Some("bereiche")
    );
    assert_eq!(translated_anchor(english, german, "broadcast"), None);
    let shifted = "# Tabs\n\n### Bereiche\n\n## Zoomen\n";
    assert_eq!(
        translated_anchor(english, shifted, "panes"),
        None,
        "a heading of another level is not the same heading"
    );
    assert_eq!(translated_anchor(english, "# Tabs\n", "zoom"), None);
}

#[test]
fn a_setting_of_a_table_is_at_the_heading_of_its_table() {
    assert_eq!(
        setting_anchor(REFERENCE, &["font"], "size").as_deref(),
        Some("font")
    );
    assert_eq!(
        setting_anchor(REFERENCE, &["notifications", "rate_limit"], "per_second").as_deref(),
        Some("notificationsrate_limit")
    );
    assert_eq!(setting_anchor(REFERENCE, &["cursor"], "shape"), None);
}

#[test]
fn a_setting_out_of_any_table_is_at_the_heading_above_its_row() {
    assert_eq!(
        setting_anchor(REFERENCE, &[], "language").as_deref(),
        Some("general")
    );
    let german = REFERENCE.replace("### General", "### Allgemein");
    assert_eq!(
        setting_anchor(&german, &[], "language").as_deref(),
        Some("allgemein")
    );
    assert_eq!(setting_anchor(REFERENCE, &[], "missing"), None);
}

#[test]
fn the_pages_are_exactly_the_files_of_each_folder() {
    for lang in GuideLang::ALL {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs")
            .join(lang.folder());
        let files: BTreeSet<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".md"))
            .collect();
        let pages: BTreeSet<String> = lang
            .pages()
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        assert_eq!(pages, files, "{lang:?}");
        // Each page holds the text of the file of its name.
        for (name, markdown) in lang.pages() {
            let text = std::fs::read_to_string(dir.join(name)).unwrap();
            assert_eq!(*markdown, text, "{lang:?} {name}");
        }
    }
}

#[test]
fn every_page_has_a_title() {
    for lang in GuideLang::ALL {
        for (name, markdown) in lang.pages() {
            assert!(title(markdown).is_some(), "{lang:?} {name}");
        }
    }
}

#[test]
fn each_interface_language_shows_the_guide_of_its_language() {
    assert_eq!(GuideLang::of(Lang::EnUs), GuideLang::En);
    assert_eq!(GuideLang::of(Lang::EnGb), GuideLang::En);
    assert_eq!(GuideLang::of(Lang::Fr), GuideLang::Fr);
    assert_eq!(GuideLang::of(Lang::FrCa), GuideLang::Fr);
    assert_eq!(GuideLang::of(Lang::Es), GuideLang::Es);
    assert_eq!(GuideLang::of(Lang::De), GuideLang::De);
    assert_eq!(GuideLang::of(Lang::It), GuideLang::It);
}

/// The shape of a page: the level of each heading, in order, and its number of
/// tables.
fn shape(markdown: &str) -> (Vec<u8>, usize) {
    let levels = headings(markdown)
        .into_iter()
        .map(|heading| heading.level)
        .collect();
    let tables = Parser::new_ext(markdown, pulldown_cmark::Options::ENABLE_TABLES)
        .filter(|event| matches!(event, Event::Start(Tag::Table(_))))
        .count();
    (levels, tables)
}

#[test]
fn every_language_has_the_pages_and_the_structure_of_the_english_guide() {
    for lang in GuideLang::ALL {
        let names: Vec<&str> = lang.pages().iter().map(|(name, _)| *name).collect();
        let english: Vec<&str> = GuideLang::En
            .pages()
            .iter()
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(names, english, "{lang:?}");
        for &(name, markdown) in lang.pages() {
            let (_, english) = GuideLang::En.page(name).unwrap();
            assert_eq!(shape(markdown), shape(english), "{lang:?} {name}");
        }
    }
}

#[test]
fn every_page_links_to_the_four_other_languages() {
    for lang in GuideLang::ALL {
        for &(name, markdown) in lang.pages() {
            let first_line = markdown.lines().next().unwrap_or_default();
            for other in GuideLang::ALL {
                let link = format!("(../{}/{name})", other.folder());
                assert_eq!(
                    first_line.contains(&link),
                    other != lang,
                    "{lang:?} {name}: {other:?}"
                );
            }
        }
    }
}

#[test]
fn slugs_are_those_of_github() {
    assert_eq!(slug("Settings tab"), "settings-tab");
    assert_eq!(slug("[font]"), "font");
    assert_eq!(
        slug("[notifications.rate_limit]"),
        "notificationsrate_limit"
    );
    assert_eq!(slug("Onglet des paramètres"), "onglet-des-paramètres");
    assert_eq!(slug("What's new?"), "whats-new");
    assert_eq!(slug("A - B"), "a---b");
}

#[test]
fn every_heading_gets_its_anchor_and_duplicates_a_suffix() {
    for (markdown, anchored) in [
        (
            "# Title\n\nText.\n\n## `[font]`\n\n## Usage\n\n### Usage\n\n## Usage\n",
            "# Title {#title}\n\nText.\n\n## `[font]` {#font}\n\n## Usage {#usage}\n\n\
             ### Usage {#usage-1}\n\n## Usage {#usage-2}\n",
        ),
        // The lines of a code block are not headings.
        (
            "# Configuration\n\n```toml\n# [font]\n## Size in points\n```\n",
            "# Configuration {#configuration}\n\n```toml\n# [font]\n## Size in points\n```\n",
        ),
        // A heading at the end of the file, without a line break.
        ("Text.\n\n## End", "Text.\n\n## End {#end}"),
    ] {
        assert_eq!(with_anchors(markdown), anchored, "{markdown:?}");
    }
}

#[test]
fn the_anchors_used_by_the_guide_exist() {
    for lang in GuideLang::ALL {
        let anchored: std::collections::HashMap<&str, String> = lang
            .pages()
            .iter()
            .map(|&(name, markdown)| (name, with_anchors(markdown)))
            .collect();
        for &(page, markdown) in lang.pages() {
            for (event, _) in Parser::new(markdown).into_offset_iter() {
                let Event::Start(Tag::Link { dest_url, .. }) = event else {
                    continue;
                };
                let LinkTarget::Page {
                    page: target,
                    anchor: Some(anchor),
                } = resolve(lang, page, &dest_url)
                else {
                    continue;
                };
                let wanted = format!("{{#{anchor}}}");
                assert!(
                    anchored[target].contains(&wanted),
                    "{lang:?} {page}: {dest_url}"
                );
            }
        }
    }
}

#[test]
fn links_to_the_guide_open_in_the_panel() {
    let en = GuideLang::En;
    assert_eq!(
        resolve(en, "README.md", "installation.md"),
        LinkTarget::Page {
            page: "installation.md",
            anchor: None
        }
    );
    assert_eq!(
        resolve(en, "README.md", "configuration.md#font"),
        LinkTarget::Page {
            page: "configuration.md",
            anchor: Some("font".to_owned())
        }
    );
    assert_eq!(
        resolve(en, "configuration.md", "#settings-window"),
        LinkTarget::Page {
            page: "configuration.md",
            anchor: Some("settings-window".to_owned())
        }
    );
    assert_eq!(
        resolve(en, "README.md", "./themes.md"),
        LinkTarget::Page {
            page: "themes.md",
            anchor: None
        }
    );
}

#[test]
fn links_out_of_the_guide_open_online() {
    let en = GuideLang::En;
    assert_eq!(
        resolve(en, "README.md", "../fr/README.md"),
        LinkTarget::Browser(format!("{ONLINE}/docs/fr/README.md"))
    );
    assert_eq!(
        resolve(en, "README.md", "../README.md"),
        LinkTarget::Browser(format!("{ONLINE}/docs/README.md"))
    );
    assert_eq!(
        resolve(
            en,
            "configuration.md",
            "../../i18n/CONTRIBUTING.md#fix-a-translation"
        ),
        LinkTarget::Browser(format!("{ONLINE}/i18n/CONTRIBUTING.md#fix-a-translation"))
    );
    assert_eq!(
        resolve(en, "themes.md", "../../themes/"),
        LinkTarget::Browser(format!("{ONLINE}/themes/"))
    );
    assert_eq!(
        resolve(en, "README.md", "https://toml.io"),
        LinkTarget::Browser("https://toml.io".to_owned())
    );
    assert_eq!(
        resolve(GuideLang::Fr, "README.md", "unknown.md"),
        LinkTarget::Browser(format!("{ONLINE}/docs/fr/unknown.md"))
    );
    assert_eq!(
        GuideLang::Fr.online("themes.md"),
        format!("{ONLINE}/docs/fr/themes.md")
    );
}

#[test]
fn a_link_to_a_renamed_heading_leads_to_its_new_anchor() {
    let (page, _) = GuideLang::En
        .page("configuration.md")
        .expect("the configuration page");
    for (from, url) in [
        ("configuration.md", "#settings-tab"),
        ("README.md", "configuration.md#settings-tab"),
    ] {
        assert_eq!(
            resolve(GuideLang::En, from, url),
            LinkTarget::Page {
                page,
                anchor: Some("settings-window".to_owned())
            }
        );
    }
}
