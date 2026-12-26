package turbonzl.suite

import android.content.Intent
import android.location.Geocoder
import android.net.Uri
import java.net.HttpURLConnection
import java.net.URL
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

/** Addresses, and the way there: HERE WeGo when it is installed, else whatever app takes a map link. */
object Places {
    class Place(val lat: Double, val lon: Double, val label: String)
    private const val HERE = "com.here.app.maps"
    private val SHORT = listOf("avenue" to "ave", "street" to "st", "road" to "rd", "drive" to "dr", "boulevard" to "blvd", "lane" to "ln", "court" to "ct", "place" to "pl", "crescent" to "cres", "terrace" to "tce", "highway" to "hwy")

    /** as it was said, then with "avenue" as "ave", then the other way round: address books differ */
    private fun ways(q: String): List<String> {
        fun swap(s: String, from: String, to: String) = s.replace(Regex("\\b$from\\b\\.?", RegexOption.IGNORE_CASE), to)
        return listOf(q, SHORT.fold(q) { s, (l, k) -> swap(s, l, k) }, SHORT.fold(q) { s, (l, k) -> swap(s, k, l) }).distinct()
    }

    @Suppress("DEPRECATION")
    fun find(q: String): Place? {
        for (w in ways(q)) {
            runCatching { Geocoder(Suite.app).getFromLocationName(w, 1)?.firstOrNull() }.getOrNull()?.let { return Place(it.latitude, it.longitude, it.getAddressLine(0) ?: w) }
            runCatching {
                val c = URL("https://nominatim.openstreetmap.org/search?format=json&limit=1&q=" + Uri.encode(w)).openConnection() as HttpURLConnection
                c.connectTimeout = 5000; c.readTimeout = 8000; c.setRequestProperty("User-Agent", "TurboSuite-Android")
                try { JSONArray(c.inputStream.bufferedReader().use { it.readText() }).optJSONObject(0) } finally { c.disconnect() }
            }.getOrNull()?.let { return Place(it.getDouble("lat"), it.getDouble("lon"), it.optString("display_name", w)) }
        }
        return null
    }

    /** null: there is no such place */
    fun go(a: JSONObject): Boolean? {
        val name = a.optString("place")
        val at = if (a.has("lat")) Place(a.getDouble("lat"), a.getDouble("lon"), name) else find(name) ?: return null
        val where = "%.6f,%.6f".format(Locale.ROOT, at.lat, at.lon)
        val ways = listOf("here.directions://v1.0/mylocation/$where,${Uri.encode(name)}?m=d", "https://share.here.com/r/mylocation/$where?m=d").map { Intent(Intent.ACTION_VIEW, Uri.parse(it)).setPackage(HERE) } +
            Intent(Intent.ACTION_VIEW, Uri.parse("geo:$where?q=$where(${Uri.encode(name)})")).let { listOf(Intent(it).setPackage(HERE), it) }
        return ways.firstOrNull { it.resolveActivity(Suite.app.packageManager) != null }?.let(Assistant::start) ?: false
    }

    fun setHome(text: String) {
        if (text.isBlank()) { Store.set("home", ""); return }
        Store.facts("busy" to json("id" to "home"), "trouble" to null)
        val p = find(text.trim())
        Store.facts("busy" to null, "trouble" to if (p == null) json("id" to "home", "text" to "That address was not found. Try it with the town.") else null)
        if (p != null) Store.set("home", json("text" to text.trim(), "label" to p.label, "lat" to p.lat, "lon" to p.lon))
    }
}
