use super::*;

fn sources<'a>(table: &Table, text: &'a str) -> Vec<&'a str> {
    table
        .rows
        .iter()
        .map(|row| &text[row.source.clone()])
        .collect()
}

#[test]
fn quotes_and_line_breaks_stay_in_their_record() {
    let text = "name,note\r\n\"Doe, J\",\"two\nlines\"\r\n\nx,\"say \"\"hi\"\"\"\n";
    let table = parse_delimited(text, b',');
    let rows = table.as_ref().map(|table| {
        table
            .rows
            .iter()
            .map(|row| row.cells.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        rows,
        Some(vec![
            vec!["Doe, J".to_owned(), "two\nlines".to_owned()],
            vec!["x".to_owned(), "say \"hi\"".to_owned()],
        ])
    );
    assert_eq!(
        table.map(|table| sources(&table, text)),
        Some(vec!["\"Doe, J\",\"two\nlines\"", "x,\"say \"\"hi\"\"\""])
    );
}

#[test]
fn columns_are_typed() {
    let text = "id,size,word,empty\n1,2.5,inf,\n2,,3,\n";
    let kinds = parse_delimited(text, b',').map(|table| table.kinds);
    assert_eq!(
        kinds,
        Some(vec![
            ColumnKind::Number,
            ColumnKind::Number,
            ColumnKind::Text,
            ColumnKind::Text,
        ])
    );
}

#[test]
fn unequal_or_single_fields_are_refused() {
    assert_eq!(parse_delimited("a,b\n1,2,3\n", b','), None);
    assert_eq!(parse_delimited("a,b\n1\n", b','), None);
    assert_eq!(parse_delimited("a\nb\n", b','), None);
    assert_eq!(parse_delimited("a,b\n", b','), None);
    assert_eq!(parse_delimited("", b','), None);
}
