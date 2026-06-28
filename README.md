# Voiceprint VST

🎤 **Voice Print ML for VST Overtone and Web** - A Rust library for voice cloning and synthesis using machine learning.

## Features

- **Voice Embedding Extraction**: Extract speaker embeddings from audio samples
- **Voice Cloning**: Synthesize speech using a target voice
- **Voice Conversion**: Convert source audio to a target voice
- **VST Plugin**: Integrate with VST hosts (like VST Overtone)
- **WebAssembly**: Run in web browsers on PC and smartphone

## Project Structure

```
voiceprint-vst/
├── src/
│   ├── lib.rs           # Main library entry point
│   ├── audio.rs         # Audio buffer and processing utilities
│   ├── features.rs      # MFCC, spectrogram, F0 extraction
│   ├── model.rs         # Voiceprint neural network model
│   ├── synthesizer.rs   # Voice synthesis engine
│   ├── vst_plugin.rs    # VST plugin integration (desktop)
│   ├── wasm.rs          # WASM bindings (web)
│   └── bin/
│       ├── train.rs     # Training binary
│       └── infer.rs     # Inference binary
├── web/
│   ├── index.html       # Web application UI
│   └── app.js           # Web application logic
├── docs/
│   ├── ADR-001-NDS-voice-ml.md    # NDS implementation ADR
│   ├── ADR-002-smartphone-wasm.md # Smartphone WASM ADR
│   └── 002-platform-comparison.md # Platform comparison
├── Cargo.toml
└── README.md
```

## Installation

### Prerequisites

- Rust 1.70+ (install from https://rustup.rs/)
- For VST: LibTorch (PyTorch C++ API)
- For WASM: wasm-pack

### Build for Desktop (VST)

```bash
cd voiceprint-vst

# Build the project
cargo build --release

# Run inference
cargo run --bin voiceprint_infer -- --model model.bin --input voice.wav --output-embed voice.json
```

### Build for Web (WASM)

```bash
# Install wasm-pack
cargo install wasm-pack

# Build WASM module
wasm-pack build --target web --out-dir pkg

# Serve web application
# Option 1: Using Python
cd web
python -m http.server 8080

# Option 2: Using basic-http-server
cargo install basic-http-server
basic-http-server web
```

### Build for NDS (Experimental)

See [docs/ADR-001-NDS-voice-ml.md](./docs/ADR-001-NDS-voice-ml.md) for NDS implementation details.

## Usage

### Desktop (VST/VST Overtone)

#### 1. Train a Voice Model

Prepare your training data in the following structure:

```
data/voices/
├── speaker1/
│   ├── sample1.wav
│   └── sample2.wav
└── speaker2/
    ├── sample1.wav
    └── sample2.wav
```

Run training:

```bash
cargo run --bin voiceprint_train -- \
    --data data/voices \
    --output models/voiceprint.bin \
    --epochs 20
```

### 2. Extract Voice Embedding

Extract a voice embedding from an audio sample:

```bash
cargo run --bin voiceprint_infer -- \
    --model models/voiceprint.bin \
    --input samples/reference.wav \
    --output-embed voices/speaker1.json
```

### 3. Synthesize Speech

Generate speech using a target voice:

```bash
cargo run --bin voiceprint_infer -- \
    --model models/voiceprint.bin \
    --embed voices/speaker1.json \
    --text "Hello, this is synthesized speech" \
    --output output/synthesis.wav
```

### 4. Voice Conversion

Convert source audio to a target voice:

```bash
cargo run --bin voiceprint_infer -- \
    --model models/voiceprint.bin \
    --input samples/source.wav \
    --target-embed voices/target.json \
    --output output/converted.wav
```

## VST Plugin Usage

To use as a VST plugin in VST Overtone or other DAWs:

```bash
# Build as VST plugin
cargo build --release --features vst

# Copy to VST plugins folder
# Windows: C:\Program Files\VstPlugins\
# macOS: /Library/Audio/Plug-Ins/VST/
# Linux: ~/.vst/
```

### VST Parameters

| Parameter | Description | Range |
|-----------|-------------|-------|
| Pitch | Pitch shift | -12 to +12 semitones |
| Speed | Playback speed | 0.25x to 2x |
| Energy | Voice energy/volume | 0 to 1 |
| Voice | Voice preset select | 0-127 |

### Smartphone / Web (WASM)

Open the web application in your browser:

1. **Build and serve the web app:**
   ```bash
   wasm-pack build --target web --out-dir pkg
   python -m http.server 8080 -d web
   ```

2. **Open in browser:**
   - Navigate to `http://localhost:8080`
   - Works on both PC and smartphone browsers

3. **Use the app:**
   - Upload a voice sample (WAV, MP3)
   - Or select a preset voice
   - Enter text and click "Synthesize"
   - Play or download the result

**Supported browsers:**
- Chrome/Edge (Android, PC)
- Safari (iOS 14+)
- Firefox (Android, PC)

**Note for iOS:** Due to iOS restrictions, audio playback requires user interaction (tap).

## API Example (Rust)

```rust
use voiceprint_vst::*;

// Load model
let model = VoiceprintModel::load("models/voiceprint.bin")?;

// Load reference audio
let audio = AudioBuffer::load_wav("reference.wav")?;

// Extract voice embedding
let embedding = model.extract_embedding(&audio)?;

// Create synthesizer
let config = SynthesizerConfig::default();
let mut synthesizer = VoiceSynthesizer::new(model, config);
synthesizer.set_voice(embedding);

// Synthesize speech
let output = synthesizer.synthesize_text("Hello world!")?;
output.save_wav("output.wav")?;
```

## Platform Comparison

| Platform | Use Case | Performance | Development |
|----------|----------|-------------|-------------|
| **PC (VST)** | Professional audio, DAW integration | ⭐⭐⭐⭐⭐ | Rust + vst crate |
| **Web (WASM)** | Smartphone, quick sharing | ⭐⭐⭐⭐ | Rust + web frontend |
| **NDS** | Educational, retro gaming | ⭐⭐ | C++ + libnds |

See [docs/002-platform-comparison.md](./docs/002-platform-comparison.md) for detailed comparison.

## Technical Details

### Feature Extraction

- **MFCC**: 13 cepstral coefficients
- **Spectrogram**: 80 mel-frequency bins
- **F0**: Fundamental frequency via autocorrelation
- **Frame size**: 25ms with 10ms hop

### Model Architecture

- **Encoder**: MFCC → Hidden (512) → Embedding (256)
- **Decoder**: Embedding + Content → Mel Spectrogram
- **Vocoder**: Griffin-Lim algorithm

### Audio Specifications

- Sample rate: 22050 Hz (configurable)
- Format: 32-bit float WAV
- Channels: Mono (for synthesis)

## Roadmap

- [x] WASM bindings for web/smartphone
- [ ] Integrate real neural vocoder (WaveGlow/HiFi-GAN)
- [ ] Add Japanese G2P (grapheme-to-phoneme)
- [ ] Singing synthesis support
- [ ] Real-time streaming inference
- [ ] GPU acceleration via tch-rs
- [ ] Pre-trained model weights
- [ ] NDS prototype implementation

## License

MIT License

## Contributing

Contributions welcome! Please open an issue or submit a PR.

## Acknowledgments

- Inspired by SV2TTS, Tacotron, and WaveNet
- Built with the Rust audio ecosystem
