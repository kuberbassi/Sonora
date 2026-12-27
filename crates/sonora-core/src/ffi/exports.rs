use super::*;

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_version() -> *const c_char {
    CORE_VERSION.as_ptr() as *const c_char
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_init(data_dir: *const c_char) -> *mut SonoraHandle {
    let Ok(dir_str) = (unsafe { read_c_str(data_dir) }) else {
        return std::ptr::null_mut();
    };
    let Ok(tokio) = Runtime::new() else {
        return std::ptr::null_mut();
    };
    let Ok(core) = SonoraCore::open(Path::new(dir_str)) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(SonoraHandle { core, tokio }))
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_free(handle: *mut SonoraHandle) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_snapshot_json(handle: *mut SonoraHandle) -> *mut c_char {
    if handle.is_null() {
        return into_raw_c_string(err_json("null handle", None));
    }
    let h = unsafe { &*handle };
    let body = match dispatch_inner(h, "snapshot", "{}") {
        Ok(val) => ok_json(val, None),
        Err(msg) => err_json(msg, None),
    };
    into_raw_c_string(body)
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_dispatch_json(
    handle: *mut SonoraHandle,
    action: *const c_char,
    payload_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() {
        return into_raw_c_string(err_json("null handle", None));
    }
    let h = unsafe { &*handle };
    let action_str = match unsafe { read_c_str(action) } {
        Ok(s) => s,
        Err(e) => return into_raw_c_string(err_json(e, None)),
    };
    let payload_str = if payload_json.is_null() {
        "{}"
    } else {
        match unsafe { read_c_str(payload_json) } {
            Ok(s) => s,
            Err(e) => return into_raw_c_string(err_json(e, None)),
        }
    };
    let epoch = extract_epoch(payload_str);
    let body = match dispatch_inner(h, action_str, payload_str) {
        Ok(val) => ok_json(val, epoch),
        Err(msg) => err_json(msg, epoch),
    };
    into_raw_c_string(body)
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

/// Direct host-JVM JNI entry points for Windows/Linux/macOS Gradle unit tests.
/// On Android, `libsonora_core_jni.so` provides these symbols instead via NDK `dlopen`.
#[cfg(not(target_os = "android"))]
mod host_jvm_jni {
    use super::*;
    use std::ffi::c_void;

    type JNIEnv = *mut *const *const c_void;
    type JObject = *mut c_void;
    type JString = *mut c_void;
    type FnNewStringUTF = unsafe extern "system" fn(JNIEnv, *const c_char) -> JString;
    type FnGetStringUTFChars = unsafe extern "system" fn(JNIEnv, JString, *mut u8) -> *const c_char;
    type FnReleaseStringUTFChars = unsafe extern "system" fn(JNIEnv, JString, *const c_char);

    const SLOT_NEW_STRING_UTF: usize = 167;
    const SLOT_GET_STRING_UTF_CHARS: usize = 169;
    const SLOT_RELEASE_STRING_UTF_CHARS: usize = 170;

    unsafe fn jni_new_string(env: JNIEnv, c_str: *const c_char) -> JString {
        if env.is_null() || c_str.is_null() {
            return std::ptr::null_mut();
        }
        let table = unsafe { *env };
        let func: FnNewStringUTF = unsafe { std::mem::transmute(*table.add(SLOT_NEW_STRING_UTF)) };
        unsafe { func(env, c_str) }
    }

    unsafe fn jni_consume_owned(env: JNIEnv, owned: *mut c_char) -> JString {
        if owned.is_null() {
            return std::ptr::null_mut();
        }
        let out = unsafe { jni_new_string(env, owned) };
        sonora_core_string_free(owned);
        out
    }

    struct BorrowedJString {
        env: JNIEnv,
        jstr: JString,
        ptr: *const c_char,
    }

    impl BorrowedJString {
        unsafe fn acquire(env: JNIEnv, jstr: JString) -> Option<Self> {
            if env.is_null() || jstr.is_null() {
                return None;
            }
            let table = unsafe { *env };
            let get_fn: FnGetStringUTFChars =
                unsafe { std::mem::transmute(*table.add(SLOT_GET_STRING_UTF_CHARS)) };
            let ptr = unsafe { get_fn(env, jstr, std::ptr::null_mut()) };
            if ptr.is_null() {
                None
            } else {
                Some(Self { env, jstr, ptr })
            }
        }
    }

    impl Drop for BorrowedJString {
        fn drop(&mut self) {
            if !self.env.is_null() && !self.jstr.is_null() && !self.ptr.is_null() {
                unsafe {
                    let table = *self.env;
                    let rel_fn: FnReleaseStringUTFChars =
                        std::mem::transmute(*table.add(SLOT_RELEASE_STRING_UTF_CHARS));
                    rel_fn(self.env, self.jstr, self.ptr);
                }
            }
        }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeIsLoaded(
        _env: JNIEnv,
        _thiz: JObject,
    ) -> u8 {
        1
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeVersion(
        env: JNIEnv,
        _thiz: JObject,
    ) -> JString {
        unsafe { jni_new_string(env, sonora_core_version()) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeInit(
        env: JNIEnv,
        _thiz: JObject,
        data_dir: JString,
    ) -> i64 {
        let Some(dir) = (unsafe { BorrowedJString::acquire(env, data_dir) }) else {
            return 0;
        };
        sonora_core_init(dir.ptr) as usize as i64
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeFree(
        _env: JNIEnv,
        _thiz: JObject,
        handle: i64,
    ) {
        if handle != 0 {
            sonora_core_free(handle as usize as *mut SonoraHandle);
        }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeSnapshotJson(
        env: JNIEnv,
        _thiz: JObject,
        handle: i64,
    ) -> JString {
        if handle == 0 {
            return std::ptr::null_mut();
        }
        let owned = sonora_core_snapshot_json(handle as usize as *mut SonoraHandle);
        unsafe { jni_consume_owned(env, owned) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeDispatchJson(
        env: JNIEnv,
        _thiz: JObject,
        handle: i64,
        action: JString,
        payload_json: JString,
    ) -> JString {
        if handle == 0 {
            return std::ptr::null_mut();
        }
        let Some(act) = (unsafe { BorrowedJString::acquire(env, action) }) else {
            return std::ptr::null_mut();
        };
        let payload = unsafe { BorrowedJString::acquire(env, payload_json) };
        let payload_ptr = payload.as_ref().map_or(std::ptr::null(), |b| b.ptr);
        let owned =
            sonora_core_dispatch_json(handle as usize as *mut SonoraHandle, act.ptr, payload_ptr);
        unsafe { jni_consume_owned(env, owned) }
    }
}
