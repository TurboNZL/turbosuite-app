//! `turbonzl.suite.Core`: `open` once, then `ask`. An error in here answers `{"error": …}`; it never takes the app down.
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring};
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use turbosuite_core::Core;

static CORE: Mutex<Option<Core>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub extern "system" fn Java_turbonzl_suite_Core_open(mut env: JNIEnv, _: JClass, dir: JString) -> jboolean {
    let dir: String = env.get_string(&dir).map(String::from).unwrap_or_default();
    catch_unwind(|| { let mut c = CORE.lock().unwrap_or_else(|e| e.into_inner()); if c.is_none() { *c = Some(Core::open(dir.as_ref())) } }).is_ok() as jboolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_turbonzl_suite_Core_ask(mut env: JNIEnv, _: JClass, op: JString, q: JString) -> jstring {
    let mut text = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
    let (op, q) = (text(&op), text(&q));
    let answer = catch_unwind(AssertUnwindSafe(|| match CORE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        Some(c) => c.ask(&op, &serde_json::from_str(&q).unwrap_or(Value::Null)),
        None => json!({ "error": "not open" }),
    })).unwrap_or_else(|_| json!({ "error": format!("{op} broke off") }));
    env.new_string(answer.to_string()).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
