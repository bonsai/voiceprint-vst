/**
 * Voiceprint Web Application
 * 
 * Main JavaScript application for the voice cloning synthesizer.
 */

import init, { 
    VoiceSynthWasm, 
    AudioProcessor, 
    FeatureExtractor,
    init_logging,
    get_version 
} from '../pkg/voiceprint_vst.js';

// ============================================================================
// State
// ============================================================================

let synth = null;
let synthesizedAudio = null;
let convertedAudio = null;
let audioContext = null;

// ============================================================================
// DOM Elements
// ============================================================================

const statusEl = document.getElementById('status');
const voiceFileInput = document.getElementById('voiceFile');
const presetGrid = document.getElementById('presetGrid');
const textInput = document.getElementById('textInput');
const synthesizeBtn = document.getElementById('synthesizeBtn');
const playBtn = document.getElementById('playBtn');
const downloadBtn = document.getElementById('downloadBtn');
const audioPlayer = document.getElementById('audioPlayer');
const sourceAudioInput = document.getElementById('sourceAudio');
const convertBtn = document.getElementById('convertBtn');
const convertedPlayer = document.getElementById('convertedPlayer');
const waveformCanvas = document.getElementById('waveformCanvas');

// ============================================================================
// Initialization
// ============================================================================

async function initApp() {
    showStatus('Loading voiceprint library...', 'info');
    
    try {
        // Initialize WASM module
        await init();
        init_logging();
        
        // Create synthesizer
        synth = new VoiceSynthWasm();
        
        showStatus(`Voiceprint v${get_version()} ready!`, 'success');
        console.log('Voiceprint initialized, sample rate:', synth.sample_rate);
        
        // Set up event listeners
        setupEventListeners();
        
    } catch (error) {
        showStatus(`Failed to initialize: ${error.message}`, 'error');
        console.error('Initialization error:', error);
    }
}

// ============================================================================
// Event Listeners
// ============================================================================

function setupEventListeners() {
    // Voice file upload
    voiceFileInput.addEventListener('change', handleVoiceFileUpload);
    
    // Preset selection
    presetGrid.addEventListener('click', handlePresetClick);
    
    // Synthesize
    synthesizeBtn.addEventListener('click', handleSynthesize);
    
    // Playback controls
    playBtn.addEventListener('click', handlePlay);
    downloadBtn.addEventListener('click', handleDownload);
    
    // Voice conversion
    sourceAudioInput.addEventListener('change', handleSourceAudioUpload);
    convertBtn.addEventListener('click', handleConvertVoice);
    
    // Audio player events
    audioPlayer.addEventListener('play', () => {
        if (synthesizedAudio) {
            drawWaveform(synthesizedAudio);
        }
    });
}

// ============================================================================
// Voice Loading
// ============================================================================

async function handleVoiceFileUpload(event) {
    const file = event.target.files[0];
    if (!file) return;
    
    showStatus(`Loading voice from ${file.name}...`, 'info');
    
    try {
        // Decode audio file
        const arrayBuffer = await file.arrayBuffer();
        if (!audioContext) {
            audioContext = new AudioContext();
        }
        
        const audioBuffer = await audioContext.decodeAudioData(arrayBuffer.slice(0));
        const samples = audioBuffer.getChannelData(0);
        
        // Convert to Float32Array for WASM
        const float32Array = new Float32Array(samples);
        
        // Load voice into synthesizer
        synth.load_voice_from_audio(float32Array, audioBuffer.sampleRate);
        
        showStatus(`Voice loaded: ${file.name}`, 'success');
        
        // Draw waveform
        drawWaveform(float32Array);
        
    } catch (error) {
        showStatus(`Failed to load voice: ${error.message}`, 'error');
        console.error('Voice load error:', error);
    }
}

function handlePresetClick(event) {
    const presetItem = event.target.closest('.preset-item');
    if (!presetItem) return;
    
    // Update selection
    document.querySelectorAll('.preset-item').forEach(el => el.classList.remove('selected'));
    presetItem.classList.add('selected');
    
    const preset = presetItem.dataset.preset;
    loadPresetVoice(preset);
}

function loadPresetVoice(preset) {
    // Generate preset embeddings (simplified - in production, load from files)
    const presets = {
        default: { name: 'Default Voice' },
        female1: { name: 'Female Voice 1' },
        male1: { name: 'Male Voice 1' },
        anime: { name: 'Anime Style' },
    };
    
    const voice = presets[preset];
    if (voice) {
        showStatus(`Preset loaded: ${voice.name}`, 'success');
    }
}

// ============================================================================
// Synthesis
// ============================================================================

async function handleSynthesize() {
    const text = textInput.value.trim();
    if (!text) {
        showStatus('Please enter text to synthesize', 'error');
        return;
    }
    
    showStatus('Synthesizing...', 'info');
    synthesizeBtn.disabled = true;
    
    try {
        // Run synthesis
        const float32Array = synth.synthesize(text);
        
        // Convert to AudioBuffer for playback
        synthesizedAudio = float32Array;
        
        // Create blob URL for playback
        const blob = float32ToWavBlob(float32Array, synth.sample_rate);
        const url = URL.createObjectURL(blob);
        
        audioPlayer.src = url;
        audioPlayer.classList.remove('hidden');
        
        playBtn.disabled = false;
        downloadBtn.disabled = false;
        
        showStatus('Synthesis complete!', 'success');
        
        // Draw waveform
        drawWaveform(float32Array);
        
    } catch (error) {
        showStatus(`Synthesis failed: ${error.message}`, 'error');
        console.error('Synthesis error:', error);
    } finally {
        synthesizeBtn.disabled = false;
    }
}

