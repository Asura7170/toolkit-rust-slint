//! Speech providers behind one seam: Microsoft SAPI on Windows and the
//! online Edge Read Aloud voices. Listen speaks Action results or OCR text.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The longest online synthesis request, in characters. The crate does not
/// split or retry, so the app does.
pub const ONLINE_CHUNK_CHARS: usize = 1500;

/// App-level ceiling for one online call; msedge-tts has none.
pub const ONLINE_TIMEOUT: Duration = Duration::from_secs(20);

/// The speech providers, in the order Settings presents them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderKind {
    Sapi,
    Online,
    /// The local system voice through Speech Dispatcher (Linux).
    Local,
}

impl ProviderKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Sapi => "sapi",
            Self::Online => "online",
            Self::Local => "local",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sapi => "Microsoft SAPI",
            Self::Online => "Online (Edge)",
            Self::Local => "Local (Speech Dispatcher)",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        match value.trim() {
            "sapi" => Some(Self::Sapi),
            "online" => Some(Self::Online),
            "local" => Some(Self::Local),
            _ => None,
        }
    }

    /// The position in the Settings provider list: SAPI, online, local.
    pub fn index(self) -> usize {
        match self {
            Self::Sapi => 0,
            Self::Online => 1,
            Self::Local => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Online,
            2 => Self::Local,
            _ => Self::Sapi,
        }
    }
}

/// One selectable voice. `id` is what the provider needs to speak; `name` is
/// what Settings shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub name: String,
}

/// The provider choice and the selected voice per provider, persisted in
/// Settings. The voice is empty until the user picks one; the provider then
/// uses its own default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechSettings {
    pub provider: ProviderKind,
    pub sapi_voice: String,
    pub online_voice: String,
    pub local_voice: String,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        Self {
            provider: if cfg!(windows) {
                ProviderKind::Sapi
            } else {
                ProviderKind::Online
            },
            sapi_voice: String::new(),
            online_voice: String::new(),
            local_voice: String::new(),
        }
    }
}

impl SpeechSettings {
    pub fn voice_for(&self, provider: ProviderKind) -> &str {
        match provider {
            ProviderKind::Sapi => &self.sapi_voice,
            ProviderKind::Online => &self.online_voice,
            ProviderKind::Local => &self.local_voice,
        }
    }

    pub fn set_voice(&mut self, provider: ProviderKind, voice: String) {
        match provider {
            ProviderKind::Sapi => self.sapi_voice = voice,
            ProviderKind::Online => self.online_voice = voice,
            ProviderKind::Local => self.local_voice = voice,
        }
    }
}

/// Splits text into pieces no longer than `max_chars`, preferring sentence
/// boundaries. Every character is kept, so the pieces concatenate to the
/// input exactly.
pub fn split_text(text: &str, max_chars: usize) -> Vec<String> {
    let limit = max_chars.max(1);
    let mut chunks = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if rest.chars().count() <= limit {
            chunks.push(rest.to_string());
            break;
        }
        let hard = char_boundary(rest, limit);
        let cut = sentence_cut(&rest[..hard]).unwrap_or(hard);
        chunks.push(rest[..cut].to_string());
        rest = &rest[cut..];
    }
    chunks
}

