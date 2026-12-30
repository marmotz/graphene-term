use super::*;

#[test]
fn errors_of_the_secret_service_are_mapped() {
    // No service on the bus: no keychain.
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
    // A closed unlock dialog is a locked keychain.
    assert_eq!(KeychainError::from(Error::Prompt), KeychainError::Locked);
    assert_eq!(KeychainError::from(Error::Locked), KeychainError::Locked);
    assert_eq!(KeychainError::from(Error::NoResult), KeychainError::Missing);
    // Another error keeps what the system says.
    let error = Error::ZbusFdo(fdo::Error::AccessDenied("not allowed".to_owned()));
    assert!(matches!(
        KeychainError::from(error),
        KeychainError::Failed(detail) if detail.contains("not allowed")
    ));
}
