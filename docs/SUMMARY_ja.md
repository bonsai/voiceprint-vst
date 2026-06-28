# 声紋 ML 実装 - プラットフォーム別まとめ

## 概要

VST オーダシティ向けに開発した声紋 ML システムを、様々なプラットフォームで動作させるための検討と実装。

## 対応プラットフォーム

| プラットフォーム | 状態 | 用途 | 実装言語 |
|----------------|------|------|----------|
| **PC (VST)** | ✅ 完成 | 本格的な音声処理・DAW 統合 | Rust |
| **Web/スマホ (WASM)** | ✅ 完成 | ブラウザで手軽に利用 | Rust + JS |
| **NDS** | 📝 設計のみ | 教育・レトロゲーム | C++ |

## クイックスタート

### PC (VST オーダシティ) で使う

```bash
# ビルド
cargo build --release

# 声紋抽出
cargo run --bin voiceprint_infer -- \
    --model model.bin \
    --input voice.wav \
    --output-embed voice.json

# 音声合成
cargo run --bin voiceprint_infer -- \
    --model model.bin \
    --embed voice.json \
    --text "こんにちは" \
    --output output.wav
```

### スマホ (ブラウザ) で使う

```bash
# WASM ビルド
./build_wasm.sh   # Linux/macOS
.\build_wasm.ps1  # Windows

# Web サーバー起動
cd web
python -m http.server 8080

# ブラウザで http://localhost:8080 を開く
```

### NDS (実験的)

[docs/ADR-001-NDS-voice-ml.md](./docs/ADR-001-NDS-voice-ml.md) を参照。

## 技術的要点

### WASM 版のアーキテクチャ

```
┌─────────────────────────────────────────────────────┐
│                    Web Browser                       │
│  ┌───────────────────────────────────────────────┐  │
│  │  React/Svelte (UI)                            │  │
│  └───────────────────────────────────────────────┘  │
│                        ↓                              │
│  ┌───────────────────────────────────────────────┐  │
│  │  Web Audio API + AudioWorklet                 │  │
│  └───────────────────────────────────────────────┘  │
│                        ↓                              │
│  ┌───────────────────────────────────────────────┐  │
│  │  voiceprint-vst (Rust → WASM)                 │  │
│  │  - 声紋抽出 (features.rs)                      │  │
│  │  - 合成エンジン (synthesizer.rs)               │  │
│  └───────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────┘
```

### 性能比較

| 指標 | PC (VST) | WASM (スマホ) | NDS |
|------|----------|---------------|-----|
| 推論時間 | <1 秒 | 2-5 秒 | 不可 |
| 音質 | 48kHz/32-bit | 48kHz/16-bit | 24kHz/16-bit |
| メモリ | 無制限 | ~500MB | 4MB |
| 声紋精度 | 95%+ | 90%+ | 60-70% |

## ファイル構成

```
voiceprint-vst/
├── src/
│   ├── lib.rs              # コアライブラリ
│   ├── audio.rs            # 音声入出力
│   ├── features.rs         # 特徴抽出 (MFCC)
│   ├── model.rs            # 声紋モデル
│   ├── synthesizer.rs      # 音声合成
│   ├── vst_plugin.rs       # VST 統合 (PC)
│   └── wasm.rs             # WASM バインディング
├── web/
│   ├── index.html          # Web UI
│   └── app.js              # Web ロジック
├── docs/
│   ├── ADR-001-NDS-voice-ml.md
│   ├── ADR-002-smartphone-wasm.md
│   └── 002-platform-comparison.md
├── Cargo.toml
└── README.md
```

## 主要機能

### 1. 声紋抽出

音声から話者の特徴をベクトル化 (256 次元)。

```rust
let audio = AudioBuffer::load_wav("voice.wav")?;
let embedding = model.extract_embedding(&audio)?;
// embedding.vector: Vec<f32> (256 次元)
```

### 2. 音声合成

テキストから対象の話者音声で合成。

```rust
synthesizer.set_voice(embedding);
let audio = synthesizer.synthesize_text("こんにちは")?;
audio.save_wav("output.wav");
```

### 3. 声紋変換

既存音声を別話者に変換。

```rust
let converted = synthesizer.voice_conversion(&source_audio, &target_embedding)?;
```

## 制限事項

### WASM (スマホ)

- ブラウザのバックグラウンド動作制限
- iOS: オーディオ再生にユーザー操作が必要
- レイテンシ 10-50ms (PC より大きい)

### NDS

- 完全な ML 推論は不可能 (性能不足)
- ハイブリッドアプローチ (PC で事前抽出) のみ可能
- 音質・精度ともに制限あり

## 今後の拡張

1. **日本語 G2P**: テキスト→音素変換の精度向上
2. **神経ボコーダ**: HiFi-GAN 等で音質向上
3. **歌唱合成**: 音程・タイミング制御
4. **リアルタイム処理**: ストリーミング推論

## 関連リソース

- [README.md](./README.md) - 総合ドキュメント
- [docs/ADR-002-smartphone-wasm.md](./docs/ADR-002-smartphone-wasm.md) - スマホ WASM 設計
- [docs/002-platform-comparison.md](./docs/002-platform-comparison.md) - プラットフォーム比較

## ライセンス

MIT License
