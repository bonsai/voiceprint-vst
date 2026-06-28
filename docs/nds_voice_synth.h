/**
 * NDS Voice Synthesizer - Reference Implementation
 * 
 * 対象ハードウェア: Nintendo DS / DS Lite / DSi
 * 開発ツールチェーン: devkitARM + libnds
 * 
 * このファイルは ADR-001 の Option A (ハイブリッド) の参考実装
 */

#ifndef NDS_VOICE_SYNTH_H
#define NDS_VOICE_SYNTH_H

#include <nds.h>
#include <maxmod9.h>
#include <stdint.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

// ============================================================================
// 定数定義
// ============================================================================

// サンプルレート (NDS の制約を考慮)
#define VOICE_SAMPLE_RATE       24000

// バッファサイズ (4MB RAM 制約)
#define VOICE_BUFFER_SIZE       1024
#define VOICE_MAX_VOICES        4

// フォルマント数 (処理能力と音質のトレードオフ)
#define VOICE_NUM_FORMANTS      4

// 固定小数点の精度 (16.16 形式)
#define FIX_SHIFT               16
#define FIX_ONE                 (1 << FIX_SHIFT)
#define FIX_TO_FLOAT(x)         ((x) / (float)FIX_ONE)
#define FLOAT_TO_FIX(x)         ((int32_t)((x) * FIX_ONE))

// ============================================================================
// 型定義
// ============================================================================

/**
 * 声紋パラメータ
 * 
 * PC で事前抽出したパラメータをカートリッジ ROM に格納
 * 合計 32 バイト (圧縮可能)
 */
typedef struct {
    uint8_t magic[4];           // "VPRM" マジックナンバー
    
    // フォルマント周波数 (Hz, 固定小数点 16.16)
    int32_t formant_freq[VOICE_NUM_FORMANTS];
    
    // フォルマント帯域幅 (Hz)
    int32_t formant_bw[VOICE_NUM_FORMANTS];
    
    // 基本周波数 (Hz, 男性: 100-150, 女性: 200-250)
    int32_t pitch_base;
    
    // 音色パラメータ (0-255)
    uint8_t brightness;         // 明るさ
    uint8_t roughness;          // 粗さ
    uint8_t nasal;              // 鼻音
    uint8_t reserved;           // 予備
    
    // チェックサム
    uint16_t checksum;
    
} VoiceParams;

/**
 * 音素データ
 * 
 * 簡易的な音素表現 (UTF-8 ではなくインデックス)
 */
typedef enum {
    PH_SIL = 0,     // 無音
    PH_A,           // あ
    PH_I,           // い
    PH_U,           // う
    PH_E,           // え
    PH_O,           // お
    PH_K,           // か行子音
    PH_S,           // さ行子音
    PH_T,           // た行子音
    PH_N,           // な行子音
    PH_H,           // は行子音
    PH_M,           // ま行子音
    PH_Y,           // や行子音
    PH_R,           // ら行子音
    PH_W,           // わ行子音
    PH_G,           // が行子音
    PH_Z,           // ざ行子音
    PH_D,           // だ行子音
    PH_B,           // ば行子音
    PH_P,           // ぱ行子音
    PH_COUNT
} PhonemeID;

/**
 * 音素ノート
 * 
 * 合成する音声のシーケンスデータ
 */
typedef struct {
    uint8_t phoneme_id;     // 音素 ID
    uint8_t duration;       // 長さ (1/60 秒単位)
    uint8_t pitch_offset;   // ピッチオフセット (半音単位, 符号付き)
    uint8_t energy;         // 音量 (0-255)
    
} PhonemeNote;

/**
 * 合成エンジンコンテキスト
 * 
 * 総計約 2KB (4MB RAM 内で動作)
 */
typedef struct {
    // 現在の声紋パラメータ
    VoiceParams voice;
    
    // フォルマントフィルタ状態
    int32_t formant_state[VOICE_NUM_FORMANTS][2];  // [formant][delay]
    
    // 励振信号生成器状態
    int32_t pitch_phase;          // 基本周波数フェーズ
    int32_t noise_state;          // ノイズ生成器状態
    
    // エンベロープ
    int32_t envelope_level;       // 現在レベル
    int32_t envelope_target;      // 目標レベル
    int32_t envelope_rate;        // 変化レート
    
    // 出力バッファ
    int16_t* output_buffer;
    int output_pos;
    int output_size;
    
    // 再生状態
    int is_playing;
    int current_note;
    int note_timer;
    
    // ワークメモリ (固定小数点演算用)
    int32_t work_buffer[256];
    
} VoiceSynthContext;

// ============================================================================
// API 宣言
// ============================================================================

