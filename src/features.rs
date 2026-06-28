//! Voice feature extraction (MFCC, Spectrogram, etc.)

use crate::audio::{frame_signal, apply_window, hann_window, pre_emphasis};
use crate::{Result, VoiceprintError};
use ndarray::{Array1, Array2};
use realfft::{RealFftPlanner, RealToComplex, ComplexToReal};
use rustfft::num_complex::Complex;

/// Voice features extracted from audio
#[derive(Clone, Debug)]
pub struct VoiceFeatures {
    pub mfcc: Array2<f32>,      // MFCC features [frames, num_ceps]
    pub spectrogram: Array2<f32>, // Power spectrogram [freq_bins, frames]
    pub f0: Array1<f32>,        // Fundamental frequency contour
    pub duration: f32,          // Duration in seconds
}

impl VoiceFeatures {
    pub fn new(
        mfcc: Array2<f32>,
        spectrogram: Array2<f32>,
        f0: Array1<f32>,
        duration: f32,
    ) -> Self {
        Self {
            mfcc,
            spectrogram,
            f0,
            duration,
        }
    }

    /// Extract all voice features from audio samples
    pub fn extract(samples: &[f32], sample_rate: u32) -> Result<Self> {
        let duration = samples.len() as f32 / sample_rate as f32;

        // Pre-emphasis
        let emphasized = pre_emphasis(samples, 0.97);

        // Framing parameters
        let frame_duration_ms = 25;
        let hop_duration_ms = 10;
        let frame_len = (sample_rate as f32 * frame_duration_ms as f32 / 1000.0) as usize;
        let hop_len = (sample_rate as f32 * hop_duration_ms as f32 / 1000.0) as usize;

        // Frame the signal
        let mut frames = frame_signal(&emphasized, frame_len, hop_len);

        // Apply Hann window
        let window = hann_window(frame_len);
        for frame in &mut frames {
            apply_window(frame, &window);
        }

        // FFT
        let mut planner = RealFftPlanner::new();
        let fft = planner.plan_fft_forward(frame_len);
        let mut spectrum: Vec<Vec<Complex<f32>>> = Vec::with_capacity(frames.len());

        for frame in &frames {
            let mut complex_buf = vec![Complex::new(0.0, 0.0); fft.get_output_size()];
            fft.process(frame, &mut complex_buf)
                .map_err(|e| VoiceprintError::FeatureError(format!("FFT error: {}", e)))?;
            spectrum.push(complex_buf);
        }

        // Power spectrogram
        let num_freq_bins = frame_len / 2 + 1;
        let num_frames = spectrum.len();
        let mut spec_data = Array2::zeros((num_freq_bins, num_frames));

        for (frame_idx, frame_spectrum) in spectrum.iter().enumerate() {
            for (freq_idx, &val) in frame_spectrum.iter().take(num_freq_bins).enumerate() {
                spec_data[[freq_idx, frame_idx]] = val.norm_sqr();
            }
        }

        // Mel filterbank
        let num_mel_bins = 80;
        let mel_filterbank = create_mel_filterbank(num_freq_bins, num_mel_bins, sample_rate);
        
        let mel_spec = apply_mel_filterbank(&spec_data, &mel_filterbank);
        
        // Log mel spectrogram
        let log_mel_spec = mel_spec.mapv(|x| (x + 1e-10).ln());

        // MFCC (DCT-II)
        let num_ceps = 13;
        let mfcc = dct_ii(&log_mel_spec, num_ceps);

        // F0 estimation (simple autocorrelation method)
        let f0 = estimate_f0(&frames, sample_rate);

        Ok(Self::new(mfcc, spec_data, f0, duration))
    }

    /// Get mean MFCC vector (voice embedding)
    pub fn mean_mfcc(&self) -> Array1<f32> {
        let num_frames = self.mfcc.shape()[0];
        let num_ceps = self.mfcc.shape()[1];
        let mut mean = Array1::zeros(num_ceps);

        for i in 0..num_frames {
            for j in 0..num_ceps {
                mean[j] += self.mfcc[[i, j]];
            }
        }

        mean.mapv(|x| x / num_frames as f32)
    }

    /// Get delta MFCC (temporal dynamics)
    pub fn delta_mfcc(&self) -> Array2<f32> {
        let num_frames = self.mfcc.shape()[0];
        let num_ceps = self.mfcc.shape()[1];
        let mut delta = Array2::zeros((num_frames, num_ceps));

        for t in 1..num_frames - 1 {
            for j in 0..num_ceps {
                delta[[t, j]] = (self.mfcc[[t + 1, j]] - self.mfcc[[t - 1, j]]) * 0.5;
            }
        }

        // Copy boundary values
        delta.row(0).assign(&delta.row(1));
        delta.row(num_frames - 1).assign(&delta.row(num_frames - 2));

        delta
    }
}

