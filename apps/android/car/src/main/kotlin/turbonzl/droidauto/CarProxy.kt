package turbonzl.droidauto

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.media.MediaMetadata
import android.media.browse.MediaBrowser
import android.media.browse.MediaBrowser.MediaItem
import android.media.session.MediaController
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Bundle
import android.os.IBinder
import android.service.media.MediaBrowserService

/**
 * What the car sees of TurboSuite: its player and lists, passed through. TurboSuite's own service decides everything; nothing is kept here.
 * It is also bound with the capabilities Android Auto gives this app, so that the microphone it allows here reaches TurboSuite.
 */
class CarProxy : MediaBrowserService() {
    private companion object {
        const val TALK = "turbonzl.suite.TALK"
        val SUITE = ComponentName("turbonzl.turbodroidauto.android", "turbonzl.suite.car.CarService")
    }
    private lateinit var session: MediaSession
    private var browser: MediaBrowser? = null
    private var suite: MediaController? = null
    private val controls get() = suite?.transportControls
    /** the lists the car waits for, and the last answer for each one asked about */
    private val waiting = HashMap<String, MutableList<Result<MutableList<MediaItem>>>>()
    private val known = HashMap<String, MutableList<MediaItem>>()
    private val held = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {}
        override fun onServiceDisconnected(name: ComponentName?) {}
    }

    override fun onCreate() {
        super.onCreate()
        session = MediaSession(this, "TurboDroid Auto")
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() { controls?.play() }
            override fun onPause() { controls?.pause() }
            override fun onStop() { controls?.stop() }
            override fun onSkipToNext() { controls?.skipToNext() }
            override fun onSkipToPrevious() { controls?.skipToPrevious() }
            override fun onSeekTo(pos: Long) { controls?.seekTo(pos) }
            override fun onCustomAction(action: String, extras: Bundle?) { controls?.sendCustomAction(action, extras) }
            override fun onPlayFromMediaId(id: String?, extras: Bundle?) { controls?.playFromMediaId(id, extras) }
            override fun onPlayFromSearch(query: String?, extras: Bundle?) { controls?.playFromSearch(query, extras) }
            // the wheel's buttons go as they are: TurboSuite knows what "previous" means beside the talk button
            override fun onMediaButtonEvent(intent: Intent): Boolean {
                @Suppress("DEPRECATION") val key = intent.getParcelableExtra<android.view.KeyEvent>(Intent.EXTRA_KEY_EVENT)
                return key != null && suite?.dispatchMediaButtonEvent(key) == true
            }
        })
        session.isActive = true
        sessionToken = session.sessionToken
        show(null)
        bindService(Intent(SERVICE_INTERFACE).setComponent(SUITE), held, Context.BIND_AUTO_CREATE or Context.BIND_INCLUDE_CAPABILITIES)
        connect()
    }

    private val callback = object : MediaController.Callback() {
        override fun onMetadataChanged(metadata: MediaMetadata?) { session.setMetadata(metadata) }
        override fun onPlaybackStateChanged(state: PlaybackState?) { show(state) }
        override fun onSessionDestroyed() { suite = null; show(null) }
    }

    private fun connect() {
        browser = MediaBrowser(this, SUITE, object : MediaBrowser.ConnectionCallback() {
            override fun onConnected() {
                val b = browser ?: return
                suite = MediaController(this@CarProxy, b.sessionToken).also { it.registerCallback(callback); session.setMetadata(it.metadata); show(it.playbackState) }
                waiting.keys.toList().forEach(::ask)
            }
            override fun onConnectionFailed() { answerAll() }
            override fun onConnectionSuspended() { suite?.unregisterCallback(callback); suite = null; show(null) }
        }, null).also { it.connect() }
    }

    /** TurboSuite's state. A button's picture is looked up in the app that shows it, so only buttons we have a picture for are passed on. */
    private fun show(s: PlaybackState?) {
        val b = PlaybackState.Builder()
        if (s == null) {
            val missing = packageManager.getLaunchIntentForPackage(SUITE.packageName) == null
            if (missing) session.setMetadata(MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, "TurboSuite is not installed").build())
            session.setPlaybackState(b.setState(PlaybackState.STATE_PAUSED, 0, 1f).build())
            return
        }
        b.setState(s.state, s.position, s.playbackSpeed, s.lastPositionUpdateTime).setActions(s.actions)
            .setBufferedPosition(s.bufferedPosition).setActiveQueueItemId(s.activeQueueItemId).setErrorMessage(s.errorMessage).setExtras(s.extras)
        s.customActions.filter { it.action == TALK }.forEach { b.addCustomAction(PlaybackState.CustomAction.Builder(TALK, it.name, R.drawable.ic_mic).build()) }
        session.setPlaybackState(b.build())
    }

    private fun ask(parent: String) {
        val b = browser?.takeIf { it.isConnected } ?: return
        b.unsubscribe(parent)
        b.subscribe(parent, object : MediaBrowser.SubscriptionCallback() {
            override fun onChildrenLoaded(id: String, all: MutableList<MediaItem>) {
                known[id] = all
                val asked = waiting.remove(id)
                // a change nobody is waiting for: tell the car to look again
                if (asked == null) notifyChildrenChanged(id) else asked.forEach { it.sendResult(all) }
            }
            override fun onError(id: String) { waiting.remove(id)?.forEach { it.sendResult(mutableListOf()) } }
        })
    }
    private fun answerAll() { waiting.values.flatten().forEach { it.sendResult(mutableListOf()) }; waiting.clear() }

    override fun onGetRoot(client: String, uid: Int, hints: Bundle?) = BrowserRoot("root", null)
    override fun onLoadChildren(parent: String, result: Result<MutableList<MediaItem>>) {
        known.remove(parent)?.let { result.sendResult(it); return }
        result.detach()
        waiting.getOrPut(parent) { mutableListOf() } += result
        ask(parent)
    }

    override fun onDestroy() {
        answerAll(); suite?.unregisterCallback(callback); browser?.disconnect()
        runCatching { unbindService(held) }
        session.release(); super.onDestroy()
    }
}
