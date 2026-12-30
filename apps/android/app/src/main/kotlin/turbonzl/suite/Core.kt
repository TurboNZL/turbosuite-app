package turbonzl.suite

import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/** Everything the app decides, written in Rust (native/core): one question in, one answer out. A question can touch the disk, so none belongs on the main thread. */
object Core {
    fun start(dir: String) { System.loadLibrary("turbosuite"); if (!open(dir)) Log.e("TurboSuite", "The core did not open") }
    @JvmStatic private external fun open(dir: String): Boolean
    @JvmStatic private external fun ask(op: String, q: String): String

    fun get(op: String, vararg q: Pair<String, Any?>): JSONObject = JSONObject(ask(op, json(*q).toString())).also { if (it.has("error")) Log.w("TurboSuite", "$op: ${it.optString("error")}") }
    fun list(op: String, vararg q: Pair<String, Any?>): JSONArray = JSONArray(ask(op, json(*q).toString()))
}

fun json(vararg all: Pair<String, Any?>) = JSONObject().apply { for ((k, v) in all) put(k, when (v) { null -> JSONObject.NULL; is Collection<*> -> JSONArray(v); else -> v }) }
fun JSONObject.text(k: String): String? = if (isNull(k)) null else optString(k).ifEmpty { null }
fun JSONObject.list(k: String): JSONArray = optJSONArray(k) ?: JSONArray()
fun <T> JSONArray.each(f: (JSONObject) -> T): List<T> = List(length()) { f(optJSONObject(it) ?: JSONObject()) }
