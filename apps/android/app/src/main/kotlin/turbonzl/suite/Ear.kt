package turbonzl.suite

import android.Manifest
import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaRecorder
import android.media.ToneGenerator
import android.os.Process
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONArray
import org.json.JSONObject
import org.vosk.Model
import org.vosk.Recognizer

/**
 * The microphone, on a thread of its own. It waits for the wake word, or takes one sentence, and hands that to the assistant. All of it happens on the
 * phone. The wake word needs no model of its own: the recogniser may only choose between it, words that sound a little like it, and "something else".
 */
object Ear {
    enum class Doing { OFF, STARTING, WAITING, LISTENING }
    var doing by mutableStateOf(Doing.OFF); private set
    /** what has been understood of the sentence so far */
    var partly by mutableStateOf(""); private set

    private const val RATE = 16_000
    private const val PIECE = 1600 // a tenth of a second
    @Volatile private var wake = false
    @Volatile private var ask = false
    @Volatile private var stop = false
    @Volatile private var fresh = false
    private var thread: Thread? = null
    private var model: Model? = null
    private var from = ""

    /** Wait for the wake word from now on, or no longer. */
    fun waitForWake(on: Boolean) { wake = on; if (on) begin() }
    /** Take one sentence now. */
    fun listen() {
        if (!Phone.allowed(Manifest.permission.RECORD_AUDIO)) { Store.notice = "TurboSuite may not use the microphone yet"; return }
        if (!Speech.ready()) { Store.notice = "The speech download is not there yet. It is under Listening in the settings."; return }
        Mouth.hush(); stop = false; ask = true; begin()
    }
    fun cancel() { ask = false; stop = true }
    /** another language or model */
    fun reload() { fresh = true; begin() }

