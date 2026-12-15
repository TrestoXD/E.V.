pub mod features;

// El puente con Android (JNI + Vosk) solo existe al compilar para Android.
#[cfg(target_os = "android")]
pub mod android;
