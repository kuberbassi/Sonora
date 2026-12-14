#ifndef SONORA_CORE_H
#define SONORA_CORE_H

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SonoraHandle SonoraHandle;

const char* sonora_core_version(void);
SonoraHandle* sonora_core_init(const char* data_dir);
void sonora_core_free(SonoraHandle* handle);

char* sonora_core_snapshot_json(SonoraHandle* handle);
char* sonora_core_dispatch_json(
    SonoraHandle* handle,
    const char* action,
    const char* payload_json
);
void sonora_core_string_free(char* ptr);

#ifdef __cplusplus
}
#endif

#endif