function handlePlay() {
    if (audioPlayer.src) {
        audioPlayer.play();
    }
}

function handleDownload() {
    if (!synthesizedAudio) return;
    
    const blob = float32ToWavBlob(synthesizedAudio, synth.sample_rate);
    const url = URL.createObjectURL(blob);
    
    const a = document.createElement('a');
    a.href = url;
    a.download = `voiceprint_${Date.now()}.wav`;
    a.click();
    
    URL.revokeObjectURL(url);
}

// ============================================================================
// Voice Conversion
// ============================================================================

async function handleSourceAudioUpload(event) {
    const file = event.target.files[0];
    if (!file) return;
    
    showStatus(`Loaded source audio: ${file.name}`, 'success');
}

async function handleConvertVoice() {
    const file = sourceAudioInput.files[0];
    if (!file) {
        showStatus('Please upload source audio', 'error');
        return;
    }
    
    showStatus('Converting voice...', 'info');
    convertBtn.disabled = true;
    
    try {
        // Decode audio file
        const arrayBuffer = await file.arrayBuffer();
        if (!audioContext) {
            audioContext = new AudioContext();
        }
        
        const audioBuffer = await audioContext.decodeAudioData(arrayBuffer.slice(0));
        const samples = audioBuffer.getChannelData(0);
        const float32Array = new Float32Array(samples);
        
        // Convert voice
        const converted = synth.convert_voice(float32Array, audioBuffer.sampleRate);
        convertedAudio = converted;
        
        // Create blob for playback
        const blob = float32ToWavBlob(converted, synth.sample_rate);
        const url = URL.createObjectURL(blob);
        
        convertedPlayer.src = url;
        convertedPlayer.classList.remove('hidden');
        
        showStatus('Voice conversion complete!', 'success');
        
    } catch (error) {
        showStatus(`Conversion failed: ${error.message}`, 'error');
        console.error('Conversion error:', error);
    } finally {
        convertBtn.disabled = false;
    }
}

// ============================================================================
// Visualization
// ============================================================================

function drawWaveform(audioData) {
    const canvas = waveformCanvas;
    const ctx = canvas.getContext('2d');
    
    // Set canvas size
    const rect = canvas.getBoundingClientRect();
    canvas.width = rect.width * window.devicePixelRatio;
    canvas.height = rect.height * window.devicePixelRatio;
    ctx.scale(window.devicePixelRatio, window.devicePixelRatio);
    
    const width = rect.width;
    const height = rect.height;
    
    // Clear canvas
    ctx.fillStyle = 'rgba(0, 0, 0, 0.3)';
    ctx.fillRect(0, 0, width, height);
    
    // Draw waveform
    ctx.fillStyle = '#00d9ff';
    
    const samples = audioData instanceof Float32Array ? audioData : audioData;
    const step = Math.ceil(samples.length / width);
    const amp = height / 2;
    
    for (let i = 0; i < width; i++) {
        let min = 1.0;
        let max = -1.0;
        
        for (let j = 0; j < step; j++) {
            const datum = samples[(i * step) + j];
            if (datum < min) min = datum;
            if (datum > max) max = datum;
        }
        
        const x = i;
        const y1 = (1 + min) * amp;
        const y2 = (1 + max) * amp;
        
        ctx.fillRect(x, y1, 1, y2 - y1);
    }
}

// ============================================================================
// Utilities
// ============================================================================

function showStatus(message, type) {
    statusEl.textContent = message;
    statusEl.className = `status ${type}`;
    statusEl.classList.remove('hidden');
    
    if (type !== 'error') {
        setTimeout(() => {
            statusEl.classList.add('hidden');
        }, 5000);
    }
}

/**
 * Convert Float32Array to WAV blob
 */
function float32ToWavBlob(float32Array, sampleRate) {
    const numChannels = 1;
    const bytesPerSample = 2;
    const blockAlign = numChannels * bytesPerSample;
    const byteRate = sampleRate * blockAlign;
    const dataSize = float32Array.length * bytesPerSample;
    const bufferSize = 44 + dataSize;
    
    const buffer = new ArrayBuffer(bufferSize);
    const view = new DataView(buffer);
    
    // Write WAV header
    writeString(view, 0, 'RIFF');
    view.setUint32(4, bufferSize - 8, true);
    writeString(view, 8, 'WAVE');
    writeString(view, 12, 'fmt ');
    view.setUint32(16, 16, true);
    view.setUint16(20, 1, true);
    view.setUint16(22, numChannels, true);
    view.setUint32(24, sampleRate, true);
    view.setUint32(28, byteRate, true);
    view.setUint16(32, blockAlign, true);
    view.setUint16(34, 16, true);
    writeString(view, 36, 'data');
    view.setUint32(40, dataSize, true);
    
    // Write audio data (convert float32 to int16)
    let offset = 44;
    for (let i = 0; i < float32Array.length; i++) {
        const s = Math.max(-1, Math.min(1, float32Array[i]));
        const int16 = s < 0 ? s * 0x8000 : s * 0x7FFF;
        view.setInt16(offset, int16, true);
        offset += 2;
    }
    
    return new Blob([buffer], { type: 'audio/wav' });
}

function writeString(view, offset, string) {
    for (let i = 0; i < string.length; i++) {
        view.setUint8(offset + i, string.charCodeAt(i));
    }
}

// ============================================================================
// Start Application
// ============================================================================

initApp();