    @Synchronized private fun begin() {
        if (thread != null || !(wake || ask) || !Phone.allowed(Manifest.permission.RECORD_AUDIO) || !Speech.ready()) return
        thread = Thread({ Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO); try { run() } catch (e: Throwable) { Log.e("TurboSuite", "Listening broke off", e); ask = false; Store.notice = "Listening stopped: ${e.message ?: e.javaClass.simpleName}" } finally { over() } }, "ear").also { it.start() }
    }
    private fun over() { synchronized(this) { thread = null }; doing = Doing.OFF; partly = ""; if (ask) begin() }

    @SuppressLint("MissingPermission") // begin() looked
    private fun run() {
        doing = Doing.STARTING
        val url = Store.state.optString("speech")
        if (model == null || from != url) { model?.close(); model = null; model = Model(Speech.folder(url).path); from = url }
        fresh = false
        val words = Store.state.list("wake_words"); val phrase = Store.state.optString("wake_phrase")
        val size = maxOf(AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), PIECE * 2 * 8)
        val mic = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, size)
        check(mic.state == AudioRecord.STATE_INITIALIZED) { "the microphone is not free" }
        val waiter = Recognizer(model, RATE.toFloat(), words.toString()).apply { setWords(true) }
        val free = Recognizer(model, RATE.toFloat())
        val piece = ShortArray(PIECE)
        val last = ArrayDeque<ShortArray>() // the last half second: a sentence said in one breath with the wake word goes on in it
        val whole = ArrayList<ShortArray>() // the sentence as sound, for the second reading
        var hits = 0; var quiet = 0; var taking = false; var skip = 0
        fun take(carry: Boolean) {
            taking = true; ask = false; quiet = 0; partly = ""; doing = Doing.LISTENING; free.reset(); Mouth.hush(); Mouth.duck()
            Thread(Sharp::wake).start(); whole.clear()
            if (carry) for (p in last) { free.acceptWaveForm(p, p.size); whole += p } else { beep(); skip = 2 }
        }
        fun rest() { taking = false; partly = ""; hits = 0; waiter.reset(); doing = if (wake) Doing.WAITING else Doing.OFF }
        try {
            mic.startRecording()
            doing = Doing.WAITING
            while ((wake || ask || taking) && !fresh) {
                val n = if (BuildConfig.DEBUG) pretend(piece) ?: mic.read(piece, 0, PIECE) else mic.read(piece, 0, PIECE)
                if (n <= 0) { check(n == 0) { "the microphone was taken away" }; continue }
                val gain = Store.state.optDouble("gain", 1.0)
                if (gain > 1.01) for (i in 0 until n) piece[i] = (piece[i] * gain).toInt().coerceIn(-32768, 32767).toShort()
                if (stop) { stop = false; if (taking) { Mouth.release(); rest() }; continue }
                if (taking) {
                    if (skip > 0) { skip--; continue } // our own beep
                    whole += piece.copyOf(n)
                    val done = free.acceptWaveForm(piece, n)
                    val text = JSONObject(if (done) free.result else free.partialResult).optString(if (done) "text" else "partial")
                    quiet = if (text.isBlank()) quiet + 1 else 0
                    if (done && text.isNotBlank()) {
                        val sound = FloatArray(whole.sumOf { it.size }); var at = 0
                        for (w in whole) for (x in w) sound[at++] = x / 32768f
                        val at0 = android.os.SystemClock.elapsedRealtime()
                        val best = Sharp.read(sound) ?: text
                        if (BuildConfig.DEBUG) Log.i("TurboSuite", "heard \"$text\", read again as \"$best\" in ${android.os.SystemClock.elapsedRealtime() - at0} ms")
                        rest(); Assistant.hear(clean(best, phrase), true)
                    }
                    else if (quiet > 60) { Mouth.release(); rest() }
                    else if (text != partly) partly = text
                    continue
                }
                last.addLast(piece.copyOf(n)); if (last.size > 4) last.removeFirst()
                if (ask) { take(false); continue }
                if (Mouth.talking) { hits = 0; waiter.reset(); continue } // it would hear itself
                val done = waiter.acceptWaveForm(piece, n)
                var r = JSONObject(if (done) waiter.result else waiter.partialResult)
                val there = if (done) phrase in r.optString("text") else r.optString("partial").endsWith(phrase)
                hits = if (there) hits + 1 else 0
                if (hits >= NEED || (done && there)) {
                    // a guess can still change: asked for its last word, it also says how sure it is of each one
                    if (!done) r = JSONObject(waiter.finalResult)
                    if (sure(r, phrase)) take(true) else { hits = 0; waiter.reset() }
                }
            }
        } finally {
            runCatching { mic.stop() }; mic.release(); waiter.close(); free.close()
        }
    }
    /** how many tenths of a second the wake word has to stay the best guess (measured: scripts/wake-test) */
    private const val NEED = 3
    private const val SURE = 0.6
    private fun sure(r: JSONObject, phrase: String): Boolean {
        val said = r.list("result").each { it.optString("word") to it.optDouble("conf") }
        val w = phrase.split(' ')
        return said.windowed(w.size).any { part -> part.map { it.first } == w && part.all { it.second >= SURE } }
    }

    private var tape: java.io.InputStream? = null
    /** An emulator has no voice in front of it: a test build hears `test.pcm` in its own folder instead, once, at the speed of speech. */
    private fun pretend(piece: ShortArray): Int? {
        val f = java.io.File(Suite.app.filesDir, "test.pcm")
        if (tape == null) { if (!f.exists()) return null; tape = f.readBytes().inputStream(); f.delete() }
        val b = ByteArray(PIECE * 2); val n = tape!!.read(b)
        Thread.sleep(95)
        if (n < 2) { tape = null; return null }
        java.nio.ByteBuffer.wrap(b, 0, n).order(java.nio.ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(piece, 0, n / 2)
        return n / 2
    }

    /** the end of the wake word can still be in the sentence */
    private fun clean(text: String, phrase: String): String = text.replaceFirst(Regex("^\\W*(?:${phrase.split(' ').dropLast(1).joinToString("") { Regex.escape(it) + "\\W+" }})?${Regex.escape(phrase.substringAfterLast(' '))}\\b\\W+", RegexOption.IGNORE_CASE), "")
    private fun beep() { runCatching { val t = ToneGenerator(AudioManager.STREAM_MUSIC, 60); t.startTone(ToneGenerator.TONE_PROP_BEEP, 120); android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ t.release() }, 300) } }
}
