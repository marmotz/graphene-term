//! The messages of the assistant: its panel and its entries in the menus.

use fluent_bundle::FluentArgs;

use crate::assistant::answer::Refusal;
use crate::assistant::image::ImageError;
use crate::assistant::provider::{Addition, Failure};
use crate::platform::keychain::KeychainError;

messages! {
    /// A text of the assistant.
    pub enum AssistantMsg {
        Explain => "assistant-explain",
        Fix => "assistant-fix",
        Suggest => "assistant-suggest",
        /// The menu entry of a free question.
        AskAbout => "assistant-ask-about",
        Title => "assistant-title",
        Local => "assistant-local",
        Remote => "assistant-remote",
        /// Whether the provider is local is being asked.
        Checking => "assistant-checking",
        NoProvider => "assistant-no-provider",
        You => "assistant-you",
        Sent => "assistant-sent",
        WillSend => "assistant-will-send",
        History => "assistant-history",
        /// The number of a masked secret.
        SendClear { number: usize } => "assistant-send-clear",
        SecretsHint => "assistant-secrets-hint",
        /// The list of what a command adds.
        AlsoSends { list: String } => "assistant-also-sends",
        ImageError(error: ImageError) => image_error,
        ImageHint => "assistant-image-hint",
        ImagesNotMasked => "assistant-images-not-masked",
        RemoveImage => "assistant-remove-image",
        RemoveImages => "assistant-remove-images",
        Addition(addition: Addition) => addition_id,
        Placeholder => "assistant-placeholder",
        Send => "assistant-send",
        Waiting => "assistant-waiting",
        Cancelled => "assistant-cancelled",
        Error(failure: Failure) => failure_id,
        /// The button of a proposed command.
        Insert => "assistant-insert",
        Execute => "assistant-execute",
        /// The default model of a provider which names none.
        DefaultModel => "assistant-default-model",
        /// Why a proposed command cannot be inserted.
        Refusal(refusal: Refusal) => refusal_id,
    }
}

fn image_error(error: &ImageError, _: &mut FluentArgs) -> &'static str {
    match error {
        ImageError::NotAccepted => "assistant-image-not-accepted",
        ImageError::TooMany => "assistant-image-too-many",
        ImageError::TooLarge => "assistant-image-too-large",
        ImageError::Unreadable => "assistant-image-unreadable",
    }
}

fn addition_id(addition: &Addition, _: &mut FluentArgs) -> &'static str {
    match addition {
        Addition::AccountEmail => "assistant-addition-email",
        Addition::WorkingDirectory => "assistant-addition-directory",
        Addition::System => "assistant-addition-system",
        Addition::Shell => "assistant-addition-shell",
        Addition::Model => "assistant-addition-model",
        Addition::Date => "assistant-addition-date",
        Addition::CodexInstructions => "assistant-addition-codex",
    }
}

fn refusal_id(refusal: &Refusal, _: &mut FluentArgs) -> &'static str {
    match refusal {
        Refusal::HiddenCharacter => "assistant-insert-hidden-character",
        Refusal::NotAtPrompt => "assistant-insert-not-at-prompt",
        Refusal::ControlCharacter => "assistant-insert-control-character",
        Refusal::SeveralLines => "assistant-insert-several-lines",
        Refusal::CannotKeepLine => "assistant-execute-cannot-keep-line",
    }
}

/// Fluent identifier and arguments of a request of the assistant that failed.
fn failure_id<'a>(failure: &'a Failure, args: &mut FluentArgs<'a>) -> &'static str {
    match failure {
        Failure::MissingKey | Failure::Keychain(KeychainError::Missing) => {
            "assistant-error-missing-key"
        }
        Failure::MissingVariable(name) => {
            args.set("name", name.as_str());
            "assistant-error-missing-variable"
        }
        Failure::Keychain(KeychainError::Unavailable) => "assistant-error-keychain-unavailable",
        Failure::Keychain(KeychainError::Locked) => "assistant-error-keychain-locked",
        Failure::Keychain(KeychainError::Failed(detail)) => {
            args.set("detail", detail.as_str());
            "assistant-error-keychain"
        }
        Failure::Network(detail) => {
            args.set("detail", detail.as_str());
            "assistant-error-network"
        }
        Failure::Redirected => "assistant-error-redirected",
        Failure::Status { code, detail } => {
            // As text: a status code takes no thousands separator.
            args.set("code", code.to_string());
            args.set("detail", detail.as_str());
            "assistant-error-status"
        }
        Failure::Server(detail) => {
            args.set("detail", detail.as_str());
            "assistant-error-server"
        }
        Failure::Interrupted => "assistant-error-interrupted",
        Failure::Refused => "assistant-error-refused",
        Failure::Truncated => "assistant-error-truncated",
        Failure::NoModelList => "assistant-error-no-model-list",
        Failure::MissingHeader(name) => {
            args.set("name", name.as_str());
            "assistant-error-missing-header"
        }
        Failure::NotFound(name) => {
            args.set("name", name.as_str());
            "assistant-error-not-found"
        }
        Failure::OldVersion { found, needed } => {
            args.set("found", found.as_str());
            args.set("needed", needed.as_str());
            "assistant-error-old-version"
        }
        Failure::Unrestricted => "assistant-error-unrestricted",
        Failure::Unsupported => "assistant-error-unsupported",
        Failure::Command(detail) => {
            args.set("detail", detail.as_str());
            "assistant-error-command"
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
