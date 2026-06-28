//! WASM Bindings for Web Browser
//! 
//! This module provides JavaScript-compatible interfaces for the voiceprint library.

#![cfg(target_arch = "wasm32")]

use crate::audio::AudioBuffer;
use crate::model::{VoiceprintModel, VoiceEmbedding, ModelConfig};
use crate::synthesizer::{VoiceSynthesizer, SynthesizerConfig};
use crate::features::VoiceFeatures;
use wasm_bindgen::prelude::*;
use serde::{Serialize, Deserialize};

/// WASM-compatible voice synthesizer
#[wasm_bindgen]
pub struct VoiceSynthWasm {
    model: VoiceprintModel,
    synthesizer: VoiceSynthesizer,
    current_embedding: Option<VoiceEmbedding>,
}

#[wasm_bindgen]
impl VoiceSynthWasm {
    /// Create a new voice synthesizer
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<VoiceSynthWasm, JsValue> {
        // Set up panic hook for better error messages
        #[cfg(feature = "wasm")]
        console_error_panic_hook::set_once();

        let config = ModelConfig::default();
        let model = VoiceprintModel::new(config.clone());
        let synth_config = SynthesizerConfig::default();
        let synthesizer = VoiceSynthesizer::new(model.clone(), synth_config);

        Ok(Self {
            model,
            synthesizer,
            current_embedding: None,
        })
    }

    /// Load voice embedding from JSON string
    #[wasm_bindgen]
    pub fn load_voice(&mut self, embed_json: &str) -> Result<(), JsValue> {
        let embedding: VoiceEmbedding = serde_json::from_str(embed_json)
            .map_err(|e| JsValue::from_str(&format!("Failed to parse embedding: {}", e)))?;
        
        self.current_embedding = Some(embedding.clone());
        self.synthesizer.set_voice(embedding);
        Ok(())
    }

    /// Load voice from audio data (Float32Array)
    #[wasm_bindgen]
    pub fn load_voice_from_audio(&mut self, audio_data: &js_sys::Float32Array, sample_rate: u32) -> Result<(), JsValue> {
        let samples = audio_data.to_vec();
        let audio = AudioBuffer::from_mono(samples, sample_rate);
        
        let embedding = self.model.extract_embedding(&audio)
            .map_err(|e| JsValue::from_str(&format!("Failed to extract embedding: {}", e)))?;
        
        self.current_embedding = Some(embedding.clone());
        self.synthesizer.set_voice(embedding);
        Ok(())
    }

    /// Synthesize speech from text, returns Float32Array
    #[wasm_bindgen]
    pub fn synthesize(&self, text: &str) -> Result<js_sys::Float32Array, JsValue> {
        let _embedding = self.current_embedding
            .as_ref()
            .ok_or_else(|| JsValue::from_str("No voice embedding loaded"))?;

        let audio = self.synthesizer.synthesize_text(text)
            .map_err(|e| JsValue::from_str(&format!("Synthesis failed: {}", e)))?;

        let samples = audio.channel(0);
        let result = js_sys::Float32Array::new_with_length(samples.len() as u32);
        result.copy_from(samples.as_slice().unwrap());
        Ok(result)
    }

    /// Voice conversion - convert source audio to target voice
    #[wasm_bindgen]
    pub fn convert_voice(&self, source_audio: &js_sys::Float32Array, sample_rate: u32) -> Result<js_sys::Float32Array, JsValue> {
        let _embedding = self.current_embedding
            .as_ref()
            .ok_or_else(|| JsValue::from_str("No voice embedding loaded"))?;

        let samples = source_audio.to_vec();
        let audio = AudioBuffer::from_mono(samples, sample_rate);

        let converted = self.synthesizer.voice_conversion(&audio, self.current_embedding.as_ref().unwrap())
            .map_err(|e| JsValue::from_str(&format!("Voice conversion failed: {}", e)))?;

        let result = js_sys::Float32Array::new_with_length(converted.num_samples() as u32);
        result.copy_from(converted.channel(0).as_slice().unwrap());
        Ok(result)
    }

    /// Extract voice embedding as JSON string
    #[wasm_bindgen]
    pub fn extract_embedding(&self, audio_data: &js_sys::Float32Array, sample_rate: u32) -> Result<String, JsValue> {
        let samples = audio_data.to_vec();
        let audio = AudioBuffer::from_mono(samples, sample_rate);

        let embedding = self.model.extract_embedding(&audio)
            .map_err(|e| JsValue::from_str(&format!("Failed to extract embedding: {}", e)))?;

        let json = serde_json::to_string(&embedding)
            .map_err(|e| JsValue::from_str(&format!("Failed to serialize: {}", e)))?;

        Ok(json)
    }

    /// Get sample rate
    #[wasm_bindgen(getter)]
    pub fn sample_rate(&self) -> u32 {
        self.synthesizer.config().sample_rate
    }

    /// Get voice embedding dimension
    #[wasm_bindgen(getter)]
    pub fn embedding_dim(&self) -> usize {
        self.model.config().embedding_dim
    }
}

