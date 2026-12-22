//! Host-only Android emulator workflow correctness and negative mutations.
//! Rust port of `tests/android_emulator_lifecycle_workflow_test.py`.
//! This source-policy check cannot replace a booted emulator or JNI stress run.
use std::fs;
use std::process::ExitCode;

fn replace_first(s: &str, from: &str, to: &str) -> String {
    match s.find(from) {
        Some(i) => format!("{}{}{}", &s[..i], to, &s[i + from.len()..]),
        None => s.to_string(),
    }
}
fn require(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}
fn ordered(text: &str, parts: &[&str]) -> bool {
    let mut index = 0;
    for part in parts {
        match text[index..].find(part) {
            Some(i) => index += i + part.len(),
            None => return false,
        }
    }
    true
}
fn verify_stress_workflow(text: &str) -> Result<(), String> {
    require(text.contains("Execute twelve Android activity native-JNI stop"),
        "native JNI teardown stress job not found")?;
    let block = text.split("Execute twelve Android activity native-JNI stop").nth(1)
        .and_then(|s| s.split("      - uses: actions/upload-artifact@").next())
        .ok_or("stress block missing")?;
    require(ordered(block, &[
        "\"$adb\" logcat -c", "for i in $(seq 1 12); do",
        "\"$adb\" shell am force-stop org.attoxp.android.app",
        "\"$adb\" shell am start -W -n \"$pkg\" --ez axp_lifecycle_stress true",
        "found=0", "count=", "if [ \"$found\" -ne 1 ]; then", "exit 1",
        "logs=\"$(\"$adb\" logcat -d)\"",
        "FATAL EXCEPTION|JNI DETECTED ERROR IN APPLICATION|Fatal signal",
        "ATTOXP_ANDROID_JNI_12_DESTROY_CYCLES_NATIVE_EMULATOR_PASS",
    ]), "cold-start admission, per-cycle teardown witness and fatal scan must be ordered")?;
    require(ordered(block, &[
        "capture_logs()", "logcat -d -b all", "logcat -d -b crash",
        "for i in $(seq 1 12); do", "capture_logs\n", "Android lifecycle fatal log during cycle",
    ]), "must retain per-cycle crash context and reject fatal logs")?;
    require(block.matches("FATAL EXCEPTION|JNI DETECTED ERROR IN APPLICATION|Fatal signal").count() == 2,
        "both per-cycle and final fatal scans must remain")?;
    require(text.contains(".build/android/lifecycle/*.log"), "must archive lifecycle crash logs")?;
    require(block.contains("grep -c 'ATTOXP_ANDROID_ACTIVITY_TEARDOWN_CONFIRMED'"),
        "must require the actual Android Activity.onDestroy witness")?;
    Ok(())
}
fn main() -> ExitCode {
    let source = fs::read_to_string(".github/workflows/emulator-smoke.yml")
        .unwrap_or_else(|e| { eprintln!("cannot read emulator-smoke.yml: {e}"); std::process::exit(1) });
    if let Err(e) = verify_stress_workflow(&source) {
        eprintln!("current workflow failed: {e}"); return ExitCode::from(1);
    }
    let fatal = "FATAL EXCEPTION|JNI DETECTED ERROR IN APPLICATION|Fatal signal";
    let mut mutations: Vec<(&str, String)> = vec![
        ("missing-crash-buffer", replace_first(&source, "logcat -d -b crash", "logcat -d -s AttoXP")),
        ("missing-lifecycle-artifact", replace_first(&source, ".build/android/lifecycle/*.log", ".build/unrelated.log")),
        ("missing-cold-start", replace_first(&source, 
            "\"$adb\" shell am force-stop org.attoxp.android.app", "echo \"no cold start\"")),
        ("cold-start-after-launch", replace_first(&source,
            "\"$adb\" shell am force-stop org.attoxp.android.app\n            \"$adb\" shell am start -W -n \"$pkg\" --ez axp_lifecycle_stress true >/dev/null",
            "\"$adb\" shell am start -W -n \"$pkg\" --ez axp_lifecycle_stress true >/dev/null\n            \"$adb\" shell am force-stop org.attoxp.android.app")),
        ("two-runs-not-twelve", replace_first(&source, "for i in $(seq 1 12); do", "for i in $(seq 1 2); do")),
        ("missing-destroy-witness", replace_first(&source, "ATTOXP_ANDROID_ACTIVITY_TEARDOWN_CONFIRMED", "UNRELATED_SHELL_EXIT")),
        ("missing-per-cycle-fatal-scan", replace_first(&source, fatal, "UNRELATED_NONFATAL_LOG")),
    ];
    // missing-final-fatal-scan: remove the LAST occurrence (Python rsplit).
    let pos = source.rfind(fatal).expect("fatal scan present");
    mutations.push(("missing-final-fatal-scan",
        format!("{}{}", &source[..pos], &source[pos + fatal.len()..])));
    for (name, mutant) in &mutations {
        if mutant == &source {
            eprintln!("mutation {name} failed to change the source"); return ExitCode::from(1);
        }
        if verify_stress_workflow(mutant).is_ok() {
            eprintln!("mutation {name} was not caught"); return ExitCode::from(1);
        }
        println!("AXP_ANDROID_EMULATOR_STRESS_POLICY_MUTANT_CAUGHT name={name}");
    }
    println!("AXP_ANDROID_EMULATOR_STRESS_POLICY_SOURCE_PASS");
    ExitCode::SUCCESS
}
