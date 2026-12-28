use super::*;

fn codes(blocks: &[Block]) -> Vec<(&str, bool)> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Code(code) => Some((code.text.as_str(), code.command)),
            _ => None,
        })
        .collect()
}

fn text(inline: &Inline) -> String {
    inline.spans.iter().map(|span| span.text.as_str()).collect()
}

#[test]
fn an_answer_received_in_pieces_offers_a_command_only_once_whole() {
    let answer = "Run:\n\n```sh\nrm -rf build\n```\n\nThen:\n\n~~~~bash\nmake\n~~~~\n";
    let mut offered = Vec::new();
    for end in 0..=answer.len() {
        for (code, command) in codes(&parse(&answer[..end])) {
            if command {
                offered.push(code.to_owned());
            }
        }
    }
    offered.dedup();
    // No prefix of a command is ever offered.
    assert!(
        offered
            .iter()
            .all(|command| command == "rm -rf build" || command == "make"),
        "{offered:?}"
    );
    assert_eq!(
        codes(&parse(answer)),
        [("rm -rf build", true), ("make", true)]
    );
    assert_eq!(
        codes(&parse("```sh\nrm -rf /tmp/x")),
        [("rm -rf /tmp/x", false)]
    );
}

#[test]
fn only_shell_blocks_are_commands() {
    for (markdown, command) in [
        ("```zsh\nls\n```", true),
        ("``` SH title\nls\n```", true),
        ("> ```fish\n> ls\n> ```", true),
        ("```\nls\n```", false),
        ("```rust\nls\n```", false),
        ("    ls", false),
        ("```sh\n\n```", false),
        ("````sh\nls\n```", false),
    ] {
        let blocks = parse(markdown);
        let blocks = match blocks.first() {
            Some(Block::Quote(inner)) => inner,
            _ => &blocks,
        };
        assert_eq!(codes(blocks)[0].1, command, "{markdown:?}");
    }
}

#[test]
fn styles_lists_and_quotes_are_read() {
    let blocks = parse("# Title\n\nSome **bold** *it* `code`.\n\n2. a\n3. b\n\n> quoted\n\n---");
    assert!(matches!(&blocks[0], Block::Heading(inline) if text(inline) == "Title"));
    let Block::Paragraph(inline) = &blocks[1] else {
        panic!("{blocks:?}");
    };
    let find = |needle: &str| inline.spans.iter().find(|span| span.text == needle);
    assert!(find("bold").is_some_and(|span| span.bold && !span.italic));
    assert!(find("it").is_some_and(|span| span.italic));
    assert!(find("code").is_some_and(|span| span.code));
    assert!(matches!(&blocks[2], Block::List { start: Some(2), items } if items.len() == 2));
    assert!(matches!(&blocks[3], Block::Quote(inner) if inner.len() == 1));
    assert_eq!(blocks[4], Block::Rule);
}

#[test]
fn images_and_html_stay_text_and_links_keep_their_address() {
    let blocks = parse(
        "![alt](http://x/i.png) <b>no</b> [here](https://a.example) [again](https://a.example)\n\n<div>raw</div>\n",
    );
    let Block::Paragraph(inline) = &blocks[0] else {
        panic!("{blocks:?}");
    };
    assert_eq!(text(inline), "![alt](http://x/i.png) <b>no</b> here again");
    assert_eq!(inline.links(), ["https://a.example"]);
    assert!(matches!(&blocks[1], Block::Paragraph(inline) if text(inline) == "<div>raw</div>"));
    assert!(openable("HTTPS://a.example") && openable("http://a"));
    assert!(!openable("file:///etc/passwd") && !openable("javascript:x"));
}

#[test]
fn deep_nesting_is_flattened() {
    let markdown = format!("{}text", "> ".repeat(5000));
    let mut blocks = parse(&markdown);
    let mut depth = 0;
    while let Some(Block::Quote(inner)) = blocks.first() {
        blocks = inner.clone();
        depth += 1;
    }
    assert_eq!(depth, MAX_DEPTH);
    assert!(matches!(&blocks[0], Block::Paragraph(inline) if text(inline) == "text"));
}

#[test]
fn a_command_is_inserted_only_when_it_cannot_run_by_itself() {
    let prompt = Prompt {
        editing: true,
        bracketed: false,
        runnable: false,
    };
    let bracketed = Prompt {
        bracketed: true,
        ..prompt
    };
    // Trailing line breaks would run it.
    assert_eq!(insertion("ls\r\n\n", prompt), Ok("ls".to_owned()));
    assert_eq!(insertion("a\tb", prompt), Ok("a\tb".to_owned()));
    assert_eq!(insertion("a\nb", prompt), Err(Refusal::SeveralLines));
    assert_eq!(insertion("a\r\nb\n", bracketed), Ok("a\nb".to_owned()));
    for command in ["a\rb", "a\x1b[201~b", "a\x03", "a\x7f", "a\u{9b}b"] {
        for at in [prompt, bracketed] {
            assert_eq!(
                insertion(command, at),
                Err(Refusal::ControlCharacter),
                "{command:?}"
            );
        }
    }
    // A running command, or a shell without the integration.
    let running = Prompt {
        editing: false,
        bracketed: true,
        runnable: true,
    };
    assert_eq!(insertion("ls", running), Err(Refusal::NotAtPrompt));
}

#[test]
fn a_command_runs_only_in_a_shell_which_puts_the_typed_line_aside() {
    let prompt = Prompt {
        editing: true,
        bracketed: true,
        runnable: true,
    };
    assert_eq!(execution("a\nb\n", prompt), Ok("a\nb".to_owned()));
    let kept = Prompt {
        runnable: false,
        ..prompt
    };
    assert_eq!(execution("ls", kept), Err(Refusal::CannotKeepLine));
    // The conditions of an insertion hold too.
    let running = Prompt {
        editing: false,
        ..prompt
    };
    assert_eq!(execution("ls", running), Err(Refusal::NotAtPrompt));
    assert_eq!(execution("a\x03", prompt), Err(Refusal::ControlCharacter));
}

#[test]
fn a_command_with_hidden_characters_is_refused_whatever_the_shell() {
    let ready = Prompt {
        editing: true,
        bracketed: true,
        runnable: true,
    };
    let busy = Prompt::default();
    for command in ["ls \u{202E}fr-", "r\u{200B}m x", "a\x03\u{2066}"] {
        for at in [ready, busy] {
            assert_eq!(
                insertion(command, at),
                Err(Refusal::HiddenCharacter),
                "{command:?}"
            );
            assert_eq!(
                execution(command, at),
                Err(Refusal::HiddenCharacter),
                "{command:?}"
            );
        }
    }
}
