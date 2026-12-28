use super::*;

#[test]
fn no_service_on_the_bus_means_no_keychain() {
    let unknown = || fdo::Error::ServiceUnknown("org.freedesktop.secrets".to_owned());
    for error in [
        Error::Unavailable,
        Error::ZbusFdo(unknown()),
        Error::Zbus(unknown().into()),
        Error::Zbus(zbus::Error::InputOutput(
            std::io::Error::from(std::io::ErrorKind::ConnectionRefused).into(),
        )),
    ] {
        assert_eq!(KeychainError::from(error), KeychainError::Unavailable);
    }
}

#[test]
fn a_closed_unlock_dialog_is_a_locked_keychain() {
    assert_eq!(KeychainError::from(Error::Prompt), KeychainError::Locked);
    assert_eq!(KeychainError::from(Error::Locked), KeychainError::Locked);
}

#[test]
fn no_item_is_a_missing_secret() {
    assert_eq!(KeychainError::from(Error::NoResult), KeychainError::Missing);
}

#[test]
fn another_error_keeps_what_the_system_says() {
    let error = Error::ZbusFdo(fdo::Error::AccessDenied("not allowed".to_owned()));
    assert!(matches!(
        KeychainError::from(error),
        KeychainError::Failed(detail) if detail.contains("not allowed")
    ));
}
