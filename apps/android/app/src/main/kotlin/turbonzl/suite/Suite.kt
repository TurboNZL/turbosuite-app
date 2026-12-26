package turbonzl.suite

import android.app.Application
import android.content.Context
import androidx.car.app.connection.CarConnection
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/** One process: the screens, the listening and what the car talks to share everything here. */
class Suite : Application() {
    companion object {
        lateinit var app: Suite
        val work = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        @Volatile var inCar = false
    }
    override fun onCreate() {
        super.onCreate()
        app = this
        Core.start(filesDir.path)
        val first = moveIn()
        Store.refresh()
        CarConnection(this).type.observeForever { inCar = it == CarConnection.CONNECTION_TYPE_PROJECTION }
        work.launch { if (first) sweep(); Phone.look(); Timers.set() }
    }

    /** The first start after TurboDroid Auto, which had the same id: its Gemini key, home address and speech model come along. True when they did. */
    private fun moveIn(): Boolean {
        val gemini = getSharedPreferences("skill_settings_gemini", Context.MODE_PRIVATE)
        val nav = getSharedPreferences("skill_settings_navigation", Context.MODE_PRIVATE)
        val mic = getSharedPreferences("dicio_mic", Context.MODE_PRIVATE)
        val home = if (!nav.contains("home_lat")) null else json("text" to (nav.getString("home_text", null) ?: "Home"), "label" to (nav.getString("home_label", null) ?: "Home"),
            "lat" to Double.fromBits(nav.getLong("home_lat", 0)), "lon" to Double.fromBits(nav.getLong("home_lon", 0)))
        val old = File(filesDir, "vosk-model")
        // the address its model came from says which one it is
        val from = runCatching { File(filesDir, "vosk-model-url").readText().trim() }.getOrDefault("")
        val here = File(old, "ivector").exists() && "/vosk-model-" in from
        val done = Core.get("import", "gemini_key" to gemini.getString("api_key", ""), "home" to home, "large" to (here && "0.22-lgraph" in from)).optBoolean("done")
        if (done && here) Speech.folder(from).let { it.parentFile?.mkdirs(); old.renameTo(it) }
        return done
    }
    /** What only the old app used. The settings it had stay where they are. */
    private fun sweep() { for (f in listOf("vosk-model", "vosk-model.zip", "vosk-model-url", "openWakeWord", "datastore")) File(filesDir, f).deleteRecursively() }
}
