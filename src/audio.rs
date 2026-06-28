//! Audio processing utilities

use crate::{Result, VoiceprintError};
use hound::{WavReader, WavSpec, WavWriter};
use ndarray::{Array1, Array2};
use std::path::Path;

/// Audio buffer representation
#[derive(Clone, Debug)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub data: Array2<f32>, // [channels, samples]
}

impl AudioBuffer {
    pub fn new(sample_rate: u32, channels: u16, duration_secs: f32) -> Self {
        let samples = (sample_rate as f32 * duration_secs) as usize;
        let data = Array2::zeros((channels as usize, samples));
        Self {
            sample_rate,
            channels,
            data,
        }
    }

    pub fn from_mono(samples: Vec<f32>, sample_rate: u32) -> Self {
        let len = samples.len();
        let mut data = Array2::zeros((1, len));
        for (i, &s) in samples.iter().enumerate() {
            data[[0, i]] = s;
        }
        Self {
            sample_rate,
            channels: 1,
            data,
        }
    }

    pub fn duration(&self) -> f32 {
        self.data.shape()[1] as f32 / self.sample_rate as f32
    }

    pub fn num_samples(&self) -> usize {
        self.data.shape()[1]
    }

    pub fn channel(&self, ch: usize) -> Array1<f32> {
        self.data.row(ch).to_owned()
    }

    /// Load WAV file
    pub fn load_wav<P: AsRef<Path>>(path: P) -> Result<Self> {
        let reader = WavReader::open(path.as_ref())
            .map_err(|e| VoiceprintError::AudioError(e.to_string()))?;
        
        let spec = reader.spec();
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Int => {
                let max = (1 << (spec.bits_per_sample - 1)) as f32;
                reader
                    .into_samples::<i32>()
                    .filter_map(|s| s.ok())
                    .map(|s| s as f32 / max)
                    .collect()
            }
            hound::SampleFormat::Float => {
                reader
                    .into_samples::<f32>()
                    .filter_map(|s| s.ok())
                    .collect()
            }
        };

        Ok(Self::from_mono(samples, spec.sample_rate))
    }

    /// Save to WAV file
    pub fn save_wav<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let spec = WavSpec {
            channels: self.channels,
            sample_rate: self.sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };

        let mut writer = WavWriter::create(path.as_ref(), spec)
            .map_err(|e| VoiceprintError::AudioError(e.to_string()))?;

        for i in 0..self.num_samples() {
            let sample = self.data[[0, i]];
            writer.write_sample(sample)
                .map_err(|e| VoiceprintError::AudioError(e.to_string()))?;
        }

        writer.finalize()
            .map_err(|e| VoiceprintError::AudioError(e.to_string()))?;

        Ok(())
    }

    /// Resample to target sample rate
    pub fn resample(&self, target_rate: u32) -> Self {
        if self.sample_rate == target_rate {
            return self.clone();
        }

        // Simple linear interpolation resampling
        let ratio = self.sample_rate as f32 / target_rate as f32;
        let new_len = (self.num_samples() as f32 / ratio) as usize;
        let mut new_data = Array2::zeros((self.channels as usize, new_len));

        for ch in 0..self.channels as usize {
            for i in 0..new_len {
                let src_idx = (i as f32 * ratio) as usize;
                let frac = (i as f32 * ratio) - src_idx as f32;
                
                let s0 = self.data[[ch, src_idx.min(self.num_samples() - 1)]];
                let s1 = self.data[[ch, (src_idx + 1).min(self.num_samples() - 1)]];
                
                new_data[[ch, i]] = s0 * (1.0 - frac) + s1 * frac;
            }
        }

        Self {
            sample_rate: target_rate,
            channels: self.channels,
            data: new_data,
        }
    }

    /// Normalize audio to [-1, 1] range
    pub fn normalize(&self) -> Self {
        let max_amp = self.data.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
        if max_amp < 1e-6 {
            return self.clone();
        }

        let scale = 1.0 / max_amp;
        let mut new_data = self.data.clone();
        new_data.mapv_inplace(|x| x * scale);

        Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            data: new_data,
        }
    }
}

/// Pre-emphasis filter for speech processing
pub fn pre_emphasis(signal: &[f32], coef: f32) -> Vec<f32> {
    let mut result = vec![0.0f32; signal.len()];
    result[0] = signal[0];
    for i in 1..signal.len() {
        result[i] = signal[i] - coef * signal[i - 1];
    }
    result
}

/// Frame the audio signal
pub fn frame_signal(signal: &[f32], frame_len: usize, hop_len: usize) -> Vec<Vec<f32>> {
    let num_frames = (signal.len() - frame_len) / hop_len + 1;
    let mut frames = Vec::with_capacity(num_frames);

    for i in 0..num_frames {
        let start = i * hop_len;
        frames.push(signal[start..start + frame_len].to_vec());
    }

    frames
}

/// Apply window function (Hann window)
pub fn apply_window(frame: &mut [f32], window: &[f32]) {
    for (i, (f, w)) in frame.iter_mut().zip(window.iter()).enumerate() {
        *f *= w;
    }
}

/// Generate Hann window
pub fn hann_window(size: usize) -> Vec<f32> {
    (0..size)
        .map(|i| 0.5 - 0.5 * ((2.0 * std::f32::consts::PI * i as f32) / (size - 1) as f32).cos())
        .collect()
}