impl Default for VoiceSynthWasm {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

/// Voice embedding data for JSON serialization
#[derive(Serialize, Deserialize)]
pub struct EmbeddingData {
    pub vector: Vec<f32>,
    pub speaker_id: Option<String>,
}

/// Audio processing utilities for WASM
#[wasm_bindgen]
pub struct AudioProcessor;

#[wasm_bindgen]
impl AudioProcessor {
    /// Normalize audio to [-1, 1] range
    #[wasm_bindgen]
    pub fn normalize(audio: &js_sys::Float32Array) -> js_sys::Float32Array {
        let samples = audio.to_vec();
        let max_amp = samples.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
        
        if max_amp < 1e-6 {
            return audio.clone();
        }

        let scale = 1.0 / max_amp;
        let normalized: Vec<f32> = samples.iter().map(|x| x * scale).collect();
        
        let result = js_sys::Float32Array::new_with_length(normalized.len() as u32);
        result.copy_from(&normalized);
        result
    }

    /// Resample audio to target sample rate
    #[wasm_bindgen]
    pub fn resample(audio: &js_sys::Float32Array, from_rate: u32, to_rate: u32) -> js_sys::Float32Array {
        if from_rate == to_rate {
            return audio.clone();
        }

        let samples = audio.to_vec();
        let ratio = from_rate as f32 / to_rate as f32;
        let new_len = (samples.len() as f32 / ratio) as usize;
        
        let mut resampled = Vec::with_capacity(new_len);
        for i in 0..new_len {
            let src_idx = (i as f32 * ratio) as usize;
            let frac = (i as f32 * ratio) - src_idx as f32;
            
            let s0 = samples.get(src_idx).copied().unwrap_or(0.0);
            let s1 = samples.get(src_idx + 1).copied().unwrap_or(0.0);
            
            resampled.push(s0 * (1.0 - frac) + s1 * frac);
        }

        let result = js_sys::Float32Array::new_with_length(resampled.len() as u32);
        result.copy_from(&resampled);
        result
    }

    /// Compute RMS level of audio
    #[wasm_bindgen]
    pub fn rms_level(audio: &js_sys::Float32Array) -> f32 {
        let samples = audio.to_vec();
        let sum_squares: f32 = samples.iter().map(|x| x * x).sum();
        (sum_squares / samples.len() as f32).sqrt()
    }

    /// Detect silence in audio (returns start sample of non-silent region)
    #[wasm_bindgen]
    pub fn detect_silence_start(audio: &js_sys::Float32Array, threshold: f32) -> u32 {
        let samples = audio.to_vec();
        for (i, &sample) in samples.iter().enumerate() {
            if sample.abs() > threshold {
                return i as u32;
            }
        }
        samples.len() as u32
    }
}

/// Feature extraction for visualization
#[wasm_bindgen]
pub struct FeatureExtractor;

#[wasm_bindgen]
impl FeatureExtractor {
    /// Extract MFCC features, returns 2D array as flat Float32Array with metadata
    #[wasm_bindgen]
    pub fn extract_mfcc(audio: &js_sys::Float32Array, sample_rate: u32) -> JsValue {
        let samples = audio.to_vec();
        
        match VoiceFeatures::extract(&samples, sample_rate) {
            Ok(features) => {
                let mfcc = features.mfcc;
                let (frames, dims) = mfcc.dim();
                
                let mut data = Vec::with_capacity(frames * dims);
                for i in 0..frames {
                    for j in 0..dims {
                        data.push(mfcc[[i, j]]);
                    }
                }

                let result = js_sys::Float32Array::new_with_length(data.len() as u32);
                result.copy_from(&data);

                // Return object with data and metadata
                let obj = js_sys::Object::new();
                js_sys::Reflect::set(&obj, &JsValue::from_str("data"), &result).unwrap();
                js_sys::Reflect::set(&obj, &JsValue::from_str("frames"), &JsValue::from_f64(frames as f64)).unwrap();
                js_sys::Reflect::set(&obj, &JsValue::from_str("dims"), &JsValue::from_f64(dims as f64)).unwrap();
                
                obj.into()
            }
            Err(e) => {
                js_sys::Reflect::set(&js_sys::Object::new(), 
                    &JsValue::from_str("error"), 
                    &JsValue::from_str(&e.to_string())).unwrap().into()
            }
        }
    }

    /// Extract F0 contour, returns Float32Array
    #[wasm_bindgen]
    pub fn extract_f0(audio: &js_sys::Float32Array, sample_rate: u32) -> js_sys::Float32Array {
        let samples = audio.to_vec();
        
        match VoiceFeatures::extract(&samples, sample_rate) {
            Ok(features) => {
                let f0 = features.f0;
                let result = js_sys::Float32Array::new_with_length(f0.len() as u32);
                result.copy_from(f0.as_slice().unwrap());
                result
            }
            Err(_) => {
                js_sys::Float32Array::new_with_length(0)
            }
        }
    }
}

/// Initialize logging for debugging
#[wasm_bindgen]
pub fn init_logging() {
    #[cfg(feature = "wasm")]
    console_error_panic_hook::set_once();
    
    log::set_max_level(log::LevelFilter::Info);
}

/// Get library version
#[wasm_bindgen]
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
