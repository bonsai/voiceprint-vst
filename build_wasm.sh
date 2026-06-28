#!/bin/bash
# Build script for WASM target
# 
# Usage: ./build_wasm.sh

set -e

echo "🔨 Building Voiceprint for WASM..."

# Check if wasm-pack is installed
if ! command -v wasm-pack &> /dev/null; then
    echo "⚠️  wasm-pack not found. Installing..."
    cargo install wasm-pack
fi

# Build WASM module
echo "📦 Building WASM package..."
wasm-pack build --target web --out-dir pkg

echo ""
echo "✅ WASM build complete!"
echo ""
echo "📁 Output files:"
echo "   pkg/voiceprint_vst.js"
echo "   pkg/voiceprint_vst_bg.wasm"
echo "   pkg/voiceprint_vst.d.ts"
echo ""
echo "🌐 To run the web app:"
echo "   cd web"
echo "   python -m http.server 8080"
echo ""
echo "   Then open http://localhost:8080 in your browser"
