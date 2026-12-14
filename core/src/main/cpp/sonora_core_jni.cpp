// Thin JNI bridge routing Android JVM calls into libsonora_core.so C-ABI entry points.

#include <android/log.h>
#include <dlfcn.h>
#include <jni.h>

#include <cstdint>
#include <mutex>
#include <string>

#define TAG "SonoraRustCoreJni"
#define LOGW(...) __android_log_print(ANDROID_LOG_WARN, TAG, __VA_ARGS__)

namespace {

using FnVersion = const char* (*)();
using FnInit = void* (*)(const char* data_dir);
using FnFree = void (*)(void* handle);
using FnSnapshot = char* (*)(void* handle);
using FnDispatch = char* (*)(void* handle, const char* action, const char* payload_json);
using FnStringFree = void (*)(char* ptr);

struct CoreSymbols {
    void* lib = nullptr;
    FnVersion version = nullptr;
    FnInit init = nullptr;
    FnFree free_handle = nullptr;
    FnSnapshot snapshot_json = nullptr;
    FnDispatch dispatch_json = nullptr;
    FnStringFree string_free = nullptr;
    bool loaded = false;
};

CoreSymbols& load_symbols() {
    static CoreSymbols syms;
    static std::once_flag once;
    std::call_once(once, []() {
        syms.lib = dlopen("libsonora_core.so", RTLD_NOLOAD | RTLD_NOW);
        if (!syms.lib) {
            syms.lib = dlopen("libsonora_core.so", RTLD_NOW);
        }
        if (!syms.lib) {
            LOGW("dlopen(libsonora_core.so) unavailable: %s", dlerror());
            return;
        }
        syms.version = reinterpret_cast<FnVersion>(dlsym(syms.lib, "sonora_core_version"));
        syms.init = reinterpret_cast<FnInit>(dlsym(syms.lib, "sonora_core_init"));
        syms.free_handle = reinterpret_cast<FnFree>(dlsym(syms.lib, "sonora_core_free"));
        syms.snapshot_json =
            reinterpret_cast<FnSnapshot>(dlsym(syms.lib, "sonora_core_snapshot_json"));
        syms.dispatch_json =
            reinterpret_cast<FnDispatch>(dlsym(syms.lib, "sonora_core_dispatch_json"));
        syms.string_free =
            reinterpret_cast<FnStringFree>(dlsym(syms.lib, "sonora_core_string_free"));
        syms.loaded = syms.version && syms.init && syms.free_handle && syms.snapshot_json &&
                      syms.dispatch_json && syms.string_free;
        if (!syms.loaded) {
            LOGW("libsonora_core.so loaded, but expected C-ABI symbols are missing");
        }
    });
    return syms;
}

jstring consume_owned_json(JNIEnv* env, CoreSymbols& syms, char* owned) {
    if (!owned) {
        return nullptr;
    }
    jstring out = env->NewStringUTF(owned);
    syms.string_free(owned);
    return out;
}

}  // namespace

extern "C" {

JNIEXPORT jboolean JNICALL
Java_com_sonora_core_RustCore_nativeIsLoaded(JNIEnv*, jclass) {
    return load_symbols().loaded ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_com_sonora_core_RustCore_nativeVersion(JNIEnv* env, jclass) {
    CoreSymbols& syms = load_symbols();
    if (!syms.loaded) {
        return nullptr;
    }
    const char* v = syms.version();
    return v ? env->NewStringUTF(v) : nullptr;
}

JNIEXPORT jlong JNICALL
Java_com_sonora_core_RustCore_nativeInit(JNIEnv* env, jclass, jstring dataDir) {
    CoreSymbols& syms = load_symbols();
    if (!syms.loaded || !dataDir) {
        return 0;
    }
    const char* dir_utf = env->GetStringUTFChars(dataDir, nullptr);
    if (!dir_utf) {
        return 0;
    }
    void* handle = syms.init(dir_utf);
    env->ReleaseStringUTFChars(dataDir, dir_utf);
    return reinterpret_cast<jlong>(handle);
}

JNIEXPORT void JNICALL
Java_com_sonora_core_RustCore_nativeFree(JNIEnv*, jclass, jlong handle) {
    CoreSymbols& syms = load_symbols();
    if (syms.loaded && handle != 0) {
        syms.free_handle(reinterpret_cast<void*>(handle));
    }
}

JNIEXPORT jstring JNICALL
Java_com_sonora_core_RustCore_nativeSnapshotJson(JNIEnv* env, jclass, jlong handle) {
    CoreSymbols& syms = load_symbols();
    if (!syms.loaded || handle == 0) {
        return nullptr;
    }
    char* raw = syms.snapshot_json(reinterpret_cast<void*>(handle));
    return consume_owned_json(env, syms, raw);
}

JNIEXPORT jstring JNICALL
Java_com_sonora_core_RustCore_nativeDispatchJson(
    JNIEnv* env,
    jclass,
    jlong handle,
    jstring action,
    jstring payloadJson
) {
    CoreSymbols& syms = load_symbols();
    if (!syms.loaded || handle == 0 || !action) {
        return nullptr;
    }
    const char* act_utf = env->GetStringUTFChars(action, nullptr);
    if (!act_utf) {
        return nullptr;
    }
    const char* pay_utf = payloadJson ? env->GetStringUTFChars(payloadJson, nullptr) : nullptr;
    char* raw = syms.dispatch_json(
        reinterpret_cast<void*>(handle),
        act_utf,
        pay_utf ? pay_utf : "{}"
    );
    if (pay_utf) {
        env->ReleaseStringUTFChars(payloadJson, pay_utf);
    }
    env->ReleaseStringUTFChars(action, act_utf);
    return consume_owned_json(env, syms, raw);
}

}  // extern "C"
