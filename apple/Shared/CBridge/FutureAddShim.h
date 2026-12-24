#ifndef FUTUREADD_AU_SHIM_H
#define FUTUREADD_AU_SHIM_H

#include <stdbool.h>
#include <stdint.h>

// Mirror of truce-shim-types 6.3.0 (au_shim_types.h).
// Shared by the macOS, iPadOS, and iOS Swift shells (Standalone + AUv3 .appex).

#define TRUCE_SYSEX_POOL_PREALLOC (128 * 1024)
#define TRUCE_AU_ABI_MAGIC_MASK 0xFFFFFF00u
#define TRUCE_AU_ABI_MAGIC 0x54417500u
#define TRUCE_AU_ABI_VERSION 0x54417505u

typedef struct {
    uint8_t component_type[4];
    uint8_t component_subtype[4];
    uint8_t component_manufacturer[4];
    const char *name;
    const char *vendor;
    uint32_t version;
    uint32_t num_inputs;
    uint32_t num_outputs;
    uint32_t bypass_param_id;
    int32_t has_midi_output;
    int32_t accepts_midi_in;
    uint32_t midi_input_ports;
    uint32_t midi_output_ports;
    int32_t midi2_input;
    int32_t midi2_output;
    const int16_t *layout_in_channels;
    const int16_t *layout_out_channels;
    uint32_t num_layouts;
    uint32_t sidechain_in_channels;
} AuPluginDescriptor;

typedef struct {
    uint32_t id;
    const char *name;
    double min;
    double max;
    double default_value;
    uint32_t step_count;
    const char *unit;
    const char *group;
    uint8_t midi_status;
    uint8_t midi_data1;
    int16_t midi_channel;
} AuParamDescriptor;

typedef struct {
    uint32_t sample_offset;
    uint8_t status;
    uint8_t data1;
    uint8_t data2;
    uint8_t port;
} AuMidiEvent;

typedef struct {
    uint32_t sample_offset;
    uint32_t words[4];
} AuMidi2Event;

typedef struct {
    uint32_t sample_offset;
    uint8_t cable;
    uint8_t word_count;
    uint8_t _reserved[2];
    uint32_t words[4];
} AuUmpEvent;

typedef struct {
    uint32_t sample_offset;
    uint32_t param_id;
    float value;
} AuParamEvent;

typedef struct {
    int32_t valid;
    int32_t playing;
    int32_t recording;
    int32_t loop_active;
    int32_t time_sig_num;
    int32_t time_sig_den;
    double tempo;
    double position_samples;
    double position_beats;
    double bar_start_beats;
    double loop_start_beats;
    double loop_end_beats;
} AuTransportSnapshot;

typedef struct {
    uint32_t abi_version;
    void *(*create)(void);
    void (*destroy)(void *ctx);
    void (*reset)(void *ctx, double sample_rate, uint32_t max_frames);
    void (*process)(void *ctx,
                    const float * const *inputs, float * const *outputs,
                    uint32_t num_input_channels, uint32_t num_output_channels,
                    uint32_t num_frames,
                    const AuMidiEvent *events, uint32_t num_events,
                    const AuMidi2Event *events2, uint32_t num_events2,
                    const AuParamEvent *param_events, uint32_t num_param_events,
                    const AuTransportSnapshot *transport);
    uint32_t (*param_count)(void *ctx);
    double (*param_get_value)(void *ctx, uint32_t id);
    void (*param_set_value)(void *ctx, uint32_t id, double value);
    uint32_t (*param_format_value)(void *ctx, uint32_t id, double value,
                                    char *out, uint32_t out_len);
    void (*state_save)(void *ctx, uint8_t **out_data, uint32_t *out_len);
    void (*state_load)(void *ctx, const uint8_t *data, uint32_t len);
    void (*state_free)(uint8_t *data, uint32_t len);
    uint32_t (*output_event_count)(void *ctx);
    void (*output_event_at)(void *ctx, uint32_t index, AuMidiEvent *out);
    uint32_t (*output_sysex_count)(void *ctx);
    void (*output_sysex_at)(void *ctx, uint32_t index,
                            uint32_t *out_delta_frames,
                            const uint8_t **out_bytes,
                            uint32_t *out_len);
    int32_t (*gui_has_editor)(void *ctx);
    void (*gui_get_size)(void *ctx, uint32_t *w, uint32_t *h);
    void (*gui_open)(void *ctx, void *parent);
    void (*gui_close)(void *ctx);
    int32_t (*gui_can_resize)(void *ctx);
    void (*gui_set_size)(void *ctx, uint32_t w, uint32_t h);
    uint32_t (*factory_preset_count)(void *ctx);
    const char *(*factory_preset_name)(void *ctx, uint32_t index);
    int32_t (*factory_preset_load)(void *ctx, uint32_t index);
    void (*push_sysex_input)(void *ctx, uint32_t sample_offset,
                             const uint8_t *bytes, uint32_t len);
    uint32_t (*output_ump_count)(void *ctx, uint32_t protocol);
    void (*output_ump_at)(void *ctx, uint32_t protocol, uint32_t index, AuUmpEvent *out);
    uint32_t (*legacy_state_key_count)(void *ctx);
    const char *(*legacy_state_key_at)(void *ctx, uint32_t index);
    int32_t (*state_load_foreign)(void *ctx, const char *key,
                                  const uint8_t *data, uint32_t len);
    uint32_t (*latency_samples)(void *ctx);
    uint32_t (*tail_samples)(void *ctx);
    void (*set_render_mode)(void *ctx, uint32_t mode);
    int32_t (*param_parse_value)(void *ctx, uint32_t id, const char *text,
                                 double *out_plain);
} AuCallbacks;

extern const AuPluginDescriptor *g_descriptor;
extern const AuCallbacks *g_callbacks;
extern const AuParamDescriptor *g_param_descriptors;
extern uint32_t g_num_params;

extern void truce_au_init(void);
extern void futureadd_set_muted(bool muted);
extern bool futureadd_is_muted(void);
extern void futureadd_show_grip(bool show);
extern void futureadd_set_top_inset(float points);
extern uint32_t futureadd_preset_count(void);
extern const char *futureadd_preset_name(uint32_t index);
extern bool futureadd_preset_value(uint32_t index, uint32_t k, uint32_t *id, double *value);

#endif // FUTUREADD_AU_SHIM_H
