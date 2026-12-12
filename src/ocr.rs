//! OCR models and the recognizer seam: the bundled small pair through
//! oar-ocr, tiny and medium fetched from the upstream registry on request.

use std::path::PathBuf;

use crate::capture::Capture;

/// The three PP-OCRv6 sizes. Small is bundled with the installer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OcrModel {
    Tiny,
    #[default]
    Small,
    Medium,
}

impl OcrModel {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "tiny" => Some(Self::Tiny),
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tiny => "tiny",
            Self::Small => "small",
            Self::Medium => "medium",
        }
    }

    /// The Settings label, with the bundled size called out.
    pub fn label(self) -> &'static str {
        match self {
            Self::Tiny => "tiny",
            Self::Small => "small (bundled)",
            Self::Medium => "medium",
        }
    }

    pub fn is_bundled(self) -> bool {
        self == Self::Small
    }

    /// Detection, recognition and dictionary files, in fetch order.
    pub fn files(self) -> [&'static str; 3] {
        match self {
            Self::Tiny => [
                "pp-ocrv6_tiny_det.onnx",
                "pp-ocrv6_tiny_rec.onnx",
                "ppocrv6_tiny_dict.txt",
            ],
            Self::Small => [
                "pp-ocrv6_small_det.onnx",
                "pp-ocrv6_small_rec.onnx",
                "ppocrv6_dict.txt",
            ],
            Self::Medium => [
                "pp-ocrv6_medium_det.onnx",
                "pp-ocrv6_medium_rec.onnx",
                "ppocrv6_dict.txt",
            ],
        }
    }
}

/// Which models are on this machine. Small never needs a download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Models {
    pub active: OcrModel,
    pub tiny: bool,
    pub medium: bool,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            active: OcrModel::Small,
            tiny: false,
            medium: false,
        }
    }
}

impl Models {
    /// Reads the persisted choice and the cache, falling back to the bundled
    /// size when the chosen download is gone.
    pub fn detect(active: OcrModel, cached: impl Fn(&str) -> bool) -> Self {
        let present = |model: OcrModel| model.files().iter().all(|name| cached(name));
        let mut models = Self {
            active,
            tiny: present(OcrModel::Tiny),
            medium: present(OcrModel::Medium),
        };
        if !models.available(models.active) {
            models.active = OcrModel::Small;
        }
        models
    }

    pub fn available(&self, model: OcrModel) -> bool {
        match model {
            OcrModel::Tiny => self.tiny,
            OcrModel::Small => true,
            OcrModel::Medium => self.medium,
        }
    }

    pub fn mark_downloaded(&mut self, model: OcrModel) {
        match model {
            OcrModel::Tiny => self.tiny = true,
            OcrModel::Medium => self.medium = true,
            OcrModel::Small => {}
        }
    }

    /// Switches without reinstalling; a missing download is refused with a
    /// message that says what to do.
    pub fn switch(&mut self, model: OcrModel) -> Result<(), String> {
        if !self.available(model) {
            return Err(format!(
                "Download the {} model in Settings before switching to it.",
                model.as_str()
            ));
        }
        self.active = model;
        Ok(())
    }
}

/// Why OCR produced nothing usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OcrError {
    /// The models could not be loaded or the engine failed.
    Engine(String),
    /// The engine ran but found no text in the Capture.
    NoText,
}

impl OcrError {
    pub fn message(&self) -> String {
        match self {
            Self::Engine(detail) => format!("OCR could not read the Capture: {detail}"),
            Self::NoText => "No text was found in the Capture.".to_string(),
        }
    }
}

/// One blocking recognition, run on a background thread. Tests replace it.
pub trait OcrEngine: Send + Sync {
    fn recognize(&self, capture: &Capture, model: OcrModel) -> Result<String, OcrError>;
    /// Fetches and verifies the pair for a downloadable size into the cache.
    fn download(&self, model: OcrModel) -> Result<(), String>;
}

/// No engine: the default for Shell constructors used before the build wires one.
pub struct UnavailableOcr;

impl OcrEngine for UnavailableOcr {
    fn recognize(&self, _capture: &Capture, _model: OcrModel) -> Result<String, OcrError> {
        Err(OcrError::Engine(
            "the OCR engine is not available in this build".to_string(),
        ))
    }

    fn download(&self, _model: OcrModel) -> Result<(), String> {
        Err("the OCR engine is not available in this build.".to_string())
    }
}

/// The real PP-OCRv6 engine through oar-ocr on statically linked ONNX Runtime.
pub struct OarOcrEngine {
    /// Built sessions, one size at a time: building ONNX sessions on every
    /// Capture is the dominant OCR cost, so build once and reuse.
    cached: std::sync::Mutex<Option<(OcrModel, oar_ocr::oarocr::OAROCR)>>,
}

const SMALL_DET: &[u8] = include_bytes!("../assets/ocr/pp-ocrv6_small_det.onnx");
const SMALL_REC: &[u8] = include_bytes!("../assets/ocr/pp-ocrv6_small_rec.onnx");
const SMALL_DICT: &str = include_str!("../assets/ocr/ppocrv6_dict.txt");

impl OarOcrEngine {
    pub fn new() -> Self {
        Self {
            cached: std::sync::Mutex::new(None),
        }
    }

