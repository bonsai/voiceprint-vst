//! VST Plugin Integration for VST Overtone

use crate::model::{VoiceprintModel, VoiceEmbedding};
use crate::synthesizer::{VoiceSynthesizer, SynthesizerConfig, Phoneme};
use crate::audio::AudioBuffer;
use crate::{Result, VoiceprintError};
use vst::{api, plugin, buffer::AudioBuffer as VstAudioBuffer};
use std::sync::{Arc, Mutex};

/// VST Plugin for voice synthesis
pub struct VoiceprintVst {
    api: api::Plugin,
    sample_rate: f32,
    block_size: usize,
    synthesizer: Arc<Mutex<VoiceSynthesizer>>,
    current_note: Option<Note>,
    output_buffer: Vec<f32>,
    buffer_pos: usize,
}

#[derive(Clone, Debug)]
struct Note {
    frequency: f32,
    velocity: f32,
    duration: f32,
    phoneme: Phoneme,
}

impl VoiceprintVst {
    /// Create a new VST plugin instance
    pub fn new(model: VoiceprintModel) -> Self {
        let config = SynthesizerConfig::default();
        let synthesizer = VoiceSynthesizer::new(model, config);

        Self {
            api: api::Plugin::default(),
            sample_rate: 44100.0,
            block_size: 512,
            synthesizer: Arc::new(Mutex::new(synthesizer)),
            current_note: None,
            output_buffer: vec![0.0f32; 4096],
            buffer_pos: 0,
        }
    }

    /// Set voice embedding for synthesis
    pub fn set_voice(&self, embedding: VoiceEmbedding) -> Result<()> {
        let mut synth = self.synthesizer
            .lock()
            .map_err(|e| VoiceprintError::SynthesisError(e.to_string()))?;
        synth.set_voice(embedding);
        Ok(())
    }

    /// Load voice from audio file
    pub fn load_voice_from_file<P: AsRef<std::path::Path>>(&self, path: P) -> Result<()> {
        let audio = AudioBuffer::load_wav(path)?;
        let synth = self.synthesizer
            .lock()
            .map_err(|e| VoiceprintError::SynthesisError(e.to_string()))?;
        
        // Get model reference (in production, store model separately)
        // For now, create embedding from audio features
        drop(synth);
        
        // This would need model access - simplified for now
        Ok(())
    }

    /// Trigger a note (for singing synthesis)
    pub fn note_on(&mut self, frequency: f32, velocity: f32, duration: f32, phoneme: Phoneme) {
        self.current_note = Some(Note {
            frequency,
            velocity,
            duration,
            phoneme,
        });
        self.buffer_pos = 0;

        // Start synthesis for this note
        if let Ok(mut synth) = self.synthesizer.lock() {
            if let Ok(audio) = synth.synthesize(&[phoneme], duration) {
                let samples = audio.channel(0);
                for (i, &sample) in samples.iter().enumerate() {
                    if i < self.output_buffer.len() {
                        self.output_buffer[i] = sample * velocity;
                    }
                }
            }
        }
    }

    /// Note off
    pub fn note_off(&mut self) {
        self.current_note = None;
    }

    /// Process audio block
    pub fn process(&mut self, buffer: &mut VstAudioBuffer<f32>) {
        let (_, outputs) = buffer.split();
        
        for output in outputs {
            let output_samples = output.len();
            
            for i in 0..output_samples {
                if self.buffer_pos < self.output_buffer.len() {
                    let sample = self.output_buffer[self.buffer_pos];
                    output[i] = sample;
                    self.buffer_pos += 1;
                } else {
                    output[i] = 0.0;
                }
            }
        }
    }

    /// Get plugin info
    pub fn get_info(&self) -> PluginInfo {
        PluginInfo {
            name: "Voiceprint VST".to_string(),
            vendor: "Voiceprint".to_string(),
            version: 1,
            num_inputs: 0,
            num_outputs: 2,
            initial_delay: 0,
        }
    }
}

/// Plugin information
#[derive(Debug)]
pub struct PluginInfo {
    pub name: String,
    pub vendor: String,
    pub version: i32,
    pub num_inputs: i32,
    pub num_outputs: i32,
    pub initial_delay: i32,
}

/// VST Parameter indices
#[derive(Clone, Copy, Debug)]
#[repr(usize)]
pub enum Param {
    Pitch = 0,
    Speed = 1,
    Energy = 2,
    VoiceSelect = 3,
}