/// Create Mel filterbank
fn create_mel_filterbank(num_freq_bins: usize, num_mel_bins: usize, sample_rate: u32) -> Array2<f32> {
    let nyquist = sample_rate as f32 / 2.0;
    
    // Convert frequency bins to Hz
    let freqs: Vec<f32> = (0..num_freq_bins)
        .map(|i| i as f32 * nyquist / num_freq_bins as f32)
        .collect();

    // Convert to Mel scale
    let mel_min = hz_to_mel(0.0);
    let mel_max = hz_to_mel(nyquist);
    let mel_step = (mel_max - mel_min) / (num_mel_bins + 1) as f32;

    // Mel filterbank centers
    let mel_centers: Vec<f32> = (0..num_mel_bins + 2)
        .map(|i| mel_min + i as f32 * mel_step)
        .collect();

    let mut filterbank = Array2::zeros((num_freq_bins, num_mel_bins));

    for i in 0..num_mel_bins {
        let mel_low = mel_centers[i];
        let mel_center = mel_centers[i + 1];
        let mel_high = mel_centers[i + 2];

        for (j, &freq) in freqs.iter().enumerate() {
            let mel = hz_to_mel(freq);
            
            if mel > mel_low && mel <= mel_center {
                filterbank[[j, i]] = (mel - mel_low) / (mel_center - mel_low);
            } else if mel > mel_center && mel < mel_high {
                filterbank[[j, i]] = (mel_high - mel) / (mel_high - mel_center);
            }
        }
    }

    filterbank
}

/// Apply Mel filterbank to spectrogram
fn apply_mel_filterbank(spectrogram: &Array2<f32>, filterbank: &Array2<f32>) -> Array2<f32> {
    let num_frames = spectrogram.shape()[1];
    let num_mel_bins = filterbank.shape()[1];
    let mut mel_spec = Array2::zeros((num_mel_bins, num_frames));

    for t in 0..num_frames {
        for m in 0..num_mel_bins {
            let mut sum = 0.0;
            for f in 0..spectrogram.shape()[0] {
                sum += spectrogram[[f, t]] * filterbank[[f, m]];
            }
            mel_spec[[m, t]] = sum;
        }
    }

    mel_spec
}

/// DCT-II transformation for MFCC
fn dct_ii(log_mel_spec: &Array2<f32>, num_ceps: usize) -> Array2<f32> {
    let num_frames = log_mel_spec.shape()[1];
    let num_mel_bins = log_mel_spec.shape()[0];
    let mut mfcc = Array2::zeros((num_frames, num_ceps));

    for t in 0..num_frames {
        for k in 0..num_ceps {
            let mut sum = 0.0;
            for m in 0..num_mel_bins {
                sum += log_mel_spec[[m, t]] 
                    * ((std::f32::consts::PI * (m as f32 + 0.5) * k as f32) / num_mel_bins as f32).cos();
            }
            mfcc[[t, k]] = sum * (2.0 / num_mel_bins as f32).sqrt();
        }
        // Scale first coefficient
        mfcc[[t, 0]] *= 0.5;
    }

    mfcc
}

/// Estimate F0 using autocorrelation
fn estimate_f0(frames: &[Vec<f32>], sample_rate: u32) -> Array1<f32> {
    let num_frames = frames.len();
    let mut f0 = Array1::zeros(num_frames);

    let min_f0 = 80.0;  // Minimum F0 in Hz
    let max_f0 = 400.0; // Maximum F0 in Hz
    let min_lag = (sample_rate as f32 / max_f0) as usize;
    let max_lag = (sample_rate as f32 / min_f0) as usize;

    for (frame_idx, frame) in frames.iter().enumerate() {
        let mut best_lag = min_lag;
        let mut max_corr = 0.0;

        for lag in min_lag..max_lag.min(frame.len() - 1) {
            let mut corr = 0.0;
            let mut energy = 0.0;
            
            for i in 0..frame.len() - lag {
                corr += frame[i] * frame[i + lag];
                energy += frame[i] * frame[i];
            }

            if energy > 1e-6 {
                corr /= energy;
            }

            if corr > max_corr {
                max_corr = corr;
                best_lag = lag;
            }
        }

        f0[frame_idx] = if max_corr > 0.3 {
            sample_rate as f32 / best_lag as f32
        } else {
            0.0  // Unvoiced
        };
    }

    f0
}

/// Convert Hz to Mel scale
fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

/// Convert Mel to Hz scale
#[allow(dead_code)]
fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0_f32.powf(mel / 2595.0) - 1.0)
}