fn char_boundary(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

/// The end of the last sentence inside `head`, including the whitespace that
/// follows it, when there is one.
fn sentence_cut(head: &str) -> Option<usize> {
    let mut cut = None;
    for (index, character) in head.char_indices() {
        if matches!(character, '.' | '!' | '?' | ';' | '。' | '！' | '？') {
            cut = Some(index + character.len_utf8());
        }
    }
    let start = cut?;
    let whitespace: usize = head[start..]
        .chars()
        .take_while(|character| character.is_whitespace())
        .map(char::len_utf8)
        .sum();
    Some(start + whitespace)
}

/// Runs one blocking provider call with an app-level timeout and retries it
/// once, because msedge-tts exposes neither a timeout nor a retry.
fn with_one_retry<T, F>(timeout: Duration, work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: Fn(u8) -> Result<T, String> + Send + Sync + 'static,
{
    let work = Arc::new(work);
    let first = {
        let work = Arc::clone(&work);
        run_once(timeout, move || work(0))
    };
    match first {
        Ok(value) => Ok(value),
        Err(_) => run_once(timeout, move || work(1)),
    }
}

/// Runs one blocking call on its own thread and gives up after `timeout`.
/// The abandoned thread cannot be cancelled; its result is dropped.
fn run_once<T, F>(timeout: Duration, work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver
        .recv_timeout(timeout)
        .map_err(|_| format!("the call timed out after {timeout:?}"))?
}

/// One provider operation. Implementations block until done; the Shell calls
/// them on a background thread.
pub trait SpeechBackend: Send + Sync {
    fn voices(&self) -> Result<Vec<Voice>, String>;
    fn speak(&self, voice: &str, text: &str) -> Result<(), String>;
}

/// The speech service the Shell uses; tests replace it with a fake.
pub trait Speaker: Send + Sync {
    fn speak(&self, settings: &SpeechSettings, text: &str) -> Result<(), String>;
    fn voices(
        &self,
        settings: &SpeechSettings,
        provider: ProviderKind,
    ) -> Result<Vec<Voice>, String>;
}

/// Both providers behind one seam: the configured provider first, then the
/// other as fallback. Total failure returns one notice naming each failure.
pub struct SpeechEngine {
    backends: Vec<(ProviderKind, Arc<dyn SpeechBackend>)>,
}

impl SpeechEngine {
    pub fn new(backends: Vec<(ProviderKind, Arc<dyn SpeechBackend>)>) -> Self {
        Self { backends }
    }

    /// SAPI is the Windows default; online voices are the fallback there.
    /// Elsewhere online voices lead and the local Speech Dispatcher
    /// voice follows.
    pub fn platform(settings_path: Option<&Path>) -> Self {
        let cache = settings_path.map(|path| path.with_file_name("online_voices.tsv"));
        let online: Arc<dyn SpeechBackend> = Arc::new(OnlineBackend::new(ONLINE_TIMEOUT, cache));
        #[cfg(windows)]
        {
            Self::new(vec![
                (ProviderKind::Sapi, Arc::new(SapiBackend)),
                (ProviderKind::Online, online),
            ])
        }
        #[cfg(not(windows))]
        {
            Self::new(vec![
                (ProviderKind::Online, online),
                (
                    ProviderKind::Local,
                    Arc::new(SpeechDispatcherBackend::new(find_spd_say(&path_dirs()))),
                ),
            ])
        }
    }

    fn backend(&self, provider: ProviderKind) -> Option<&Arc<dyn SpeechBackend>> {
        self.backends
            .iter()
            .find_map(|(kind, backend)| (*kind == provider).then_some(backend))
    }
}

impl Speaker for SpeechEngine {
    fn speak(&self, settings: &SpeechSettings, text: &str) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("There is no text to read aloud.".to_string());
        }

        let mut attempts = Vec::new();
        // The configured provider first, then every other registered
        // backend in registration order (on Linux: Online, then Local).
        let mut order: Vec<ProviderKind> = Vec::new();
        match self.backend(settings.provider) {
            Some(_) => order.push(settings.provider),
            None => attempts.push(format!(
                "{} is not available on this platform",
                settings.provider.label()
            )),
        }
        order.extend(
            self.backends
                .iter()
                .map(|(kind, _)| *kind)
                .filter(|kind| *kind != settings.provider),
        );
        for provider in order {
            let backend = self.backend(provider).expect("a registered provider");
            match backend.speak(settings.voice_for(provider), text) {
                Ok(()) => return Ok(()),
                Err(error) => attempts.push(format!("{}: {error}", provider.label())),
            }
        }

        Err(format!("Speech is unavailable: {}.", attempts.join("; ")))
    }

    fn voices(
        &self,
        _settings: &SpeechSettings,
        provider: ProviderKind,
    ) -> Result<Vec<Voice>, String> {
        let Some(backend) = self.backend(provider) else {
            return Err(format!(
                "{} is not available on this platform.",
                provider.label()
            ));
        };
        backend.voices()
    }
}

/// Edge Read Aloud through msedge-tts: the crate owns the endpoint constants;
/// this wrapper adds the sentence split, the timeout, and one retry per call.
struct OnlineBackend {
    timeout: Duration,
    cache_path: Option<PathBuf>,
    cached: Mutex<Option<Vec<Voice>>>,
}

