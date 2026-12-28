use std::collections::BTreeSet;

use crate::assistant::answer::Refusal;
use crate::assistant::image::ImageError;
use crate::assistant::provider::{Addition, Failure};
use crate::i18n::AssistantMsg;
use crate::platform::keychain::KeychainError;

/// A message of every variant, and of every value which has its own identifier: the
/// tests of `i18n` check their texts.
pub(in crate::i18n) fn all_messages() -> Vec<AssistantMsg> {
    vec![
        AssistantMsg::Explain,
        AssistantMsg::Fix,
        AssistantMsg::Suggest,
        AssistantMsg::AskAbout,
        AssistantMsg::Title,
        AssistantMsg::Local,
        AssistantMsg::Remote,
        AssistantMsg::Checking,
        AssistantMsg::NoProvider,
        AssistantMsg::You,
        AssistantMsg::Sent,
        AssistantMsg::WillSend,
        AssistantMsg::History,
        AssistantMsg::SendClear { number: 2 },
        AssistantMsg::SecretsHint,
        AssistantMsg::AlsoSends {
            list: "the date".into(),
        },
        AssistantMsg::Addition(Addition::AccountEmail),
        AssistantMsg::Addition(Addition::WorkingDirectory),
        AssistantMsg::Addition(Addition::System),
        AssistantMsg::Addition(Addition::Shell),
        AssistantMsg::Addition(Addition::Model),
        AssistantMsg::Addition(Addition::Date),
        AssistantMsg::Addition(Addition::CodexInstructions),
        AssistantMsg::Placeholder,
        AssistantMsg::Send,
        AssistantMsg::Waiting,
        AssistantMsg::Cancelled,
        AssistantMsg::Insert,
        AssistantMsg::Refusal(Refusal::HiddenCharacter),
        AssistantMsg::Refusal(Refusal::NotAtPrompt),
        AssistantMsg::Refusal(Refusal::ControlCharacter),
        AssistantMsg::Refusal(Refusal::SeveralLines),
        AssistantMsg::Refusal(Refusal::CannotKeepLine),
        AssistantMsg::Execute,
        AssistantMsg::DefaultModel,
        AssistantMsg::ImageError(ImageError::NotAccepted),
        AssistantMsg::ImageError(ImageError::TooMany),
        AssistantMsg::ImageError(ImageError::TooLarge),
        AssistantMsg::ImageError(ImageError::Unreadable),
        AssistantMsg::ImageHint,
        AssistantMsg::ImagesNotMasked,
        AssistantMsg::RemoveImage,
        AssistantMsg::RemoveImages,
        AssistantMsg::Error(Failure::MissingKey),
        AssistantMsg::Error(Failure::MissingVariable("KEY".into())),
        AssistantMsg::Error(Failure::MissingHeader("x-team".into())),
        AssistantMsg::Error(Failure::Keychain(KeychainError::Missing)),
        AssistantMsg::Error(Failure::Keychain(KeychainError::Unavailable)),
        AssistantMsg::Error(Failure::Keychain(KeychainError::Locked)),
        AssistantMsg::Error(Failure::Keychain(KeychainError::Failed("x".into()))),
        AssistantMsg::Error(Failure::Network("x".into())),
        AssistantMsg::Error(Failure::Redirected),
        AssistantMsg::Error(Failure::NoModelList),
        AssistantMsg::Error(Failure::Status {
            code: 401,
            detail: "x".into(),
        }),
        AssistantMsg::Error(Failure::Server("x".into())),
        AssistantMsg::Error(Failure::Interrupted),
        AssistantMsg::Error(Failure::Refused),
        AssistantMsg::Error(Failure::Truncated),
        AssistantMsg::Error(Failure::NotFound("claude".into())),
        AssistantMsg::Error(Failure::OldVersion {
            found: "1.0.0".into(),
            needed: "2.0.0".into(),
        }),
        AssistantMsg::Error(Failure::Unrestricted),
        AssistantMsg::Error(Failure::Unsupported),
        AssistantMsg::Error(Failure::Command("x".into())),
    ]
}

#[test]
fn all_messages_covers_every_variant() {
    let covered: BTreeSet<usize> = all_messages()
        .iter()
        .map(AssistantMsg::variant_index)
        .collect();
    assert_eq!(
        covered.len(),
        AssistantMsg::VARIANT_COUNT,
        "covered variants: {covered:?}"
    );
}
