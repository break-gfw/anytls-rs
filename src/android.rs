#![cfg(target_os = "android")]

use jni::{
    Env, EnvUnowned, JavaVM,
    objects::{Global, JObject, JValue},
    signature::{JavaType, MethodSignature, Primitive, ReturnType},
    strings::JNIString,
    sys::{jint, jobject},
};
use std::io;

static JAVA_VM: std::sync::Mutex<Option<JavaVM>> = std::sync::Mutex::new(None);
static VPN_SERVICE: std::sync::Mutex<Option<Global<JObject<'static>>>> = std::sync::Mutex::new(None);

/// Store the Android JVM and VpnService object used to protect outbound sockets.
///
/// This is an exported C/JNI helper intended for an Android native wrapper.
/// A JNI native method should pass its JNIEnv and the VpnService object to this
/// function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn anytls_android_set_vpn_service(env_ptr: *mut jni::sys::JNIEnv, vpn_service: jobject) -> jint {
    if env_ptr.is_null() || vpn_service.is_null() {
        return -1;
    }

    let mut env = unsafe { EnvUnowned::from_raw(env_ptr) };
    env.with_env(|env: &mut Env| -> jni::errors::Result<()> {
        let vm = env.get_java_vm()?;
        let service = unsafe { JObject::from_raw(env, vpn_service) };
        let global = env.new_global_ref(service)?;

        JAVA_VM
            .lock()
            .map_err(|_| jni::errors::Error::JniCall(jni::errors::JniError::Unknown))?
            .replace(vm);
        VPN_SERVICE
            .lock()
            .map_err(|_| jni::errors::Error::JniCall(jni::errors::JniError::Unknown))?
            .replace(global);
        Ok(())
    })
    .resolve::<jni::errors::LogErrorAndDefault>();
    0
}

/// Clear the stored Android JVM and VpnService reference.
#[unsafe(no_mangle)]
pub extern "C" fn anytls_android_clear_vpn_service() -> jint {
    if let Ok(mut vm) = JAVA_VM.lock() {
        vm.take();
    }
    if let Ok(mut service) = VPN_SERVICE.lock() {
        service.take();
    }
    0
}

pub fn protect_socket(socket: i32) -> io::Result<bool> {
    if socket <= 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("invalid socket {socket}")));
    }

    let vm_guard = JAVA_VM
        .lock()
        .map_err(|error| io::Error::other(format!("failed to lock Java VM: {error}")))?
        .as_ref()
        .cloned()
        .ok_or_else(|| io::Error::other("java vm is not initialized"))?;

    use jni::errors::JniError::Unknown;

    vm_guard
        .attach_current_thread(|env: &mut Env| {
            let guard = VPN_SERVICE.lock().map_err(|_| jni::errors::Error::JniCall(Unknown))?;
            let service = guard.as_ref().ok_or_else(|| jni::errors::Error::JniCall(Unknown))?;
            _protect_socket(env, service.as_obj(), socket)
        })
        .map_err(io::Error::other)
}

// android.net.VpnService.protect(int)
fn _protect_socket(env: &mut Env, vpn_service: &JObject<'_>, socket: i32) -> jni::errors::Result<bool> {
    let class = env.find_class(JNIString::from("android/net/VpnService"))?;
    let sig_jni = JNIString::from("(I)Z");
    let sig = unsafe {
        MethodSignature::from_raw_parts(
            sig_jni.as_ref(),
            &[JavaType::Primitive(Primitive::Int)],
            ReturnType::Primitive(Primitive::Boolean),
        )
    };
    let method_id = env.get_method_id(class, JNIString::from("protect"), sig)?;
    let arguments = [JValue::Int(socket).as_jni()];
    let value = unsafe { env.call_method_unchecked(vpn_service, method_id, ReturnType::Primitive(Primitive::Boolean), &arguments)? };
    log::trace!("protected socket fd={socket}, result={:?}", value);
    value.z()
}
