package turbonzl.suite.car

import android.content.Intent
import android.media.MediaDescription
import android.media.MediaMetadata
import android.media.browse.MediaBrowser.MediaItem
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.service.media.MediaBrowserService
import android.view.KeyEvent
import turbonzl.suite.BuildConfig
import turbonzl.suite.Ear
import turbonzl.suite.R
import turbonzl.suite.Store

/**
 * What the car shows: a player with a talk button, and what TurboMusic plays when that is connected. Android Auto does not see this service;
 * it sees the TurboDroid Auto app (apps/android/car), which passes this through and is the only one allowed to bind here.
 */
class CarService : MediaBrowserService() {
    private companion object { const val TALK = "turbonzl.suite.TALK"; const val LISTEN = "listen"; const val MUSIC = "tm:" /* their own ids follow it */ }
    private lateinit var session: MediaSession
    private lateinit var music: MusicLink
    private val main = Handler(Looper.getMainLooper())
    private var busy = false

    override fun onCreate() {
        super.onCreate()
        session = MediaSession(this, "TurboDroid Auto")
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() { if (music.connected) music.controls?.play() else talk() }
            override fun onPause() { if (music.connected) music.controls?.pause() else Ear.cancel() }
            override fun onSkipToNext() { music.controls?.skipToNext() }
            override fun onSkipToPrevious() { music.controls?.skipToPrevious() }
            override fun onSeekTo(pos: Long) { music.controls?.seekTo(pos) }
            // Talk has the previous button's place on screen (see `state`); the wheel's previous still goes back
            override fun onMediaButtonEvent(intent: Intent): Boolean {
                @Suppress("DEPRECATION") val key = intent.getParcelableExtra<KeyEvent>(Intent.EXTRA_KEY_EVENT)
                if (key?.keyCode != KeyEvent.KEYCODE_MEDIA_PREVIOUS || !music.connected) return super.onMediaButtonEvent(intent)
                if (key.action == KeyEvent.ACTION_DOWN) music.controls?.skipToPrevious()
                return true
            }
            override fun onStop() { music.controls?.stop() }
            override fun onCustomAction(action: String, extras: Bundle?) { if (action == TALK) talk() }
            override fun onPlayFromMediaId(id: String?, extras: Bundle?) { if (id != null && id.startsWith(MUSIC) && music.connected) music.controls?.playFromMediaId(id.removePrefix(MUSIC), extras) else talk() }
            override fun onPlayFromSearch(query: String?, extras: Bundle?) { if (music.connected && query.isNullOrBlank()) music.controls?.play() }
        }, main)
        music = MusicLink(this) { main.post { mirror(); notifyChildrenChanged("root") } }
        session.isActive = true
        mirror()
        sessionToken = session.sessionToken
        link()
    }
    /** only when the user connected TurboMusic; looked at again each time the car opens the list */
    private fun link() = music.open(Store.state.optString("music").takeIf { !Store.state.isNull("music") && it.isNotEmpty() })
    override fun onDestroy() { main.removeCallbacksAndMessages(null); music.close(); session.release(); super.onDestroy() }

    private fun talk() {
        // the car waits for something that plays, and shows an error when nothing comes
        busy = true
        show("TurboSuite", "Listening…", PlaybackState.STATE_PLAYING)
        main.removeCallbacks(back); main.postDelayed(back, 9000)
        if (BuildConfig.DEBUG && java.io.File(filesDir, "test.car").exists()) hearsTheCar()
        Ear.listen()
    }
    /** The car test: says whether Android would give this app the sound of the microphone, asked for from behind the car's app. */
    @android.annotation.SuppressLint("MissingPermission")
    private fun hearsTheCar() = Thread {
        runCatching {
            val mic = android.media.AudioRecord(android.media.MediaRecorder.AudioSource.VOICE_RECOGNITION, 16000, android.media.AudioFormat.CHANNEL_IN_MONO, android.media.AudioFormat.ENCODING_PCM_16BIT, 32000)
            mic.startRecording(); mic.read(ShortArray(8000), 0, 8000)
            android.util.Log.i("TurboSuite", "mic in the car: silenced=${mic.activeRecordingConfiguration?.isClientSilenced}")
            mic.stop(); mic.release()
        }.onFailure { android.util.Log.i("TurboSuite", "mic in the car: $it") }
    }.start()
    private val back = Runnable { busy = false; mirror() }

    private fun mirror() {
        if (busy) return
        if (BuildConfig.DEBUG && pretend()) return
        val s = music.state
        if (!music.connected || s == null) { show("TurboDroid Auto", "Tap talk and ask", PlaybackState.STATE_PAUSED); return }
        session.setMetadata(music.metadata)
        session.setPlaybackState(state(s))
    }
    /**
     * TurboMusic's state with our talk button. In the car's map view there are only three buttons, and an app's own button gets one only
     * where previous or next is not offered: so previous is not offered, and Talk, put first, takes its place beside play and next.
     */
    private fun state(s: PlaybackState): PlaybackState {
        val b = PlaybackState.Builder().setState(s.state, s.position, s.playbackSpeed, s.lastPositionUpdateTime)
            .setActions((s.actions or BASIC) and PlaybackState.ACTION_SKIP_TO_PREVIOUS.inv())
            .setBufferedPosition(s.bufferedPosition).setActiveQueueItemId(s.activeQueueItemId).setErrorMessage(s.errorMessage).setExtras(s.extras)
            .addCustomAction(button())
        s.customActions.forEach(b::addCustomAction)
        return b.build()
    }
    /** The car test has no music library to play: a test build shows a song as TurboMusic would while `test.car` is in its folder;
     *  holding "raw" it is shown untouched, to see what the change to the buttons changes. */
    private fun pretend(): Boolean {
        val f = java.io.File(filesDir, "test.car")
        if (!f.exists()) return false
        val s = PlaybackState.Builder().setState(PlaybackState.STATE_PLAYING, 0, 1f)
            .setActions(BASIC or PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS)
        session.setMetadata(MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, "Test song").putString(MediaMetadata.METADATA_KEY_ARTIST, "Test artist").putLong(MediaMetadata.METADATA_KEY_DURATION, 200000).build())
        session.setPlaybackState(if (f.readText().trim() == "raw") s.addCustomAction(button()).build() else state(s.build()))
        return true
    }
    private fun show(title: String, sub: String, state: Int) {
        session.setMetadata(MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_MEDIA_ID, LISTEN).putString(MediaMetadata.METADATA_KEY_TITLE, title).putString(MediaMetadata.METADATA_KEY_ARTIST, sub).build())
        session.setPlaybackState(PlaybackState.Builder().setActions(BASIC).setState(state, 0, 1f).addCustomAction(button()).build())
    }
    private val BASIC = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_FROM_MEDIA_ID
    private fun button() = PlaybackState.CustomAction.Builder(TALK, "Talk", R.drawable.ic_mic).build()

    override fun onGetRoot(client: String, uid: Int, hints: Bundle?) = BrowserRoot("root", null)
    override fun onLoadChildren(parent: String, result: Result<MutableList<MediaItem>>) {
        // the list also shows what is playing to whoever asks, but never anything of the user's own notes or questions
        if (parent.startsWith(MUSIC)) {
            result.detach()
            music.children(parent.removePrefix(MUSIC).ifEmpty { music.root ?: "" }) { all -> result.sendResult(all.orEmpty().map(::ours).toMutableList()) }
            return
        }
        link()
        val list = mutableListOf(MediaItem(MediaDescription.Builder().setMediaId(LISTEN).setTitle("Talk").setSubtitle("Ask for a song, a place or anything else").build(), MediaItem.FLAG_PLAYABLE))
        if (music.connected) list += MediaItem(MediaDescription.Builder().setMediaId(MUSIC).setTitle("Music").setSubtitle("TurboMusic").build(), MediaItem.FLAG_BROWSABLE)
        result.sendResult(list)
    }
    private fun ours(i: MediaItem): MediaItem { val d = i.description; return MediaItem(MediaDescription.Builder().setMediaId(MUSIC + d.mediaId).setTitle(d.title).setSubtitle(d.subtitle).setDescription(d.description).setIconUri(d.iconUri).setIconBitmap(d.iconBitmap).setExtras(d.extras).build(), i.flags) }
}
