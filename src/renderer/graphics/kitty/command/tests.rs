use super::*;

#[test]
fn parse_reads_the_keys_and_keeps_the_defaults() {
    let (cmd, data) =
        parse(b"a=T,f=100,t=d,i=7,p=3,c=4,r=2,C=1,U=1,z=-5,q=2,m=1,o=z,X=9;QUJD").unwrap();
    assert_eq!(data, b"QUJD");
    assert_eq!(
        cmd,
        Command {
            action: b'T',
            format: 100,
            id: 7,
            placement: 3,
            cols: 4,
            rows: 2,
            keep_cursor: true,
            unicode: true,
            z: -5,
            quiet: 2,
            more: true,
            compression: b'z',
            big_x: 9,
            ..Command::default()
        }
    );

    let (cmd, data) = parse(b"").unwrap();
    assert!(data.is_empty());
    assert_eq!(
        (cmd.action, cmd.format, cmd.medium, cmd.delete),
        (b't', 32, b'd', b'a')
    );
}

#[test]
fn parse_refuses_malformed_keys_and_values() {
    for payload in [&b"i=x"[..], b"a=Tt", b"z=1.5", b"i", b"i=-1"] {
        let err = parse(payload).unwrap_err();
        assert_eq!(err.code, "EINVAL", "{}", text(payload));
    }
}
