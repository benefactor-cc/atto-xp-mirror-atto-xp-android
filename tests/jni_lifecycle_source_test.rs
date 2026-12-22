//! Static lifecycle guard admission only; native JNI proof requires SDK/emulator.
//! Rust port of `tests/jni_lifecycle_source_test.py`.
use std::fs;
use std::process::ExitCode;

fn check_source(jni: &str, kotlin: &str) -> Result<(), String> {
    for part in [
        "pthread_mutex_t g_host_ref_mu",
        "jobject host = g_host ? (*env)->NewLocalRef(env, g_host) : NULL;",
        "pthread_mutex_lock(&g_host_ref_mu);",
        "pthread_mutex_unlock(&g_host_ref_mu);",
        "(*env)->DeleteLocalRef(env, host);",
        "static void drop_host(JNIEnv *env)",
        "if (created != AXP_UI_OK) {",
        "if (started != AXP_UI_OK) {",
        "drop_host(env);",
        "g_app = NULL;",
    ] {
        if !jni.contains(part) { return Err(format!("JNI lifecycle guard absent: {part}")); }
    }
    for part in [
        "val hadSession = started", "started = false",
        "handler.removeCallbacksAndMessages(null)",
        "if (hadSession) AttoXPNative.stop()",
        "if (started) AttoXPNative.drain()",
        "if (!started) return",
    ] {
        if !kotlin.contains(part) { return Err(format!("Android deferred callback fence absent: {part}")); }
    }
    for (name, block) in [
        ("app-create cleanup", "  if (created != AXP_UI_OK) {\n    drop_host(env);\n    return created;\n  }"),
        ("guest-init cleanup", "    axp_app_close(app);\n    axp_app_destroy(app);\n    g_app = NULL;\n    drop_host(env);\n  }\n  return started;"),
    ] {
        if !jni.contains(block) { return Err(format!("JNI failure-path cleanup absent: {name}")); }
    }
    if jni.contains("(*env)->CallVoidMethod(env, g_host, g_post_drain);") {
        return Err("unsafe global host reference use".to_string());
    }
    Ok(())
}
fn main() -> ExitCode {
    let jni = fs::read_to_string("app/src/main/cpp/attoxp_jni.c")
        .unwrap_or_else(|e| { eprintln!("cannot read attoxp_jni.c: {e}"); std::process::exit(1) });
    let kotlin = fs::read_to_string("app/src/main/java/org/attoxp/android/MainActivity.kt")
        .unwrap_or_else(|e| { eprintln!("cannot read MainActivity.kt: {e}"); std::process::exit(1) });
    if let Err(e) = check_source(&jni, &kotlin) {
        eprintln!("production adapter guards failed: {e}"); return ExitCode::from(1);
    }
    for needle in ["intent.getBooleanExtra(\"axp_lifecycle_stress\", false)",
                   "repeat(128) { postDrain() }",
                   "ATTOXP_ANDROID_ACTIVITY_TEARDOWN_CONFIRMED"] {
        if !kotlin.contains(needle) { eprintln!("stress fixture missing: {needle}"); return ExitCode::from(1); }
    }
    let bad = jni.replace("jobject host = g_host ? (*env)->NewLocalRef(env, g_host) : NULL;",
                          "jobject host = g_host;");
    if bad == jni || check_source(&bad, &kotlin).is_ok() {
        eprintln!("local-ref guard mutation not caught"); return ExitCode::from(1);
    }
    println!("ATTOXP_JNI_HOST_REF_MUTANT_CAUGHT");
    let section = "  if (created != AXP_UI_OK) {\n    drop_host(env);\n    return created;\n  }";
    if jni.matches(section).count() != 1 {
        eprintln!("failed-create section count != 1"); return ExitCode::from(1);
    }
    let modified = jni.replace(section, "  if (created != AXP_UI_OK) { return created; }");
    if modified.contains(section) || check_source(&modified, &kotlin).is_ok() {
        eprintln!("failed-create cleanup mutation not caught"); return ExitCode::from(1);
    }
    println!("ATTOXP_JNI_FAILED_CREATE_REF_CLEANUP_MUTANT_CAUGHT");
    let needle = "    axp_app_close(app);\n    axp_app_destroy(app);\n    g_app = NULL;\n    drop_host(env);\n  }\n  return started;";
    if jni.matches(needle).count() != 1 {
        eprintln!("failed-init needle count != 1"); return ExitCode::from(1);
    }
    let bad = jni.replace(needle, "    g_app = NULL;\n  }\n  return started;");
    if check_source(&bad, &kotlin).is_ok() {
        eprintln!("failed-init cleanup mutation not caught"); return ExitCode::from(1);
    }
    println!("ATTOXP_JNI_FAILED_INIT_CLEANUP_MUTANT_CAUGHT");
    let weakened = kotlin.replace("handler.removeCallbacksAndMessages(null)", "");
    if check_source(&jni, &weakened).is_ok() {
        eprintln!("pending handler cancellation mutation not caught"); return ExitCode::from(1);
    }
    println!("ATTOXP_ANDROID_PENDING_CALLBACK_MUTANT_CAUGHT");
    let bad = kotlin.replace("if (started) AttoXPNative.drain()", "AttoXPNative.drain()");
    if bad == kotlin || check_source(&jni, &bad).is_ok() {
        eprintln!("handler lifecycle fence mutation not caught"); return ExitCode::from(1);
    }
    println!("ATTOXP_ANDROID_DRAIN_AFTER_DESTROY_MUTANT_CAUGHT");
    ExitCode::SUCCESS
}
