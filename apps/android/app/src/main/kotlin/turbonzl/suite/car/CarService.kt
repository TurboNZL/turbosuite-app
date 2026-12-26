package turbonzl.suite.car

import android.media.MediaDescription
import android.media.MediaMetadata
import android.media.browse.MediaBrowser.MediaItem
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.service.media.MediaBrowserService
import turbonzl.suite.Ear
import turbonzl.suite.R
import turbonzl.suite.Store

/** TurboDroid Auto: a media app to the car. It has a talk button, and shows what TurboMusic plays when that is connected. */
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
        Ear.listen()
    }
    private val back = Runnable { busy = false; mirror() }

    private fun mirror() {
        if (busy) return
        val s = music.state
        if (!music.connected || s == null) { show("TurboDroid Auto", "Tap talk and ask", PlaybackState.STATE_PAUSED); return }
        session.setMetadata(music.metadata)
        session.setPlaybackState(PlaybackState.Builder(s).setActions(s.actions or BASIC).addCustomAction(button()).build())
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
