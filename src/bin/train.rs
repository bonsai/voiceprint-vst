//! Voiceprint Model Training Binary
//! 
//! Usage: cargo run --bin voiceprint_train -- --data <data_dir> --output <model_path>

use voiceprint_vst::{AudioBuffer, VoiceprintModel, ModelTrainer, ModelConfig, TrainingSample};
use std::path::{Path, PathBuf};
use std::env;

fn main() {
    env_logger::init();
    
    let args: Vec<String> = env::args().collect();
    
    // Parse arguments
    let data_dir = parse_arg(&args, "--data").unwrap_or_else(|| "data/voices".to_string());
    let output_path = parse_arg(&args, "--output").unwrap_or_else(|| "model.bin".to_string());
    let epochs = parse_arg(&args, "--epochs").unwrap_or_else(|| "10".to_string()).parse().unwrap_or(10);
    
    println!("🎤 Voiceprint Training");
    println!("=====================");
    println!("Data directory: {}", data_dir);
    println!("Output path: {}", output_path);
    println!("Epochs: {}", epochs);
    
    // Load training data
    println!("\n📂 Loading training data...");
    let samples = load_training_data(&data_dir);
    
    if samples.is_empty() {
        eprintln!("❌ No training data found in {}", data_dir);
        eprintln!("Please place WAV files in speaker-named subdirectories:");
        eprintln!("  data/voices/speaker1/sample1.wav");
        eprintln!("  data/voices/speaker2/sample1.wav");
        std::process::exit(1);
    }
    
    println!("✅ Loaded {} samples from {} speakers", 
        samples.len(), 
        count_speakers(&samples));
    
    // Initialize model
    println!("\n🧠 Initializing model...");
    let config = ModelConfig {
        embedding_dim: 256,
        hidden_dim: 512,
        num_layers: 3,
        sample_rate: 22050,
        frame_rate: 100,
    };
    
    let model = VoiceprintModel::new(config);
    let mut trainer = ModelTrainer::new(model, 0.001);
    
    // Training loop
    println!("\n📈 Training...");
    for epoch in 0..epochs {
        let loss = trainer.train_batch(&samples);
        
        if (epoch + 1) % 1 == 0 {
            println!("  Epoch {}/{} - Loss: {:.6}", epoch + 1, epochs, loss);
        }
    }
    
    // Save model
    println!("\n💾 Saving model...");
    let final_model = trainer.into_model();
    
    if let Err(e) = final_model.save(&output_path) {
        eprintln!("❌ Failed to save model: {}", e);
        std::process::exit(1);
    }
    
    println!("✅ Model saved to {}", output_path);
    println!("\n🎉 Training complete!");
}

fn parse_arg(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].clone())
}

fn load_training_data(data_dir: &str) -> Vec<TrainingSample> {
    let mut samples = Vec::new();
    let data_path = Path::new(data_dir);
    
    if !data_path.exists() {
        return samples;
    }
    
    // Iterate through speaker directories
    if let Ok(entries) = std::fs::read_dir(data_path) {
        for entry in entries.filter_map(|e| e.ok()) {
            let speaker_path = entry.path();
            
            if !speaker_path.is_dir() {
                continue;
            }
            
            let speaker_id = speaker_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();
            
            // Load WAV files from speaker directory
            if let Ok(audio_entries) = std::fs::read_dir(&speaker_path) {
                for audio_entry in audio_entries.filter_map(|e| e.ok()) {
                    let audio_path = audio_entry.path();
                    
                    if audio_path.extension().and_then(|e| e.to_str()) == Some("wav") {
                        match AudioBuffer::load_wav(&audio_path) {
                            Ok(audio) => {
                                samples.push(TrainingSample {
                                    audio,
                                    speaker_id: speaker_id.clone(),
                                    transcript: None,
                                });
                            }
                            Err(e) => {
                                eprintln!("⚠️  Failed to load {}: {}", audio_path.display(), e);
                            }
                        }
                    }
                }
            }
        }
    }
    
    samples
}

fn count_speakers(samples: &[TrainingSample]) -> usize {
    use std::collections::HashSet;
    let speakers: HashSet<&str> = samples.iter()
        .map(|s| s.speaker_id.as_str())
        .collect();
    speakers.len()
}
