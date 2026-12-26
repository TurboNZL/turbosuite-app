package turbonzl.suite

import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import java.util.Locale

/** The voice, and turning other sound down while there is listening or talking. */
object Mouth {
    private val main = Handler(Looper.getMainLooper())
    private val sound = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
    private val manager by lazy { Suite.app.getSystemService(AudioManager::class.java) }
    private val focus by lazy { AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK).setAudioAttributes(sound).setOnAudioFocusChangeListener { }.build() }
    private var held = false
    private var voice: TextToSpeech? = null
    private var ready = false
    private var waiting: (() -> Unit)? = null
    private var after: (() -> Unit)? = null
    private var count = 0
    @Volatile var talking = false; private set

    /** Other sound goes down. It comes back at `release`, or by itself if something went wrong. */
    fun duck() = main.post {
        main.removeCallbacks(letGo); main.postDelayed(letGo, 45_000)
        if (!held && Store.state.optBoolean("duck", true)) held = manager.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
    }
    private val letGo = Runnable { if (held) { held = false; manager.abandonAudioFocusRequest(focus) } }
    fun release() { main.removeCallbacks(letGo); main.post(letGo) }

    fun say(text: String, then: () -> Unit = {}) = main.post {
        if (text.isBlank()) { release(); return@post }
        val go = {
            val v = voice!!
            v.language = Locale.forLanguageTag(Store.state.optString("locale", "en-US"))
            duck(); talking = true; after = then
            val id = "${++count}"
            if (v.speak(text, TextToSpeech.QUEUE_FLUSH, Bundle(), id) != TextToSpeech.SUCCESS) over(id)
        }
        if (ready) go() else {
            waiting = go
            if (voice == null) voice = TextToSpeech(Suite.app) { status -> main.post {
                if (status == TextToSpeech.SUCCESS) { ready = true; voice?.setAudioAttributes(sound); voice?.setOnUtteranceProgressListener(listener); waiting?.invoke() }
                else { voice = null; Store.notice = "This phone has no voice to speak with. Install one in Android's text-to-speech settings."; release() }
                waiting = null
            } }
        }
    }
    fun hush() = main.post { after = null; voice?.stop(); talking = false; release() }

    private fun over(id: String) = main.post { if (id == "$count" && talking) { talking = false; release(); after.also { after = null }?.invoke() } }
    private val listener = object : UtteranceProgressListener() {
        override fun onStart(id: String) {}
        override fun onDone(id: String) { over(id) }
        @Deprecated("the older way") override fun onError(id: String) { over(id) }
        override fun onError(id: String, code: Int) { over(id) }
    }
}