impl OnlineBackend {
    fn new(timeout: Duration, cache_path: Option<PathBuf>) -> Self {
        Self {
            timeout,
            cache_path,
            cached: Mutex::new(None),
        }
    }

    fn selected_voice(&self, selected: &str) -> Result<String, String> {
        if !selected.is_empty() {
            return Ok(selected.to_string());
        }
        // A cached list speaks offline without waiting on the network; Refresh
        // voices in Settings is what fetches a newer list.
        let voices = self
            .cached_voices()
            .map(Ok)
            .unwrap_or_else(|| self.voices())?;
        let preferred = voices
            .iter()
            .find(|voice| voice.name.contains("English") || voice.id.starts_with("en-US"))
            .or_else(|| voices.first())
            .ok_or_else(|| "the online service lists no voices".to_string())?;
        Ok(preferred.id.clone())
    }

    fn cached_voices(&self) -> Option<Vec<Voice>> {
        if let Some(voices) = self.cached.lock().expect("voice cache").clone() {
            return Some(voices);
        }
        let path = self.cache_path.as_deref()?;
        let voices = read_voice_cache(path)?;
        *self.cached.lock().expect("voice cache") = Some(voices.clone());
        Some(voices)
    }
}

impl SpeechBackend for OnlineBackend {
    fn voices(&self) -> Result<Vec<Voice>, String> {
        let fetched = with_one_retry(self.timeout, |_| {
            msedge_tts::voice::get_voices_list()
                .map(|voices| {
                    voices
                        .into_iter()
                        .map(|voice| Voice {
                            id: voice.name.clone(),
                            name: voice
                                .friendly_name
                                .clone()
                                .or(voice.short_name)
                                .unwrap_or(voice.name),
                        })
                        .collect::<Vec<Voice>>()
                })
                .map_err(|error| format!("the voice list did not answer: {error}"))
        });

        match fetched {
            Ok(voices) if !voices.is_empty() => {
                *self.cached.lock().expect("voice cache") = Some(voices.clone());
                if let Some(path) = &self.cache_path {
                    write_voice_cache(path, &voices);
                }
                Ok(voices)
            }
            Ok(_) => self
                .cached_voices()
                .ok_or_else(|| "the online service lists no voices".to_string()),
            Err(error) => self.cached_voices().ok_or_else(|| {
                format!(
                    "the online voice list is unavailable offline ({error}) and no cached list exists"
                )
            }),
        }
    }

    fn speak(&self, voice: &str, text: &str) -> Result<(), String> {
        let voice = self.selected_voice(voice)?;
        for chunk in split_text(text, ONLINE_CHUNK_CHARS) {
            let voice = voice.clone();
            let audio = with_one_retry(self.timeout, move |_| synthesize_online(&voice, &chunk))?;
            play_mp3(&audio)?;
        }
        Ok(())
    }
}

fn synthesize_online(voice: &str, text: &str) -> Result<Vec<u8>, String> {
    let mut client = msedge_tts::tts::client::connect()
        .map_err(|error| format!("could not connect to the service: {error}"))?;
    let config = msedge_tts::tts::SpeechConfig {
        voice_name: voice.to_string(),
        audio_format: "audio-24khz-48kbitrate-mono-mp3".to_string(),
        pitch: 0,
        rate: 0,
        volume: 0,
    };
    client
        .synthesize(text, &config)
        .map(|audio| audio.audio_bytes)
        .map_err(|error| format!("the service did not answer: {error}"))
}

fn read_voice_cache(path: &Path) -> Option<Vec<Voice>> {
    let text = fs::read_to_string(path).ok()?;
    let voices: Vec<Voice> = text
        .lines()
        .filter_map(|line| {
            let (id, name) = line.split_once('\t')?;
            (!id.is_empty()).then(|| Voice {
                id: id.to_string(),
                name: name.to_string(),
            })
        })
        .collect();
    (!voices.is_empty()).then_some(voices)
}

fn write_voice_cache(path: &Path, voices: &[Voice]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut text = String::new();
    for voice in voices {
        text.push_str(&voice.id);
        text.push('\t');
        text.push_str(&voice.name);
        text.push('\n');
    }
    let _ = fs::write(path, text);
}

