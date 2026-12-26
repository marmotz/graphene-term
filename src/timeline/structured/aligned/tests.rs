use super::*;

fn read(text: &str) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    parse(text).map(|table| {
        let rows = table.rows.into_iter().map(|row| row.cells).collect();
        (table.columns, rows)
    })
}

fn strings(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|&cell| cell.to_owned()).collect()
}

#[test]
fn ps_aux() {
    let text = "\
USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND
root           1  0.0  0.0 168140 11892 ?        Ss   Dec01   0:05 /sbin/init splash
marmotz    41235 12.5  1.3  22980  6020 pts/0    R+   10:12   0:00 ps aux
";
    let (columns, rows) = read(text).unwrap_or_default();
    assert_eq!(
        columns,
        strings(&[
            "USER", "PID", "%CPU", "%MEM", "VSZ", "RSS", "TTY", "STAT", "START", "TIME", "COMMAND"
        ])
    );
    assert_eq!(
        rows.first(),
        Some(&strings(&[
            "root",
            "1",
            "0.0",
            "0.0",
            "168140",
            "11892",
            "?",
            "Ss",
            "Dec01",
            "0:05",
            "/sbin/init splash"
        ]))
    );
    assert_eq!(rows.len(), 2);
}

#[test]
fn docker_ps() {
    let text = "\
CONTAINER ID   IMAGE          COMMAND                  CREATED       STATUS       PORTS                  NAMES
4c01db0b339c   nginx:latest   \"/docker-entrypoint.…\"   2 hours ago   Up 2 hours   0.0.0.0:8080->80/tcp   web
d7886598dbe2   redis:7        \"docker-entrypoint.s…\"   5 hours ago   Up 5 hours                          cache
";
    let (columns, rows) = read(text).unwrap_or_default();
    assert_eq!(
        columns,
        strings(&[
            "CONTAINER ID",
            "IMAGE",
            "COMMAND",
            "CREATED",
            "STATUS",
            "PORTS",
            "NAMES"
        ])
    );
    assert_eq!(
        rows.get(1),
        Some(&strings(&[
            "d7886598dbe2",
            "redis:7",
            "\"docker-entrypoint.s…\"",
            "5 hours ago",
            "Up 5 hours",
            "",
            "cache"
        ]))
    );
}

#[test]
fn kubectl_get_pods() {
    let text = "\
NAME                     READY   STATUS             RESTARTS      AGE
nginx-7c5ddbdf54-abcde   1/1     Running            1 (2d ago)    3d
api-6d4b75cb6d-xyz12     0/1     CrashLoopBackOff   42 (5m ago)   12h
";
    let (columns, rows) = read(text).unwrap_or_default();
    assert_eq!(
        columns,
        strings(&["NAME", "READY", "STATUS", "RESTARTS", "AGE"])
    );
    assert_eq!(
        rows.get(1),
        Some(&strings(&[
            "api-6d4b75cb6d-xyz12",
            "0/1",
            "CrashLoopBackOff",
            "42 (5m ago)",
            "12h"
        ]))
    );
}

#[test]
fn the_last_column_keeps_its_spaces_and_rows_keep_their_text() {
    let text = "ID  TITLE\n1   a b  c\n2   d e  f   \n3\n";
    let table = parse(text);
    let rows = table.map(|table| {
        table
            .rows
            .iter()
            .map(|row| (row.cells.join("|"), text[row.source.clone()].to_owned()))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        rows,
        Some(vec![
            ("1|a b  c".to_owned(), "1   a b  c".to_owned()),
            ("2|d e  f".to_owned(), "2   d e  f   ".to_owned()),
            ("3|".to_owned(), "3".to_owned()),
        ])
    );
}

#[test]
fn wide_characters_count_for_two_columns() {
    let (columns, rows) = read("NAME  SIZE\n日本  12\nab    3\n").unwrap_or_default();
    assert_eq!(columns, strings(&["NAME", "SIZE"]));
    assert_eq!(rows.first(), Some(&strings(&["日本", "12"])));
}

#[test]
fn other_texts_are_refused() {
    let ls = "\
total 48
drwxr-xr-x  2 user user  4096 Dec  1 10:00 src
-rw-r--r--  1 user user 11892 Dec  1 10:00 Cargo.toml
";
    assert_eq!(read(ls), None);
    let prose = "The build finished without errors.\nRun the tests before you push.\n";
    assert_eq!(read(prose), None);
    // A numeric header, a lone header, a blank line between two blocks.
    assert_eq!(read("NAME  42\na     1\n"), None);
    assert_eq!(read("NAME  SIZE\n"), None);
    assert_eq!(read("NAME  SIZE\n\na     1\n"), None);
    assert_eq!(read(""), None);
}