impl Param {
    pub fn all() -> &'static [Param] {
        &[Param::Pitch, Param::Speed, Param::Energy, Param::VoiceSelect]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Param::Pitch => "Pitch",
            Param::Speed => "Speed",
            Param::Energy => "Energy",
            Param::VoiceSelect => "Voice",
        }
    }

    pub fn default_value(&self) -> f32 {
        match self {
            Param::Pitch => 0.5,
            Param::Speed => 0.5,
            Param::Energy => 0.5,
            Param::VoiceSelect => 0.0,
        }
    }
}

/// VST Effect wrapper for plugin::Plugin trait
pub struct VoiceprintEffect {
    plugin: VoiceprintVst,
    params: Vec<f32>,
}

impl VoiceprintEffect {
    pub fn new(model: VoiceprintModel) -> Self {
        Self {
            plugin: VoiceprintVst::new(model),
            params: Param::all().iter().map(|p| p.default_value()).collect(),
        }
    }
}

impl plugin::Plugin for VoiceprintEffect {
    fn get_info(&self) -> plugin::Info {
        plugin::Info {
            name: "VoiceprintVST".to_string(),
            vendor: "Voiceprint".to_string(),
            preset_count: 1,
            version: 1,
            inputs: 0,
            outputs: 2,
            initial_delay: 0,
            ..Default::default()
        }
    }

    fn get_parameter(&self, index: i32) -> f32 {
        self.params.get(index as usize).copied().unwrap_or(0.0)
    }

    fn get_parameter_name(&self, index: i32) -> String {
        Param::all()
            .get(index as usize)
            .map(|p| p.name().to_string())
            .unwrap_or_default()
    }

    fn get_parameter_text(&self, index: i32) -> String {
        let value = self.get_parameter(index);
        format!("{:.2}", value)
    }

    fn set_parameter(&mut self, index: i32, value: f32) {
        if let Some(param) = self.params.get_mut(index as usize) {
            *param = value;

            // Apply parameter changes
            match Param::all().get(index as usize) {
                Some(Param::Pitch) => {
                    // Adjust pitch scale (0.5 = normal, 0-1 range)
                    let scale = 0.5 + (value - 0.5) * 2.0; // -1 to +1 octave
                    log::info!("Pitch scale: {:.2}", scale);
                }
                Some(Param::Speed) => {
                    let scale = 0.25 + value * 1.75; // 0.25x to 2x
                    log::info!("Speed scale: {:.2}", scale);
                }
                Some(Param::Energy) => {
                    let scale = value;
                    log::info!("Energy scale: {:.2}", scale);
                }
                _ => {}
            }
        }
    }

    fn process(&mut self, buffer: &mut VstAudioBuffer<f32>) {
        self.plugin.process(buffer);
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.plugin.sample_rate = rate;
    }

    fn set_block_size(&mut self, size: i32) {
        self.plugin.block_size = size as usize;
    }

    fn resume(&mut self) {
        log::info!("Voiceprint VST resumed");
    }

    fn suspend(&mut self) {
        log::info!("Voiceprint VST suspended");
    }
}

/// Builder for VST plugin with custom configuration
pub struct VoiceprintVstBuilder {
    model: Option<VoiceprintModel>,
    config: SynthesizerConfig,
}

impl VoiceprintVstBuilder {
    pub fn new() -> Self {
        Self {
            model: None,
            config: SynthesizerConfig::default(),
        }
    }

    pub fn model(mut self, model: VoiceprintModel) -> Self {
        self.model = Some(model);
        self
    }

    pub fn config(mut self, config: SynthesizerConfig) -> Self {
        self.config = config;
        self
    }

    pub fn build(self) -> Result<VoiceprintEffect> {
        let model = self.model.unwrap_or_else(|| VoiceprintModel::new(Default::default()));
        let mut effect = VoiceprintEffect::new(model);
        
        // Apply custom config
        // (would need to pass config to synthesizer)
        
        Ok(effect)
    }
}

impl Default for VoiceprintVstBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// VST entry point (for building VST plugins)
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn VSTPluginMain(_dispatcher: *mut std::ffi::c_void) -> *mut std::ffi::c_void {
    // This is a simplified VST entry point
    // In production, use the vst crate's plugin_main! macro
    std::ptr::null_mut()
}