#[cfg(windows)]
#[derive(Clone, Copy)]
struct SapiBackend;

#[cfg(windows)]
impl SpeechBackend for SapiBackend {
    fn voices(&self) -> Result<Vec<Voice>, String> {
        with_com(|| {
            let tokens = sapi_tokens()?;
            Ok(tokens
                .into_iter()
                .map(|(name, _token)| Voice {
                    id: name.clone(),
                    name,
                })
                .collect())
        })
    }

    fn speak(&self, voice: &str, text: &str) -> Result<(), String> {
        with_com(|| {
            let speaker: windows::Win32::Media::Speech::ISpVoice = unsafe {
                windows::Win32::System::Com::CoCreateInstance(
                    &CLSID_SP_VOICE,
                    None,
                    windows::Win32::System::Com::CLSCTX_ALL,
                )
            }
            .map_err(|error| format!("Microsoft SAPI could not start: {error}"))?;
            if !voice.is_empty() {
                let tokens = sapi_tokens()?;
                let token = tokens
                    .into_iter()
                    .find(|(name, _)| name == voice)
                    .map(|(_, token)| token)
                    .ok_or_else(|| {
                        format!("The selected Microsoft SAPI voice \"{voice}\" is not installed.")
                    })?;
                unsafe { speaker.SetVoice(&token) }
                    .map_err(|error| format!("Microsoft SAPI rejected the voice: {error}"))?;
            }
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                speaker.Speak(
                    windows::core::PCWSTR::from_raw(wide.as_ptr()),
                    windows::Win32::Media::Speech::SPF_DEFAULT.0 as u32,
                    None,
                )
            }
            .map_err(|error| format!("Microsoft SAPI could not speak: {error}"))
        })
    }
}

#[cfg(windows)]
const CLSID_SP_VOICE: windows::core::GUID =
    windows::core::GUID::from_u128(0x96749377_3391_11d2_9ee3_00c04f797396);
#[cfg(windows)]
const CLSID_SP_OBJECT_TOKEN_CATEGORY: windows::core::GUID =
    windows::core::GUID::from_u128(0xa910187f_0c7a_45ac_92cc_59edafb77b53);

#[cfg(windows)]
fn with_com<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = work();
    if initialized {
        unsafe { CoUninitialize() };
    }
    result
}

#[cfg(windows)]
fn sapi_tokens() -> Result<Vec<(String, windows::Win32::Media::Speech::ISpObjectToken)>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Speech::{ISpObjectTokenCategory, SPCAT_VOICES};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let category: ISpObjectTokenCategory =
        unsafe { CoCreateInstance(&CLSID_SP_OBJECT_TOKEN_CATEGORY, None, CLSCTX_ALL) }
            .map_err(|error| format!("Microsoft SAPI voice category: {error}"))?;
    unsafe { category.SetId(SPCAT_VOICES, false) }
        .map_err(|error| format!("Microsoft SAPI voice category: {error}"))?;
    let tokens = unsafe { category.EnumTokens(PCWSTR::null(), PCWSTR::null()) }
        .map_err(|error| format!("Microsoft SAPI voice list: {error}"))?;
    let mut voices = Vec::new();
    loop {
        let mut token: Option<windows::Win32::Media::Speech::ISpObjectToken> = None;
        unsafe { tokens.Next(1, &mut token, None) }
            .map_err(|error| format!("Microsoft SAPI voice list: {error}"))?;
        let Some(token) = token else {
            break;
        };
        let attributes = unsafe { token.OpenKey(windows::core::w!("Attributes")) }
            .map_err(|error| format!("Microsoft SAPI voice attributes: {error}"))?;
        let name = unsafe { attributes.GetStringValue(windows::core::w!("Name")) }
            .and_then(|name| unsafe { name.to_string() }.map_err(Into::into))
            .map_err(|error| format!("Microsoft SAPI voice name: {error}"))?;
        voices.push((name, token));
    }
    if voices.is_empty() {
        return Err("No Microsoft SAPI voices are installed.".to_string());
    }
    Ok(voices)
}

