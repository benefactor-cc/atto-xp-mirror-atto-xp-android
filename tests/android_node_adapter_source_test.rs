//! Only source-shape evidence; Android SDK/emulator execution is separate.
//! Rust port of `tests/android_node_adapter_source_test.py`.
use std::fs;
use std::process::ExitCode;

fn replace_first(s: &str, from: &str, to: &str) -> String {
    match s.find(from) {
        Some(i) => format!("{}{}{}", &s[..i], to, &s[i + from.len()..]),
        None => s.to_string(),
    }
}
fn check_source(activity: &str) -> Result<(), String> {
    let create = activity.split("fun createNode(").nth(1)
        .and_then(|s| s.split("fun setText(").next()).ok_or("missing createNode")?;
    let set_text = activity.split("fun setText(").nth(1)
        .and_then(|s| s.split("fun removeNode(").next()).ok_or("missing setText")?;
    let remove = activity.split("fun removeNode(").nth(1)
        .and_then(|s| s.split("fun quarantined(").next()).ok_or("missing removeNode")?;
    let gate = "AttoXPNodeAdmission.validCreate(id, parent, views.size, views.getOrNull(id) != null)";
    let parent_gate = "(views[parent] as? LinearLayout ?: return UI_UNSUPPORTED)";
    let publish = "views[id] = view";
    let attach = "container!!.addView(view, params)";
    let required = [
        (create.contains(gate), "create integer and duplicate gate"),
        (create.contains(parent_gate), "parent class before create"),
        (create.contains(publish) && create.contains(attach) && create.find(publish).unwrap() > create.find(attach).unwrap(),
         "publish only after attachment"),
        (set_text.contains("AttoXPNodeAdmission.validId(id, views.size)"), "setText index fence"),
        (remove.contains("AttoXPNodeAdmission.validId(id, views.size)"), "removeNode index fence"),
    ];
    for (passed, reason) in required {
        if !passed { return Err(format!("missing JNI node mutation guard: {reason}")); }
    }
    Ok(())
}
fn main() -> ExitCode {
    let original = fs::read_to_string("app/src/main/java/org/attoxp/android/MainActivity.kt")
        .unwrap_or_else(|e| { eprintln!("cannot read MainActivity.kt: {e}"); std::process::exit(1) });
    if let Err(e) = check_source(&original) {
        eprintln!("production guards failed: {e}"); return ExitCode::from(1);
    }
    let needle = "AttoXPNodeAdmission.validCreate(id, parent, views.size, views.getOrNull(id) != null)";
    if original.matches(needle).count() != 1 {
        eprintln!("create admission needle count != 1"); return ExitCode::from(1);
    }
    if check_source(&original.replace(needle, "true")).is_ok() {
        eprintln!("removed create admission was not rejected"); return ExitCode::from(1);
    }
    println!("ATTOXP_ANDROID_NODE_CREATE_GUARD_MUTANT_CAUGHT");
    let create = original.split("fun createNode(").nth(1)
        .and_then(|s| s.split("fun setText(").next()).unwrap();
    let needle2 = "        views[id] = view\n        return UI_OK";
    if !create.contains(needle2) {
        eprintln!("early-publication needle missing"); return ExitCode::from(1);
    }
    let mutant = replace_first(&replace_first(&original, needle2, "        return UI_OK"),
        "        val string = String(text, Charsets.UTF_8)",
        "        views[id] = TextView(this)\n        val string = String(text, Charsets.UTF_8)");
    if check_source(&mutant).is_ok() {
        eprintln!("early publication was not rejected"); return ExitCode::from(1);
    }
    println!("ATTOXP_ANDROID_NODE_PARTIAL_PUBLICATION_MUTANT_CAUGHT");
    let guard = "if (!AttoXPNodeAdmission.validId(id, views.size)) return UI_UNSUPPORTED";
    if original.matches(guard).count() != 2 {
        eprintln!("index guard count != 2"); return ExitCode::from(1);
    }
    for index in [original.find(guard).unwrap(), original.rfind(guard).unwrap()] {
        let mutant = format!("{}{}", &original[..index], &original[index + guard.len()..]);
        if check_source(&mutant).is_ok() {
            eprintln!("missing index guard was not rejected"); return ExitCode::from(1);
        }
    }
    println!("ATTOXP_ANDROID_NODE_INDEX_GUARD_MUTANT_CAUGHT");
    ExitCode::SUCCESS
}
