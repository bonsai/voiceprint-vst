//! Voice Print ML for VST Overtone and Web
//! 
//! A Rust library for voice cloning and synthesis using machine learning.

pub mod audio;
pub mod features;
pub mod model;
pub mod synthesizer;

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
pub mod wasm;

#[cfg(all(not(target_arch = "wasm32"), feature = "vst"))]
pub mod vst_plugin;

pub use audio::AudioBuffer;
pub use features::VoiceFeatures;
pub use model::VoiceprintModel;
pub use synthesizer::VoiceSynthesizer;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum VoiceprintError {
    #[error("Audio processing error: {0}")]
    AudioError(String),
    
    #[error("Model error: {0}")]
    ModelError(String),
    
    #[error("Feature extraction error: {0}")]
    FeatureError(String),
    
    #[error("Synthesis error: {0}")]
    SynthesisError(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, VoiceprintError>;
