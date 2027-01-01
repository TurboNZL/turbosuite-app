package turbonzl.suite

import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.zip.ZipInputStream
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import org.json.JSONArray
import org.json.JSONObject

/** One download at a time, with its progress on the page that asked for it. */
object Downloads {
    private val one = Mutex()
    /** Runs `work` for `id`; what goes wrong is shown there. */
    fun start(id: String, work: suspend () -> Unit) = Suite.work.launch {
        if (!one.tryLock()) { Store.notice = "Something else is still downloading"; return@launch }
        try {
            Store.facts("busy" to json("id" to id), "trouble" to null)
            val bad = try { work(); null } catch (e: Exception) { if (e is java.net.UnknownHostException) "There is no internet connection" else e.message ?: e.javaClass.simpleName }
            Store.facts("busy" to null, "trouble" to bad?.let { json("id" to id, "text" to it) })
        } finally { one.unlock() }
    }
    fun <T> read(url: String, take: (HttpURLConnection) -> T): T {
        require(url.startsWith("https://")) { "not a safe address" }
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 10_000; c.readTimeout = 30_000; c.setRequestProperty("User-Agent", "TurboSuite-Android")
        try { if (c.responseCode != 200) throw IOException(if (c.responseCode == 403 && "api.github" in url) "GitHub is busy. Try again in an hour." else "The server answered ${c.responseCode}"); return take(c) } finally { c.disconnect() }
    }
    fun text(url: String): String = read(url) { c -> c.inputStream.bufferedReader().use { it.readText() } }
    fun file(id: String, url: String, to: File) = read(url) { c ->
        val all = c.contentLengthLong; var got = 0L; var shown = -1L
        to.parentFile?.mkdirs()
        c.inputStream.use { i -> to.outputStream().use { o ->
            val b = ByteArray(1 shl 16)
            while (true) { val n = i.read(b); if (n < 0) break; o.write(b, 0, n); got += n; if (all > 0 && got * 100 / all != shown) { shown = got * 100 / all; Store.facts("busy" to json("id" to id, "percent" to shown)) } }
        } }
        if (all > 0 && got != all) throw IOException("The download broke off")
    }
    /** A release: made from the installed app (`here`) where that works, which fetches only what changed, else all of it. */
    fun apk(id: String, release: JSONObject, here: String?, to: File) {
        val url = release.getString("url")
        val old = here?.let { runCatching { File(Suite.app.packageManager.getApplicationInfo(it, 0).sourceDir) }.getOrNull() }
        val size = release.optLong("size"); val sum = release.optString("sha256")
        if (old != null && size > 0 && sum.isNotEmpty()) try {
            if (Delta.make(old, url, size, sum, to) { Store.facts("busy" to json("id" to id, "percent" to it)) }) return
        } catch (e: Exception) { android.util.Log.w("TurboSuite", "the whole file instead: ${e.message}") }
        file(id, url, to)
    }
}

/** The speech models, one folder for each: Vosk, which listens along, and for some languages a stronger one that reads the sentence again. */
object Speech {
    fun folder(url: String) = File(Suite.app.filesDir, "speech/" + url.substringAfterLast('/').removeSuffix(".zip").filter { it.isLetterOrDigit() || it in "-._" })
    private fun whole(d: File) = File(d, "ivector").exists() || (File(d, "model.int8.onnx").exists() || File(d, "joiner.int8.onnx").exists()) && File(d, "tokens.txt").exists()
    private val main get() = Store.state.optString("speech")
    private val better get() = Store.state.optString("better")
    /** enough to listen; the stronger one can still be missing */
    fun ready() = main.isNotEmpty() && whole(folder(main))
    fun betterReady() = better.isNotEmpty() && whole(folder(better))
    private fun missing() = !ready() || better.isNotEmpty() && !betterReady()
    fun check() { Phone.permissions(); if (missing() && Store.state.optBoolean("welcomed")) get() else ListenService.match() }
    fun get() = Downloads.start("speech") {
        fetch("speech", main, "")
        Phone.permissions(); Ear.reload(); ListenService.match()
        if (better.isNotEmpty()) fetch("speech", better, Store.state.optString("better_sha256"))
        // only those in use stay: they are large
        folder(main).parentFile?.listFiles()?.filter { it != folder(main) && (better.isEmpty() || it != folder(better)) }?.forEach { it.deleteRecursively() }
        Phone.permissions()
    }
    private fun fetch(id: String, url: String, sum: String) {
        if (whole(folder(url))) return
        val zip = File(Suite.app.cacheDir, "speech.zip"); val half = File(Suite.app.filesDir, "speech/half")
        try {
            Downloads.file(id, url, zip)
            if (sum.isNotEmpty() && sum != sum(zip)) throw IOException("The file is not what it should be")
            half.deleteRecursively(); half.mkdirs()
            ZipInputStream(zip.inputStream().buffered()).use { z ->
                while (true) {
                    val e = z.nextEntry ?: break
                    // everything is in one folder inside the file
                    val f = File(half, e.name.substringAfter('/'))
                    if (!f.canonicalPath.startsWith(half.canonicalPath)) throw IOException("The file is not what it should be")
                    if (e.isDirectory) f.mkdirs() else { f.parentFile?.mkdirs(); f.outputStream().use { z.copyTo(it) } }
                }
            }
            if (!whole(half)) throw IOException("The file is not what it should be")
            folder(url).deleteRecursively()
            if (!half.renameTo(folder(url))) throw IOException("There is no room for it")
        } finally { zip.delete(); half.deleteRecursively() }
    }
    private fun sum(f: File): String { val d = java.security.MessageDigest.getInstance("SHA-256"); f.inputStream().use { i -> val b = ByteArray(1 shl 16); while (true) { val n = i.read(b); if (n < 0) break; d.update(b, 0, n) } }; return d.digest().joinToString("") { "%02x".format(it) } }

