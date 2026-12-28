package turbonzl.suite

import android.content.Intent
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.provider.Settings
import android.text.format.DateFormat
import java.net.HttpURLConnection
import java.net.URL
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject

/** Does what the core says a sentence means, reports back, and says the answer. */
object Assistant {
    private val one = Mutex()
    private fun now() = System.currentTimeMillis() / 1000

    /** `also`: what the other speech model made of it. `woke`: the wake word is still in front. */
    fun hear(text: String, spoken: Boolean, also: String? = null, woke: Boolean = false) = Suite.work.launch { one.withLock {
        val locale = Locale.forLanguageTag(Store.state.optString("locale", "en-US"))
        val at = Date()
        Phone.lookIfOld(); Phone.shareIfOld()
        var a = Core.get("heard", "text" to text, "spoken" to spoken, "also" to also, "woke" to woke, "car" to Suite.inCar, "now" to now(), "time" to DateFormat.getTimeFormat(Suite.app).format(at),
            "date" to DateFormat.format(DateFormat.getBestDateTimePattern(locale, "EEEEdMMMM"), at).toString())
        // each step ends in something to say; the count is only there so that a mistake cannot go round for ever
        for (step in 0 until 12) {
            Store.refresh()
            a = when (a.optString("do")) {
                "run" -> { val r = Phone.run(a); Core.get("ran", "id" to a.getLong("id"), "ok" to (r?.optBoolean("ok", true) ?: false), "say" to r?.optString("speech"), "final" to r?.optBoolean("final"), "now" to now()) }
                "gemini" -> { delay(a.optLong("wait")); val (status, body) = gemini(a); Core.get("gemini", "id" to a.getLong("id"), "status" to status, "body" to body, "now" to now()) }
                "torch" -> done(a, torch(a.getBoolean("on")))
                "open" -> done(a, open(a.getString("package")))
                "navigate" -> { val place = a.text("place"); val ok = Places.go(a); if (ok == null) Core.get("ran", "id" to a.getLong("id"), "ok" to false, "place" to place) else done(a, ok) }
                "say" -> { Timers.set(); say(a.optString("say"), spoken); return@withLock }
                else -> { Mouth.hush(); return@withLock }
            }
        }
    } }

    /** Somebody put a sentence right: it is remembered, and done as it was meant. */
    fun fix(id: Long, text: String) = Suite.work.launch { Core.get("fix", "id" to id, "text" to text); Store.refresh(); hear(text, false) }

    private fun done(a: JSONObject, ok: Boolean): JSONObject = Core.get("ran", "id" to a.getLong("id"), "ok" to ok,
        "say" to if (!ok && a.optString("do") != "torch" && !Settings.canDrawOverlays(Suite.app)) "Android only lets me do that from the background when \"Display over other apps\" is allowed. It is under Permissions in the settings." else null)

    private fun say(text: String, spoken: Boolean) {
        Store.refresh()
        if (!spoken && !Store.state.optBoolean("speak_typed")) { Mouth.release(); return }
        // a question back is answered without the wake word, unless it was typed
        Mouth.say(text) { if (spoken && text.trimEnd().endsWith("?")) Ear.listen() }
    }

    private fun gemini(a: JSONObject): Pair<Int, JSONObject> = try {
        val c = URL("https://generativelanguage.googleapis.com/v1beta/models/${a.getString("model")}:generateContent").openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 6000; c.readTimeout = 12_000; c.requestMethod = "POST"; c.doOutput = true
            c.setRequestProperty("Content-Type", "application/json"); c.setRequestProperty("x-goog-api-key", a.getString("key"))
            c.outputStream.use { it.write(a.getJSONObject("body").toString().toByteArray()) }
            val code = c.responseCode
            val text = (if (code < 400) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() } ?: "{}"
            code to (runCatching { JSONObject(text) }.getOrNull() ?: JSONObject())
        } finally { c.disconnect() }
    } catch (_: Exception) { 0 to JSONObject() }

    fun open(name: String): Boolean = Suite.app.packageManager.getLaunchIntentForPackage(name)?.let(::start) ?: false
    /** Android quietly drops a start from the background, so that is asked first. */
    fun start(i: Intent): Boolean {
        if (!Settings.canDrawOverlays(Suite.app) && !turbonzl.suite.ui.MainActivity.showing) return false
        return try { Suite.app.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); true } catch (_: Exception) { false }
    }
    private fun torch(on: Boolean): Boolean = try {
        val m = Suite.app.getSystemService(CameraManager::class.java)
        val id = m.cameraIdList.first { m.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true }
        m.setTorchMode(id, on); true
    } catch (_: Exception) { false }
}