#[cfg(windows)]
fn play_mp3(bytes: &[u8]) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "toolkit-speech-{}-{sequence}.mp3",
        std::process::id()
    ));
    fs::write(&path, bytes).map_err(|error| format!("the audio could not be written: {error}"))?;

    let alias = format!("toolkit_speech_{sequence}");
    let result = (|| {
        mci(&format!(
            "open \"{}\" type mpegvideo alias {alias}",
            path.display()
        ))?;
        let played = mci(&format!("play {alias} wait"));
        let _ = mci(&format!("close {alias}"));
        played
    })();
    let _ = fs::remove_file(&path);
    result
}

#[cfg(windows)]
fn mci(command: &str) -> Result<(), String> {
    use windows_sys::Win32::Media::Multimedia::{mciGetErrorStringW, mciSendStringW};

    let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
    let code =
        unsafe { mciSendStringW(wide.as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut()) };
    if code == 0 {
        return Ok(());
    }
    let mut text = [0u16; 256];
    unsafe { mciGetErrorStringW(code, text.as_mut_ptr(), text.len() as u32) };
    let message = String::from_utf16_lossy(&text)
        .trim_end_matches('\0')
        .to_string();
    Err(format!("the audio could not be played: {message}"))
}

#[cfg(not(windows))]
fn play_mp3(_bytes: &[u8]) -> Result<(), String> {
    Err("Audio playback is not available on this platform.".to_string())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn synthesize_online(_voice: &str, _text: &str) -> Result<Vec<u8>, String> {
    Err("The online speech service is not available on this platform.".to_string())
}

/// Finds the Speech Dispatcher client in the given PATH directories.
#[cfg(any(not(windows), test))]
pub(crate) fn find_spd_say(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join("spd-say"))
        .find(|candidate| candidate.is_file())
}

/// The PATH directories of this process, for the spd-say lookup.
#[cfg(not(windows))]
fn path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default()
}

/// Parses `spd-say -L` output: one "language voice-type" per line, the
/// voice type being a word ending in a digit (male1, female2). Anything
/// less clean falls back to the single default voice, which needs no
/// voice type and always speaks through the system default.
#[cfg(any(not(windows), test))]
pub(crate) fn parse_spd_voices(output: &str) -> Vec<Voice> {
    let mut voices = Vec::new();
    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some((voice_type, name)) = tokens.split_last() else {
            continue;
        };
        let looks_like_type = voice_type
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .count()
            > 0
            && voice_type
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .count()
                == voice_type.len()
                    - voice_type
                        .chars()
                        .rev()
                        .take_while(|c| c.is_ascii_digit())
                        .count()
            && !name.is_empty();
        if !looks_like_type {
            return vec![default_local_voice()];
        }
        voices.push(Voice {
            id: (*voice_type).to_string(),
            name: name.join(" "),
        });
    }
    if voices.is_empty() {
        vec![default_local_voice()]
    } else {
        voices
    }
}

#[cfg(any(not(windows), test))]
fn default_local_voice() -> Voice {
    Voice {
        id: String::new(),
        name: "Default voice".to_string(),
    }
}

/// Speech Dispatcher through the spd-say binary: no shell, the text is
/// one argument per sentence chunk, and chunks reuse the online split.
#[cfg(not(windows))]
struct SpeechDispatcherBackend {
    program: Option<PathBuf>,
}

#[cfg(not(windows))]
impl SpeechDispatcherBackend {
    fn new(program: Option<PathBuf>) -> Self {
        Self { program }
    }

    fn program(&self) -> Result<&Path, String> {
        self.program
            .as_deref()
            .ok_or_else(|| "Speech Dispatcher (spd-say) is not installed".to_string())
    }
}

#[cfg(not(windows))]
impl SpeechBackend for SpeechDispatcherBackend {
    fn voices(&self) -> Result<Vec<Voice>, String> {
        let output = std::process::Command::new(self.program()?)
            .arg("-L")
            .output()
            .map_err(|error| format!("Speech Dispatcher could not be run: {error}"))?;
        if !output.status.success() {
            return Err("Speech Dispatcher could not list its voices".to_string());
        }
        Ok(parse_spd_voices(&String::from_utf8_lossy(&output.stdout)))
    }

