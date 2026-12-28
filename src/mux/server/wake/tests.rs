use super::*;

#[test]
fn written_bytes_come_out_as_events() {
    let wake = Wake::new().unwrap();
    assert_eq!(wake.drain(), Events::default());
    wake.notifier().unwrap().session_end();
    wake.notifier().unwrap().tray();
    wake.notifier().unwrap().replay();
    write_byte(wake.write.as_raw_fd(), CHILD);
    assert_eq!(
        wake.drain(),
        Events {
            child: true,
            session_end: true,
            tray: true,
        }
    );
    assert_eq!(wake.drain(), Events::default());
}
