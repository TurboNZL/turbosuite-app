package turbonzl.suite.car

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.media.MediaMetadata
import android.media.browse.MediaBrowser
import android.media.session.MediaController
import android.media.session.PlaybackState

/** TurboMusic's own player, seen from here: what it plays, its buttons and its lists. It keeps making the sound. */
class MusicLink(private val context: Context, private val changed: () -> Unit) {
    private var browser: MediaBrowser? = null
    private var controller: MediaController? = null
    private var to = ""
    var root: String? = null; private set
    val connected get() = controller != null && root != null
    val metadata: MediaMetadata? get() = controller?.metadata
    val state: PlaybackState? get() = controller?.playbackState
    val controls: MediaController.TransportControls? get() = controller?.transportControls

    private val callback = object : MediaController.Callback() {
        override fun onMetadataChanged(metadata: MediaMetadata?) = changed()
        override fun onPlaybackStateChanged(state: PlaybackState?) = changed()
        override fun onSessionDestroyed() { close(); changed() }
    }
    /** `target`: the package the user connected, or null for none */
    fun open(target: String?) {
        if (target == null) { if (browser != null) { close(); changed() }; return }
        if (browser != null && to == target) return
        close()
        val s = context.packageManager.queryIntentServices(Intent("android.media.browse.MediaBrowserService").setPackage(target), 0).firstOrNull()?.serviceInfo ?: return
        to = target
        browser = MediaBrowser(context, ComponentName(s.packageName, s.name), object : MediaBrowser.ConnectionCallback() {
            override fun onConnected() { val b = browser ?: return; root = b.root; controller = MediaController(context, b.sessionToken).also { it.registerCallback(callback) }; changed() }
            override fun onConnectionFailed() { close(); changed() }
            override fun onConnectionSuspended() { close(); changed() }
        }, null).also { it.connect() }
    }
    fun close() { controller?.unregisterCallback(callback); controller = null; root = null; browser?.disconnect(); browser = null }

    /** what is in one of its folders; null when it does not say */
    fun children(id: String, done: (List<MediaBrowser.MediaItem>?) -> Unit) {
        val b = browser
        if (b == null || !b.isConnected) { done(null); return }
        b.subscribe(id, object : MediaBrowser.SubscriptionCallback() {
            override fun onChildrenLoaded(id: String, all: MutableList<MediaBrowser.MediaItem>) { b.unsubscribe(id); done(all) }
            override fun onError(id: String) { b.unsubscribe(id); done(null) }
        })
    }
}