    fn build(model: OcrModel) -> Result<oar_ocr::oarocr::OAROCR, OcrError> {
        let builder = match model {
            OcrModel::Small => {
                oar_ocr::oarocr::OAROCRBuilder::new(SMALL_DET, SMALL_REC, PathBuf::new())
                    .character_dict_content(SMALL_DICT)
                    // The official PP-OCRv6 small detection defaults.
                    .text_detection_config(oar_ocr::domain::tasks::TextDetectionConfig {
                        score_threshold: 0.2,
                        box_threshold: 0.45,
                        unclip_ratio: 1.4,
                        max_candidates: 3000,
                        ..Default::default()
                    })
            }
            OcrModel::Tiny => {
                oar_ocr::oarocr::OAROCRBuilder::pp_ocrv6(oar_ocr::oarocr::PpOcrV6Size::Tiny)
            }
            OcrModel::Medium => {
                oar_ocr::oarocr::OAROCRBuilder::pp_ocrv6(oar_ocr::oarocr::PpOcrV6Size::Medium)
            }
        };
        builder
            .build()
            .map_err(|error| OcrError::Engine(error.to_string()))
    }
}

impl Default for OarOcrEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl OcrEngine for OarOcrEngine {
    fn recognize(&self, capture: &Capture, model: OcrModel) -> Result<String, OcrError> {
        let image = capture_to_rgb(capture)?;
        let mut cached = self
            .cached
            .lock()
            .expect("the OCR engine cache mutex is poisoned");
        if cached.as_ref().map(|(cached_model, _)| *cached_model) != Some(model) {
            *cached = Some((model, Self::build(model)?));
        }
        let ocr = &cached.as_ref().expect("the engine was just built").1;
        let mut pages = ocr
            .predict_with_rows(vec![image])
            .map_err(|error| OcrError::Engine(error.to_string()))?;
        let page = pages.pop().ok_or(OcrError::NoText)?;
        let text = page
            .page
            .text_by_rows(&page.row_ids)
            .map_err(|error| OcrError::Engine(error.to_string()))?;
        let text = text.trim().to_string();
        if text.is_empty() {
            Err(OcrError::NoText)
        } else {
            Ok(text)
        }
    }

    fn download(&self, model: OcrModel) -> Result<(), String> {
        if model.is_bundled() {
            return Ok(());
        }
        for name in model.files() {
            oar_ocr::download::fetch(name).map_err(|error| {
                format!(
                    "The {} model could not be downloaded or verified: {error}.",
                    model.as_str()
                )
            })?;
        }
        Ok(())
    }
}

fn capture_to_rgb(capture: &Capture) -> Result<image::RgbImage, OcrError> {
    let mut rgb = Vec::with_capacity(capture.width as usize * capture.height as usize * 3);
    for pixel in capture.rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&pixel[..3]);
    }
    image::RgbImage::from_raw(capture.width, capture.height, rgb)
        .ok_or_else(|| OcrError::Engine("the Capture bitmap is incomplete".to_string()))
}

/// Whether this build can see the downloaded files in oar-ocr's cache.
pub fn cache_has(name: &str) -> bool {
    oar_ocr::download::cache_dir().join(name).is_file()
}

#[cfg(test)]
mod tests {
    use super::{Models, OcrModel};

    fn none_cached(_name: &str) -> bool {
        false
    }

    #[test]
    fn the_bundled_small_model_is_the_default_and_always_available() {
        let models = Models::detect(OcrModel::Small, none_cached);

        assert_eq!(models.active, OcrModel::Small);
        assert!(models.available(OcrModel::Small));
        assert!(!models.available(OcrModel::Tiny));
        assert!(!models.available(OcrModel::Medium));
        assert!(OcrModel::Small.is_bundled());
        assert!(!OcrModel::Tiny.is_bundled());
    }

    #[test]
    fn switching_to_a_missing_download_is_refused_with_an_english_message() {
        let mut models = Models::default();

        let error = models.switch(OcrModel::Tiny).expect_err("not downloaded");
        assert_eq!(
            error,
            "Download the tiny model in Settings before switching to it."
        );
        assert_eq!(models.active, OcrModel::Small, "the choice is unchanged");

        let error = models.switch(OcrModel::Medium).expect_err("not downloaded");
        assert!(error.contains("medium"), "{error}");
    }

    #[test]
    fn a_downloaded_pair_can_be_activated_without_reinstalling() {
        let mut models = Models::default();
        models.mark_downloaded(OcrModel::Tiny);

        models.switch(OcrModel::Tiny).expect("downloaded");

        assert_eq!(models.active, OcrModel::Tiny);
        assert!(models.available(OcrModel::Tiny));
    }

    #[test]
    fn a_persisted_download_that_disappeared_falls_back_to_small() {
        let all_cached = |name: &str| {
            OcrModel::Tiny.files().contains(&name) || OcrModel::Medium.files().contains(&name)
        };
        let models = Models::detect(OcrModel::Medium, all_cached);
        assert_eq!(models.active, OcrModel::Medium);
        assert!(models.tiny && models.medium);

        let gone = Models::detect(OcrModel::Medium, none_cached);
        assert_eq!(gone.active, OcrModel::Small);
        assert!(!gone.medium);
    }

    #[test]
    fn a_partial_pair_is_not_available() {
        let only_detector = |name: &str| name.ends_with("_det.onnx");
        let models = Models::detect(OcrModel::Small, only_detector);

        assert!(!models.tiny, "detector alone is not a usable pair");
        assert!(!models.medium);
    }

    #[test]
    fn model_names_round_trip_through_the_settings_text() {
        for model in [OcrModel::Tiny, OcrModel::Small, OcrModel::Medium] {
            assert_eq!(OcrModel::parse(model.as_str()), Some(model));
        }
        assert_eq!(OcrModel::parse("huge"), None);
        assert_eq!(OcrModel::parse(" TINY "), Some(OcrModel::Tiny));
    }
}
