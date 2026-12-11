use std::time::Duration;

/// The OpenAI-compatible endpoint and model chosen in Settings. The API key is
/// kept apart from this on purpose: it lives in the OS credential store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LlmConfig {
    pub endpoint: String,
    pub model: String,
}

impl LlmConfig {
    /// True when both fields needed to send a request are filled in.
    pub fn is_configured(&self) -> bool {
        !self.endpoint.trim().is_empty() && !self.model.trim().is_empty()
    }
}

/// `{endpoint}/chat/completions`, tolerating a trailing slash and padding.
pub fn chat_url(endpoint: &str) -> String {
    format!("{}/chat/completions", endpoint.trim().trim_end_matches('/'))
}

/// Why a chat request or a Test failed, kept to kinds the UI can name in plain English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LlmError {
    /// No answer at all: refused connection, DNS, TLS, timeout.
    Unreachable,
    /// The endpoint answered 401 or 403.
    RejectedKey,
    /// The endpoint answered another status, or sent a reply the toolkit cannot read.
    Failed(String),
}

impl LlmError {
    pub fn message(&self) -> String {
        match self {
            Self::Unreachable => {
                "The endpoint did not answer. Check the URL and that the server is running."
                    .to_string()
            }
            Self::RejectedKey => {
                "The endpoint rejected the API key. Check the key in Settings.".to_string()
            }
            Self::Failed(detail) => format!("The endpoint returned an error: {detail}."),
        }
    }
}

/// One blocking chat exchange. Tests replace it with a scripted fake.
pub trait ChatClient: Send + Sync {
    fn chat(&self, config: &LlmConfig, api_key: &str, prompt: &str) -> Result<String, LlmError>;
}

/// The API key storage seam: the real one talks to the Windows Credential Manager.
pub trait CredentialStore {
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, secret: &str) -> Result<(), String>;
}

/// The blocking HTTP client: one POST, one answer, no streaming, hard timeout.
/// ureq is the lightest maintained blocking client (no async runtime, and on
/// Windows native-tls delegates to Schannel instead of building a TLS stack).
pub struct UreqChatClient {
    agent: ureq::Agent,
}

impl UreqChatClient {
    pub fn new(timeout: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Self {
            agent: config.new_agent(),
        }
    }
}

impl ChatClient for UreqChatClient {
    fn chat(&self, config: &LlmConfig, api_key: &str, prompt: &str) -> Result<String, LlmError> {
        let body = serde_json::json!({
            "model": config.model.trim(),
            "messages": [{"role": "user", "content": prompt}],
            "stream": false,
        })
        .to_string();

        let mut response = self
            .agent
            .post(&chat_url(&config.endpoint))
            .header("Authorization", format!("Bearer {}", api_key.trim()))
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(|_| LlmError::Unreachable)?;

        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|_| LlmError::Unreachable)?;

        match status {
            200..=299 => reply_content(&body),
            401 | 403 => Err(LlmError::RejectedKey),
            _ => Err(LlmError::Failed(format!("HTTP {status}"))),
        }
    }
}

fn reply_content(body: &str) -> Result<String, LlmError> {
    let content = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|reply| {
            reply
                .get("choices")?
                .get(0)?
                .get("message")?
                .get("content")?
                .as_str()
                .map(str::to_string)
        })
        .filter(|content| !content.trim().is_empty())
        .ok_or_else(|| LlmError::Failed("the reply had no readable answer".to_string()))?;
    Ok(content)
}

/// Stores the key as a generic Windows credential, never in the settings file.
#[cfg(windows)]
pub struct WindowsCredentials {
    target: String,
}

#[cfg(windows)]
impl WindowsCredentials {
    const DEFAULT_TARGET: &'static str = "Toolkit/llm-api-key";

    pub fn new() -> Self {
        Self::with_target(Self::DEFAULT_TARGET)
    }