    /** A language: its words from this app's repository, then its speech model. */
    fun language(code: String) = Downloads.start("language") {
        if (code != "en") {
            val words = Downloads.text("https://raw.githubusercontent.com/TurboNZL/turbosuite-app/main/packs/$code.json")
            Core.get("pack", "code" to code, "json" to words).text("error")?.let { throw IOException(it) }
        }
        fetch("language", if (code == "en") EN else JSONObject(File(Suite.app.filesDir, "pack-$code.json").readText()).getJSONObject("speech").getString("url"), "")
        Store.set("language", code).join()
    }
    private const val EN = "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip"
}

/** The newest versions of the suite's apps, from their releases on GitHub. */
object Updates {
    private var last = 0L
    /** By itself when the app is opened, at most every six hours and without a word when it fails: it is only for the badges. */
    fun quietly() { val now = android.os.SystemClock.elapsedRealtime(); if (last != 0L && now - last < 6 * 3600_000L) return; last = now; Suite.work.launch { runCatching { ask() }; Store.refresh() } }
    fun check() = Downloads.start("check") { Phone.look(); ask() }
    private fun ask() {
        var first: Exception? = null; var any = false
        for (r in Core.list("repos").each { it }) try {
            val j = JSONObject(Downloads.text("https://api.github.com/repos/TurboNZL/${r.getString("repo")}/releases/latest"))
            Core.get("release", "id" to r.getString("id"), "json" to json("tag_name" to j.optString("tag_name"), "assets" to j.optJSONArray("assets"))); any = true
        } catch (e: Exception) { if (first == null) first = e }
        runCatching { tryouts() }.onFailure { if (first == null && it is Exception) first = it }
        if (!any) first?.let { throw it }
    }
    /** The test builds on offer, and what of them is on the phone. */
    private fun tryouts() {
        val all = JSONArray(Downloads.text("https://api.github.com/repos/TurboNZL/turboui/releases?per_page=60"))
        for (r in Core.list("tryouts", "json" to all).each { it }) runCatching { Core.get("tryout", "release" to r.getJSONObject("release"), "file" to Downloads.text(r.getString("file"))) }
        Phone.tried()
    }
    private fun mayInstall(): Boolean {
        val c = Suite.app
        if (c.packageManager.canRequestPackageInstalls()) return true
        c.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${c.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); Store.notice = "Allow TurboSuite to install apps, then press it again"; return false
    }
    /** hands the file to Android, which asks the user */
    private fun offer(f: File) = Suite.app.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(FileProvider.getUriForFile(Suite.app, "${Suite.app.packageName}.updates", f), "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
    fun tryout(wanted: String) {
        if (!mayInstall()) return
        Downloads.start("tryout:$wanted") {
            val t = Core.get("tryout_apk", "package" to wanted)
            t.text("error")?.let { throw IOException(it) }
            val f = File(Suite.app.cacheDir, "updates/tryout.apk")
            Downloads.file("tryout:$wanted", t.getString("url"), f)
            val got = Phone.signed(Suite.app.packageManager.getPackageArchiveInfo(f.path, PackageManager.GET_SIGNING_CERTIFICATES))
            val here = Phone.signed(runCatching { Suite.app.packageManager.getPackageInfo(wanted, PackageManager.GET_SIGNING_CERTIFICATES) }.getOrNull())
            val said = Core.get("tryout_file", "wanted" to wanted, "package" to (got?.name ?: ""), "code" to (got?.code ?: 0L), "cert" to (got?.cert ?: ""), "here_code" to here?.code, "here_cert" to here?.cert)
            said.text("error")?.let { f.delete(); throw IOException(it) }
            offer(f)
        }
    }
    fun install(id: String) {
        val c = Suite.app
        if (!mayInstall()) return
        Downloads.start("install:$id") {
            val repo = Core.list("repos").each { it }.first { it.getString("id") == id }.getString("repo")
            val r = Core.get("release", "id" to id, "json" to JSONObject(Downloads.text("https://api.github.com/repos/TurboNZL/$repo/releases/latest")))
            r.text("error")?.let { throw IOException(it) }
            val f = File(c.cacheDir, "updates/$id.apk")
            val here = when (id) { "turbosuite" -> c.packageName; "turbodroid-auto" -> Phone.CAR; else -> r.text("package") }
            Downloads.apk("install:$id", r, here, f)
            // only an app of the suite may come out of this, whatever the file says it is
            val name = c.packageManager.getPackageArchiveInfo(f.path, 0)?.packageName
            val ours = Core.list("packages").let { a -> List(a.length()) { a.getString(it) } } + c.packageName + Phone.CAR
            if (name !in ours) { f.delete(); throw IOException("The file is not what it should be") }
            offer(f)
        }
    }
}
