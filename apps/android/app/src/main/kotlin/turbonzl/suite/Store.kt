package turbonzl.suite

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/** What the screens watch. The core has the truth; this is the last it said. */
object Store {
    var state by mutableStateOf(JSONObject()); private set
    var chat by mutableStateOf(JSONArray()); private set
    /** goes up when a page may look different */
    var turn by mutableIntStateOf(0); private set
    var notice by mutableStateOf<String?>(null)

    @Synchronized fun refresh() {
        val was = state.optString("pairing")
        state = Core.get("state"); chat = Core.list("chat"); turn++
        if (was != state.optString("pairing")) Pairing.changed()
    }
    fun facts(vararg f: Pair<String, Any?>) { Core.get("facts", *f); refresh() }

    fun set(id: String, value: Any?) = Suite.work.launch {
        val before = state
        val bad = Core.get("set", "id" to id, "value" to value).text("error")
        if (bad != null) notice = bad
        refresh()
        if (before.optString("speech") != state.optString("speech") || before.optString("better") != state.optString("better")) { Speech.check(); Ear.reload() }
        if (id == "wake" || id == "welcomed") ListenService.match()
        if (id.startsWith("connect:") || id.startsWith("share:")) Phone.share()
    }
}
