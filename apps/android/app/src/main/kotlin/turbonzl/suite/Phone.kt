package turbonzl.suite

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.*
import android.provider.Settings
import java.util.concurrent.ConcurrentHashMap
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject

/** What is on this phone: the suite's apps with their voice commands, the other apps by name, and what this app is allowed to do. */
object Phone {
    private const val ACTION = "turbonzl.droidauto.HOOK"
    private val hooks = ConcurrentHashMap<String, ComponentName>()
    @Volatile private var looked = 0L
    @Volatile private var shared = 0L

    private val app get() = Suite.app
    private val pm: PackageManager get() = app.packageManager

    fun allowed(p: String) = app.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED
    /** TurboDroid Auto, the car-only app (apps/android/car) */
    const val CAR = "turbonzl.turbodroidauto.car"
    fun permissions() = Store.facts(
        "car_version" to runCatching { pm.getPackageInfo(CAR, 0).versionName }.getOrNull(),
        "mic" to allowed(Manifest.permission.RECORD_AUDIO), "notify" to (Build.VERSION.SDK_INT < 33 || allowed(Manifest.permission.POST_NOTIFICATIONS)),
        "overlay" to Settings.canDrawOverlays(app), "battery" to app.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(app.packageName),
        "version" to BuildConfig.VERSION_NAME, "speech_ready" to Speech.ready(), "better_ready" to Speech.betterReady())

    class Signed(val name: String, val code: Long, val cert: String)
    /** an app's id, version code and the fingerprint of the key it is signed with */
    fun signed(i: PackageInfo?): Signed? {
        val key = i?.signingInfo?.apkContentsSigners?.firstOrNull() ?: return null
        return Signed(i.packageName, i.longVersionCode, java.security.MessageDigest.getInstance("SHA-256").digest(key.toByteArray()).joinToString("") { "%02x".format(it) })
    }
    /** what of the try-outs' apps is on the phone */
    fun tried() {
        val here = JSONObject()
        for (p in Core.list("tryout_packages").let { a -> List(a.length()) { a.getString(it) } }) signed(runCatching { pm.getPackageInfo(p, PackageManager.GET_SIGNING_CERTIFICATES) }.getOrNull())?.let { here.put(p, json("code" to it.code, "cert" to it.cert)) }
        Core.get("facts", "on_phone" to here)
        Store.refresh()
    }

    /** Finds the apps again. Asking them what they can do starts them, so it is not done at every turn. */
    suspend fun look() {
        looked = SystemClock.elapsedRealtime()
        permissions()
        val known = Core.list("packages").let { a -> List(a.length()) { a.getString(it) } }
        // a service of an app of the suite: a package of ours by name, or signed with this app's own key
        val found = pm.queryIntentServices(Intent(ACTION), 0).mapNotNull { it.serviceInfo }.filter { it.packageName in known || pm.checkSignatures(app.packageName, it.packageName) == PackageManager.SIGNATURE_MATCH }
        hooks.clear(); for (s in found) hooks[s.packageName] = ComponentName(s.packageName, s.name)
        val apps = JSONArray()
        for (p in (known + hooks.keys).distinct()) {
            val info = runCatching { pm.getPackageInfo(p, 0) }.getOrNull() ?: continue
            val says = if (hooks.containsKey(p)) call(p, 1, json("v" to 1), 5000) else null
            apps.put(json("package" to p, "version" to (info.versionName ?: ""), "describe" to says))
        }
        Core.get("apps", "apps" to apps)
        Core.get("facts", "music_pairs" to Pairing.MUSIC.any { runCatching { pm.getApplicationInfo(it, PackageManager.GET_META_DATA).metaData?.containsKey("turbonzl.pairing") }.getOrNull() == true })
        val names = pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0).map { JSONArray(listOf(it.loadLabel(pm).toString(), it.activityInfo.packageName)) }
        Core.get("installed", "names" to names)
        Store.refresh()
        tried()
        share()
    }
    suspend fun lookIfOld() { if (SystemClock.elapsedRealtime() - looked > 60_000) look() }

    /** Fetches what the apps the user shares have to tell Gemini. */
    suspend fun share() {
        shared = SystemClock.elapsedRealtime()
        for (a in Store.state.list("share").each { it }) call(a.getString("package"), 3, json("v" to 1), 15_000)?.text("text")?.let { Core.get("shared", "app" to a.getString("id"), "text" to it) }
    }
    suspend fun shareIfOld() { if (SystemClock.elapsedRealtime() - shared > 600_000) share() }

    suspend fun run(a: JSONObject): JSONObject? {
        val from = SystemClock.elapsedRealtime()
        val r = call(a.getString("package"), 2, json("v" to 1, "command" to a.getString("command"), "captures" to a.getJSONObject("captures"), "lang" to a.optString("language")), 6000)
        // only in a test build: what an app answers can be private
        if (BuildConfig.DEBUG) android.util.Log.i("TurboSuite", "${a.getString("package")} ${a.getString("command")} ok=${r?.optBoolean("ok")} ${SystemClock.elapsedRealtime() - from} ms: ${r?.optString("speech")}")
        return r
    }

    /** One message to an app's hook service and its answer (docs/HOOKS.md); null when none came in time. */
    private suspend fun call(target: String, what: Int, q: JSONObject, wait: Long): JSONObject? {
        val component = hooks[target] ?: return null
        var bound: ServiceConnection? = null
        try {
            val text = withTimeoutOrNull(wait) {
                suspendCancellableCoroutine<String?> { then ->
                    val answers = Messenger(Handler(Looper.getMainLooper()) { m -> if (then.isActive) then.resume(m.data?.getString("json")); true })
                    val c = object : ServiceConnection {
                        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
                            val m = Message.obtain(null, what).apply { data = Bundle().apply { putString("json", q.toString()) }; replyTo = answers }
                            try { Messenger(binder).send(m) } catch (_: RemoteException) { if (then.isActive) then.resume(null) }
                        }
                        override fun onServiceDisconnected(name: ComponentName) { if (then.isActive) then.resume(null) }
                        override fun onNullBinding(name: ComponentName) { if (then.isActive) then.resume(null) }
                    }
                    bound = c
                    val ok = try { app.bindService(Intent(ACTION).setComponent(component), c, Context.BIND_AUTO_CREATE) } catch (_: SecurityException) { false }
                    if (!ok && then.isActive) then.resume(null)
                }
            }
            return text?.let { runCatching { JSONObject(it) }.getOrNull() }
        } finally { bound?.let { runCatching { app.unbindService(it) } } }
    }
}