    /// Distinct targets keep tests and future profiles from sharing a secret.
    pub fn with_target(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
        }
    }

    pub fn delete(&self) -> Result<(), String> {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
        use windows_sys::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};

        let target = wide(&self.target);
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
            return Ok(());
        }
        let code = unsafe { GetLastError() };
        if code == ERROR_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("Credential Manager delete failed (error {code})"))
        }
    }
}

#[cfg(windows)]
impl Default for WindowsCredentials {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
impl CredentialStore for WindowsCredentials {
    fn get(&self) -> Result<Option<String>, String> {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
        use windows_sys::Win32::Security::Credentials::{
            CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC,
        };

        let target = wide(&self.target);
        let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
            let code = unsafe { GetLastError() };
            return if code == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(format!("Credential Manager read failed (error {code})"))
            };
        }

        // Copy the blob out before freeing the credential buffer.
        let bytes = unsafe {
            let credential = &*credential;
            std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
            .to_vec()
        };
        unsafe { CredFree(credential as *const core::ffi::c_void) };

        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "the stored API key is not valid UTF-8".to_string())
    }

    fn set(&self, secret: &str) -> Result<(), String> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::Security::Credentials::{
            CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
        };

        let mut target = wide(&self.target);
        let mut blob = secret.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: unsafe { std::mem::zeroed() },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: std::ptr::null_mut(),
        };
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(format!(
                "Credential Manager write failed (error {})",
                unsafe { GetLastError() }
            ));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The key lives in the Windows Credential Manager; other builds have no store yet.
#[cfg(not(windows))]
pub struct WindowsCredentials;

#[cfg(not(windows))]
impl WindowsCredentials {
    pub fn new() -> Self {
        Self
    }
    pub fn with_target(_target: impl Into<String>) -> Self {
        Self
    }
    pub fn delete(&self) -> Result<(), String> {
        Err("the Windows Credential Manager is only available on Windows".to_string())
    }
}

#[cfg(not(windows))]
impl CredentialStore for WindowsCredentials {
    fn get(&self) -> Result<Option<String>, String> {
        Err("the Windows Credential Manager is only available on Windows".to_string())
    }
    fn set(&self, _secret: &str) -> Result<(), String> {
        Err("the Windows Credential Manager is only available on Windows".to_string())
    }
}

/// No HTTP and no key: the default for Shell constructors used before Settings exist.
pub struct UnconfiguredClient;

impl ChatClient for UnconfiguredClient {
    fn chat(&self, _config: &LlmConfig, _api_key: &str, _prompt: &str) -> Result<String, LlmError> {
        Err(LlmError::Unreachable)
    }
}

/// No credential store: saves are refused instead of silently losing the key.
pub struct NoCredentials;

impl CredentialStore for NoCredentials {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn set(&self, _secret: &str) -> Result<(), String> {
        Err("no credential store".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{chat_url, reply_content, LlmError};

    #[test]
    fn the_chat_url_tolerates_padding_and_a_trailing_slash() {
        assert_eq!(
            chat_url(" https://example.com/v1/ "),
            "https://example.com/v1/chat/completions"
        );
    }

    #[test]
    fn the_reply_content_is_the_first_choice_message() {
        let body = r#"{"choices":[{"message":{"content":"hi"}}]}"#;
        assert_eq!(reply_content(body).as_deref(), Ok("hi"));
    }

    #[test]
    fn a_reply_without_content_is_a_failure() {
        for body in [
            "",
            "not json",
            r#"{"choices":[]}"#,
            r#"{"choices":[{"message":{"content":" "}}]}"#,
        ] {
            assert!(
                matches!(reply_content(body), Err(LlmError::Failed(_))),
                "{body}"
            );
        }
    }

    #[test]
    fn each_failure_kind_has_plain_english_text() {
        assert!(LlmError::Unreachable.message().contains("did not answer"));
        assert!(LlmError::RejectedKey
            .message()
            .contains("rejected the API key"));
        assert!(LlmError::Failed("HTTP 500".into())
            .message()
            .contains("HTTP 500"));
    }
}
