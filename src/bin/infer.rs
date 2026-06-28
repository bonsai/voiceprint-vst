//! Voiceprint Inference Binary
//! 
//! Usage: 
//!   Extract embedding: cargo run --bin voiceprint_infer -- --model <model> --input <audio> --output-embed <embed.json>
//!   Synthesize: cargo run --bin voiceprint_infer -- --model <model> --embed <embed> --text "hello" --output <out.wav>
//!   Voice conversion: cargo run --bin voiceprint_infer -- --model <model> --input <src.wav> --target-embed <tgt.json> --output <out.wav>

use voiceprint_vst::{AudioBuffer, VoiceprintModel, VoiceSynthesizer, SynthesizerConfig, VoiceEmbedding};
use std::env;
use std::path::Path;

fn main() {
    env_logger::init();
    
    let args: Vec<String> = env::args().collect();
    
    // Parse arguments
    let model_path = parse_arg(&args, "--model").unwrap_or_else(|| "model.bin".to_string());
    let input_audio = parse_arg(&args, "--input");
    let embed_path = parse_arg(&args, "--embed");
    let output_embed = parse_arg(&args, "--output-embed");
    let target_embed = parse_arg(&args, "--target-embed");
    let text = parse_arg(&args, "--text");
    let output_audio = parse_arg(&args, "--output");
    
    println!("🎤 Voiceprint Inference");
    println!("======================");
    
    // Load model
    println!("\n📥 Loading model from {}...", model_path);
    let model = VoiceprintModel::load(&model_path).unwrap_or_else(|_| {
        println!("⚠️  Model not found, using default model");
        VoiceprintModel::new(Default::default())
    });
    println!("✅ Model loaded");
    
    // Mode 1: Extract embedding from audio
    if let Some(input) = &input_audio {
        if let Some(output_embed_path) = &output_embed {
            extract_embedding(&model, input, output_embed_path);
            return;
        }
    }
    
    // Mode 2: Synthesize from text
    if let Some(text_to_speak) = &text {
        if let Some(output_path) = &output_audio {
            if let Some(embed_file) = &embed_path {
                synthesize_text(&model, embed_file, text_to_speak, output_path);
                return;
            } else {
                eprintln!("❌ --embed required for synthesis");
                std::process::exit(1);
            }
        }
    }
    
    // Mode 3: Voice conversion
    if let Some(input) = &input_audio {
        if let Some(target) = &target_embed {
            if let Some(output_path) = &output_audio {
                voice_conversion(&model, input, target, output_path);
                return;
            }
        }
    }
    
    // Show usage
    print_usage();
}

fn print_usage() {
    println!("\n📖 Usage:");
    println!("  Extract voice embedding:");
    println!("    voiceprint_infer --model <model> --input <audio.wav> --output-embed <embed.json>");
    println!();
    println!("  Synthesize speech from text:");
    println!("    voiceprint_infer --model <model> --embed <voice.json> --text \"hello world\" --output <out.wav>");
    println!();
    println!("  Voice conversion:");
    println!("    voiceprint_infer --model <model> --input <src.wav> --target-embed <tgt.json> --output <out.wav>");
}

fn extract_embedding(model: &VoiceprintModel, input_path: &str, output_path: &str) {
    println!("\n🎵 Loading audio: {}", input_path);
    
    let audio = AudioBuffer::load_wav(input_path).unwrap_or_else(|e| {
        eprintln!("❌ Failed to load audio: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Audio loaded ({}s, {}Hz)", audio.duration(), audio.sample_rate);
    
    println!("\n🔍 Extracting voice embedding...");
    let embedding = model.extract_embedding(&audio).unwrap_or_else(|e| {
        eprintln!("❌ Failed to extract embedding: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Embedding extracted (dim: {})", embedding.vector.len());
    
    // Save embedding
    println!("\n💾 Saving embedding to {}...", output_path);
    let json = serde_json::to_string_pretty(&embedding).unwrap();
    std::fs::write(output_path, json).unwrap_or_else(|e| {
        eprintln!("❌ Failed to save embedding: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Embedding saved!");
    
    // Print similarity test if we have another embedding
    if let Ok(test_embed) = std::env::var("TEST_EMBED") {
        if let Ok(data) = std::fs::read_to_string(&test_embed) {
            if let Ok(other) = serde_json::from_str::<VoiceEmbedding>(&data) {
                let sim = embedding.similarity(&other);
                println!("\n📊 Similarity with {}: {:.4}", test_embed, sim);
            }
        }
    }
}

fn synthesize_text(model: &VoiceprintModel, embed_path: &str, text: &str, output_path: &str) {
    println!("\n📥 Loading voice embedding: {}", embed_path);
    
    let embed_data = std::fs::read_to_string(embed_path).unwrap_or_else(|e| {
        eprintln!("❌ Failed to read embedding: {}", e);
        std::process::exit(1);
    });
    
    let embedding: VoiceEmbedding = serde_json::from_str(&embed_data).unwrap_or_else(|e| {
        eprintln!("❌ Failed to parse embedding: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Voice loaded: {:?}", embedding.speaker_id);
    
    // Create synthesizer
    let config = SynthesizerConfig::default();
    let mut synthesizer = VoiceSynthesizer::new(model.clone(), config);
    synthesizer.set_voice(embedding);
    
    println!("\n🗣️  Synthesizing: \"{}\"", text);
    
    let audio = synthesizer.synthesize_text(text).unwrap_or_else(|e| {
        eprintln!("❌ Synthesis failed: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Synthesis complete ({}s)", audio.duration());
    
    // Save output
    println!("\n💾 Saving audio to {}...", output_path);
    audio.save_wav(output_path).unwrap_or_else(|e| {
        eprintln!("❌ Failed to save audio: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Audio saved!");
}

fn voice_conversion(model: &VoiceprintModel, input_path: &str, target_embed_path: &str, output_path: &str) {
    println!("\n🎵 Loading source audio: {}", input_path);
    
    let source_audio = AudioBuffer::load_wav(input_path).unwrap_or_else(|e| {
        eprintln!("❌ Failed to load audio: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Source audio loaded ({}s)", source_audio.duration());
    
    println!("\n📥 Loading target voice embedding: {}", target_embed_path);
    
    let embed_data = std::fs::read_to_string(target_embed_path).unwrap_or_else(|e| {
        eprintln!("❌ Failed to read embedding: {}", e);
        std::process::exit(1);
    });
    
    let target_embedding: VoiceEmbedding = serde_json::from_str(&embed_data).unwrap_or_else(|e| {
        eprintln!("❌ Failed to parse embedding: {}", e);
        std::process::exit(1);
    });
    
    // Create synthesizer for voice conversion
    let config = SynthesizerConfig::default();
    let synthesizer = VoiceSynthesizer::new(model.clone(), config);
    
    println!("\n🔄 Converting voice...");
    
    let converted_audio = synthesizer.voice_conversion(&source_audio, &target_embedding).unwrap_or_else(|e| {
        eprintln!("❌ Voice conversion failed: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Conversion complete ({}s)", converted_audio.duration());
    
    // Save output
    println!("\n💾 Saving audio to {}...", output_path);
    converted_audio.save_wav(output_path).unwrap_or_else(|e| {
        eprintln!("❌ Failed to save audio: {}", e);
        std::process::exit(1);
    });
    
    println!("✅ Converted audio saved!");
}

fn parse_arg(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].clone())
}
