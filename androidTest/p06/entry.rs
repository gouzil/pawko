//! Android NDK system entry. No NSH view, script, or exported command receiver.
use nsh::jni::{
    JNIEnv,
    objects::{JObject, JString},
    sys::{JNIEnv as RawEnv, jobject},
};
use std::ffi::c_void;

// Prefix of the SDK's ANativeActivity (android/native_activity.h). Borrowed on
// the main thread for onCreate only. The callbacks remain system-owned.
#[repr(C)]
pub struct Activity {
    callbacks: *mut c_void,
    vm: *mut c_void,
    env: *mut RawEnv,
    clazz: jobject,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ANativeActivity_onCreate(
    activity: *mut Activity,
    _: *mut c_void,
    _: usize,
) {
    let activity = unsafe { &*activity };
    let mut env = unsafe { JNIEnv::from_raw(activity.env) }.unwrap();
    let owner = unsafe { JObject::from_raw(activity.clazz) };
    let intent = env
        .call_method(&owner, "getIntent", "()Landroid/content/Intent;", &[])
        .unwrap()
        .l()
        .unwrap();
    let key = JString::from(
        env.call_method(intent, "getAction", "()Ljava/lang/String;", &[])
            .unwrap()
            .l()
            .unwrap(),
    );
    if !key.is_null() {
        let name: String = env.get_string(&key).unwrap().into();
        if let Some(op @ ("interrupt" | "mute" | "stop" | "revoke")) =
            name.strip_prefix("com.example.pawkop06voice.")
        {
            #[cfg(feature = "n07")]
            super::n07::mark("launcher_received", serde_json::json!({"op":op}));
            super::handle(op, "launcher");
            #[cfg(feature = "n07")]
            super::n07::mark("launcher_finished", serde_json::json!({"op":op}));
        }
    }
    env.call_method(owner, "finish", "()V", &[]).unwrap();
}
