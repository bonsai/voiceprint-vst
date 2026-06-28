# Build script for WASM target (Windows PowerShell)
# 
# Usage: .\build_wasm.ps1

Write-Host "🔨 Building Voiceprint for WASM..." -ForegroundColor Cyan

# Check if wasm-pack is installed
if (-not (Get-Command wasm-pack -ErrorAction SilentlyContinue)) {
    Write-Host "⚠️  wasm-pack not found. Installing..." -ForegroundColor Yellow
    cargo install wasm-pack
}

# Build WASM module
Write-Host "📦 Building WASM package..." -ForegroundColor Cyan
wasm-pack build --target web --out-dir pkg

Write-Host ""
Write-Host "✅ WASM build complete!" -ForegroundColor Green
Write-Host ""
Write-Host "📁 Output files:" -ForegroundColor Yellow
Write-Host "   pkg/voiceprint_vst.js"
Write-Host "   pkg/voiceprint_vst_bg.wasm"
Write-Host "   pkg/voiceprint_vst.d.ts"
Write-Host ""
Write-Host "🌐 To run the web app:" -ForegroundColor Yellow
Write-Host "   cd web"
Write-Host "   python -m http.server 8080"
Write-Host ""
Write-Host "   Then open http://localhost:8080 in your browser"