    fn speak(&self, voice: &str, text: &str) -> Result<(), String> {
        let program = self.program()?;
        for chunk in split_text(text, ONLINE_CHUNK_CHARS) {
            let mut command = std::process::Command::new(program);
            command.arg("-w");
            if !voice.is_empty() {
                command.arg("-t").arg(voice);
            }
            let status = command
                .arg("--")
                .arg(&chunk)
                .status()
                .map_err(|error| format!("Speech Dispatcher could not be run: {error}"))?;
            if !status.success() {
                return Err(format!(
                    "Speech Dispatcher failed to speak (exit {})",
                    status.code().unwrap_or(-1)
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        split_text, with_one_retry, ProviderKind, Speaker, SpeechBackend, SpeechEngine,
        SpeechSettings, Voice,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    struct FakeBackend {
        calls: Mutex<Vec<String>>,
        result: Result<(), String>,
        voices: Vec<Voice>,
    }

    impl FakeBackend {
        fn failing(message: &str) -> Arc<Self> {
            Arc::new(Self {
                calls: Mutex::new(Vec::new()),
                result: Err(message.to_string()),
                voices: Vec::new(),
            })
        }

        fn speaking() -> Arc<Self> {
            Arc::new(Self {
                calls: Mutex::new(Vec::new()),
                result: Ok(()),
                voices: Vec::new(),
            })
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().expect("backend calls").clone()
        }
    }

    impl SpeechBackend for FakeBackend {
        fn voices(&self) -> Result<Vec<Voice>, String> {
            Ok(self.voices.clone())
        }

        fn speak(&self, _voice: &str, text: &str) -> Result<(), String> {
            self.calls
                .lock()
                .expect("backend calls")
                .push(text.to_string());
            self.result.clone()
        }
    }

    fn speech_settings(provider: ProviderKind) -> SpeechSettings {
        SpeechSettings {
            provider,
            ..SpeechSettings::default()
        }
    }

    #[test]
    fn text_is_split_at_sentence_boundaries_within_the_limit() {
        let text = "First sentence. Second sentence! Third?";
        let chunks = split_text(text, 18);

        assert_eq!(chunks, ["First sentence. ", "Second sentence! ", "Third?"]);
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 18));
    }

    #[test]
    fn a_sentence_longer_than_the_limit_is_hard_split_losslessly() {
        let text = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let chunks = split_text(text, 10);

        assert_eq!(chunks, ["aaaaaaaaaa", "aaaaaaaaaa", "aaaaaaaaaa"]);
    }

    #[test]
    fn the_chunks_concatenate_to_the_original_text() {
        let text = "One. Two three four five six seven. Eight nine ten eleven twelve!";
        for limit in [1, 5, 16, 1500] {
            let chunks = split_text(text, limit);
            assert_eq!(chunks.concat(), text, "limit {limit}");
            assert!(chunks.iter().all(|chunk| chunk.chars().count() <= limit));
        }
    }

    #[test]
    fn a_timed_out_call_is_retried_once_and_can_succeed() {
        let calls = Arc::new(AtomicUsize::new(0));
        let attempt = Arc::clone(&calls);

        let result = with_one_retry(Duration::from_millis(20), move |number| {
            attempt.fetch_add(1, Ordering::SeqCst);
            if number == 0 {
                std::thread::sleep(Duration::from_millis(80));
            }
            Ok("answer")
        });

        assert_eq!(result.expect("the retry succeeds"), "answer");
        assert_eq!(calls.load(Ordering::SeqCst), 2, "exactly one retry");
    }

    #[test]
    fn two_timeouts_end_with_a_timeout_error_and_only_one_retry() {
        let calls = Arc::new(AtomicUsize::new(0));
        let attempt = Arc::clone(&calls);
        let started = Instant::now();

        let result: Result<(), String> = with_one_retry(Duration::from_millis(100), move |_| {
            attempt.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(300));
            Ok(())
        });

        let error = result.expect_err("both attempts time out");
        assert!(error.contains("timed out"), "{error}");
        assert_eq!(calls.load(Ordering::SeqCst), 2, "exactly one retry");
        assert!(
            started.elapsed() >= Duration::from_millis(150),
            "both attempts were waited out"
        );
    }

    #[cfg(windows)]
    #[test]
    fn sapi_enumerates_the_installed_voices() {
        use super::SapiBackend;

        let voices = SapiBackend.voices().expect("the SAPI voice list");
        assert!(!voices.is_empty(), "Windows always has a SAPI voice");
        assert!(
            voices.iter().all(|voice| !voice.name.trim().is_empty()),
            "{voices:?}"
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "plays audio through the default SAPI voice"]
    fn sapi_speaks_a_short_sentence() {
        use super::{SapiBackend, SpeechBackend};

        SapiBackend
            .speak("", "The toolkit is ready to read text aloud.")
            .expect("the default SAPI voice speaks");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs network and the speakers"]
    fn sapi_speaks_an_online_voice() {
        use super::{SapiBackend, SpeechBackend};

        let voices = SapiBackend.voices().expect("the SAPI voice list");
        let online = voices
            .iter()
            .find(|voice| voice.name.contains("Online"))
            .expect("this machine lists an Online SAPI voice");
        SapiBackend
            .speak(
                &online.id,
                "The online voice speaks through Microsoft SAPI.",
            )
            .expect("the Online (Natural) voice speaks through SAPI");
    }

    #[test]
    fn the_online_voice_cache_round_trips_and_serves_offline() {
        use super::{read_voice_cache, write_voice_cache, OnlineBackend, ONLINE_TIMEOUT};

        let path =
            std::env::temp_dir().join(format!("toolkit-online-voices-{}.tsv", std::process::id()));
        let voices = vec![Voice {
            id: "Microsoft Server Speech Text to Speech Voice (en-US, AriaNeural)".to_string(),
            name: "Microsoft Aria Online (Natural) - English (United States)".to_string(),
        }];
        write_voice_cache(&path, &voices);
        assert_eq!(read_voice_cache(&path), Some(voices.clone()));

        let backend = OnlineBackend::new(ONLINE_TIMEOUT, Some(path.clone()));
        assert_eq!(
            backend.cached_voices(),
            Some(voices.clone()),
            "the cached list survives without the network"
        );
        assert_eq!(
            backend.selected_voice("").expect("the cached list selects"),
            voices[0].id,
            "an empty choice speaks from the cache without the network"
        );
        let _ = std::fs::remove_file(path);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs network and the speakers"]
    fn online_lists_voices_and_speaks() {
        use super::{OnlineBackend, SpeechBackend, ONLINE_TIMEOUT};

        let backend = OnlineBackend::new(ONLINE_TIMEOUT, None);
        let voices = backend.voices().expect("the online voice list");
        assert!(!voices.is_empty(), "the online service lists voices");
        backend
            .speak("", "The toolkit is reading text aloud online.")
            .expect("the online service speaks");
    }

    #[test]
    fn the_configured_provider_speaks_first_and_the_fallback_is_untouched() {
        let sapi = FakeBackend::speaking();
        let online = FakeBackend::speaking();
        let engine = SpeechEngine::new(vec![
            (ProviderKind::Sapi, sapi.clone()),
            (ProviderKind::Online, online.clone()),
        ]);

        engine
            .speak(&speech_settings(ProviderKind::Sapi), "Read this.")
            .expect("SAPI speaks");

        assert_eq!(sapi.calls(), ["Read this."]);
        assert!(online.calls().is_empty(), "the fallback is not used");
    }

    #[test]
    fn a_failing_provider_falls_back_to_the_other_in_order() {
        let sapi = FakeBackend::failing("no voices are installed");
        let online = FakeBackend::speaking();
        let engine = SpeechEngine::new(vec![
            (ProviderKind::Online, online.clone()),
            (ProviderKind::Sapi, sapi.clone()),
        ]);

        engine
            .speak(&speech_settings(ProviderKind::Sapi), "Read this.")
            .expect("the online fallback speaks");

        assert_eq!(sapi.calls(), ["Read this."]);
        assert_eq!(online.calls(), ["Read this."]);
    }

    #[test]
    fn total_failure_names_every_provider_and_its_problem() {
        let sapi = FakeBackend::failing("no voices are installed");
        let online = FakeBackend::failing("the service did not answer");
        let engine = SpeechEngine::new(vec![
            (ProviderKind::Sapi, sapi),
            (ProviderKind::Online, online),
        ]);

        let notice = engine
            .speak(&speech_settings(ProviderKind::Sapi), "Read this.")
            .expect_err("neither provider can speak");

        assert!(notice.starts_with("Speech is unavailable:"), "{notice}");
        assert!(notice.contains("Microsoft SAPI"), "{notice}");
        assert!(notice.contains("no voices are installed"), "{notice}");
        assert!(notice.contains("Online (Edge)"), "{notice}");
        assert!(notice.contains("the service did not answer"), "{notice}");
    }

    #[test]
    fn a_missing_provider_is_named_in_the_notice() {
        let online = FakeBackend::failing("the service did not answer");
        let engine = SpeechEngine::new(vec![(ProviderKind::Online, online)]);

        let notice = engine
            .speak(&speech_settings(ProviderKind::Sapi), "Read this.")
            .expect_err("SAPI is not available");

        assert!(notice.contains("Microsoft SAPI"), "{notice}");
        assert!(notice.contains("not available"), "{notice}");
    }

    #[test]
    fn spd_say_is_found_in_an_injected_path_dir_only_when_present() {
        use super::find_spd_say;
        let dir = std::env::temp_dir().join(format!("toolkit-spd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        assert_eq!(find_spd_say(std::slice::from_ref(&dir)), None);
        std::fs::write(dir.join("spd-say"), b"fake").expect("fake spd-say");
        assert_eq!(
            find_spd_say(&[std::path::PathBuf::from("/nonexistent"), dir.clone()]),
            Some(dir.join("spd-say"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn spd_say_voice_listing_parses_cleanly_or_falls_back_to_one_default() {
        use super::parse_spd_voices;
        let listing = "English (US)                         male1\nEnglish (GB)                         female1\n";
        let voices = parse_spd_voices(listing);
        assert_eq!(voices.len(), 2);
        assert_eq!(
            (voices[0].id.as_str(), voices[0].name.as_str()),
            ("male1", "English (US)")
        );
        assert_eq!(
            (voices[1].id.as_str(), voices[1].name.as_str()),
            ("female1", "English (GB)")
        );
        for garbage in ["", "male1\n", "no voices here at all today\n"] {
            let voices = parse_spd_voices(garbage);
            assert_eq!(voices.len(), 1, "{garbage:?}");
            assert_eq!(
                voices[0].id, "",
                "the single default voice needs no voice type"
            );
        }
    }

    #[test]
    fn a_failing_online_provider_falls_back_to_the_local_one() {
        let online = FakeBackend::failing("the service did not answer");
        let local = FakeBackend::speaking();
        let engine = SpeechEngine::new(vec![
            (ProviderKind::Online, online.clone()),
            (ProviderKind::Local, local.clone()),
        ]);

        engine
            .speak(&speech_settings(ProviderKind::Online), "Read this.")
            .expect("the local fallback speaks");

        assert_eq!(online.calls(), ["Read this."]);
        assert_eq!(local.calls(), ["Read this."]);
    }

    #[test]
    fn total_failure_on_linux_names_online_and_local() {
        let online = FakeBackend::failing("the service did not answer");
        let local = FakeBackend::failing("Speech Dispatcher (spd-say) is not installed");
        let engine = SpeechEngine::new(vec![
            (ProviderKind::Online, online),
            (ProviderKind::Local, local),
        ]);

        let notice = engine
            .speak(&speech_settings(ProviderKind::Online), "Read this.")
            .expect_err("neither provider can speak");

        assert!(notice.contains("Online (Edge)"), "{notice}");
        assert!(notice.contains("Speech Dispatcher"), "{notice}");
        assert!(notice.contains("not installed"), "{notice}");
    }

    #[test]
    fn voices_come_from_the_selected_provider() {
        let sapi = Arc::new(FakeBackend {
            calls: Mutex::new(Vec::new()),
            result: Ok(()),
            voices: vec![Voice {
                id: "sapi-id".to_string(),
                name: "SAPI Voice".to_string(),
            }],
        });
        let engine = SpeechEngine::new(vec![(ProviderKind::Sapi, sapi)]);

        let voices = engine
            .voices(&speech_settings(ProviderKind::Sapi), ProviderKind::Sapi)
            .expect("voices");

        assert_eq!(voices[0].name, "SAPI Voice");
    }
}