/**
 * 合成エンジンの初期化
 * 
 * @param ctx コンテキストポインタ
 * @param output_buffer 出力バッファ (VOICE_BUFFER_SIZE 以上)
 * @return 0: 成功, -1: エラー
 */
int voice_synth_init(VoiceSynthContext* ctx, int16_t* output_buffer);

/**
 * 声紋パラメータの設定
 * 
 * @param ctx コンテキストポインタ
 * @param params 声紋パラメータ
 */
void voice_synth_set_voice(VoiceSynthContext* ctx, const VoiceParams* params);

/**
 * 音声合成の実行
 * 
 * @param ctx コンテキストポインタ
 * @param notes 音素ノート配列
 * @param note_count ノート数
 * @return 生成されたサンプル数
 */
int voice_synth_synthesize(VoiceSynthContext* ctx, 
                           const PhonemeNote* notes, 
                           int note_count);

/**
 * 音声合成 (1 音素のみ)
 * 
 * @param ctx コンテキストポインタ
 * @param phoneme 音素 ID
 * @param duration 長さ (サンプル数)
 * @param pitch 基本周波数 (Hz, 固定小数点)
 * @param output 出力バッファ
 * @param output_size 出力バッファサイズ
 */
void voice_synth_phoneme(VoiceSynthContext* ctx,
                         PhonemeID phoneme,
                         int duration,
                         int32_t pitch,
                         int16_t* output,
                         int output_size);

/**
 * ピッチシフト付き再生
 * 
 * @param ctx コンテキストポインタ
 * @param semitone 半音単位 (-12 to +12)
 */
void voice_synth_set_pitch_shift(VoiceSynthContext* ctx, int semitone);

/**
 * 話速設定
 * 
 * @param ctx コンテキストポインタ
 * @param speed 速度 (FIX_ONE = 等倍, 0-2*FIX_ONE)
 */
void voice_synth_set_speed(VoiceSynthContext* ctx, int32_t speed);

/**
 * 再生状態の取得
 * 
 * @param ctx コンテキストポインタ
 * @return 1: 再生中，0: 停止
 */
int voice_synth_is_playing(VoiceSynthContext* ctx);

/**
 * 再生の停止
 * 
 * @param ctx コンテキストポインタ
 */
void voice_synth_stop(VoiceSynthContext* ctx);

// ============================================================================
// ユーティリティ関数
// ============================================================================

/**
 * 声紋パラメータのチェックサム計算
 */
static inline uint16_t voice_params_checksum(const VoiceParams* params) {
    uint16_t sum = 0;
    const uint8_t* data = (const uint8_t*)params;
    
    // チェックサムフィールド自体は除く
    for (int i = 0; i < offsetof(VoiceParams, checksum); i++) {
        sum = (sum << 1) ^ data[i];
    }
    
    return sum;
}

/**
 * 声紋パラメータの検証
 */
static inline int voice_params_validate(const VoiceParams* params) {
    if (memcmp(params->magic, "VPRM", 4) != 0) {
        return 0;
    }
    if (params->checksum != voice_params_checksum(params)) {
        return 0;
    }
    return 1;
}

/**
 * 固定小数点乗算
 */
static inline int32_t fix_mul(int32_t a, int32_t b) {
    return (int32_t)(((int64_t)a * b) >> FIX_SHIFT);
}

/**
 * 固定小数点除算
 */
static inline int32_t fix_div(int32_t a, int32_t b) {
    if (b == 0) return FIX_ONE;
    return (int32_t)(((int64_t)a << FIX_SHIFT) / b);
}

/**
 * 固定小数点正弦波 (簡易 LUT)
 */
extern const int16_t voice_sine_table[256];

static inline int16_t fix_sin(int32_t phase) {
    int idx = (phase >> (FIX_SHIFT - 8)) & 0xFF;
    return voice_sine_table[idx];
}

#ifdef __cplusplus
}
#endif

#endif // NDS_VOICE_SYNTH_H

/*
 * 使用例:
 * 
 * // 初期化
 * VoiceSynthContext ctx;
 * int16_t buffer[VOICE_BUFFER_SIZE];
 * voice_synth_init(&ctx, buffer);
 * 
 * // 声紋読み込み (カートリッジ ROM から)
 * VoiceParams voice;
 * load_voice_from_rom("voice001.vpr", &voice);
 * voice_synth_set_voice(&ctx, &voice);
 * 
 * // 合成
 * PhonemeNote notes[] = {
 *     {PH_K, 10, 0, 200},
 *     {PH_I, 20, 0, 200},
 *     {PH_S, 10, 0, 200},
 *     {PH_I, 20, 0, 200},
 * };
 * voice_synth_synthesize(&ctx, notes, 4);
 * 
 * // 出力 (DMA または MM9 で再生)
 * mmPlayBuffer(buffer, ctx.output_pos);
 */
