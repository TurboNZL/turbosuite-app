package turbonzl.suite

import android.Manifest
import android.app.*
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.util.Log
import turbonzl.suite.ui.MainActivity

/** Keeps the wake word going while the app is not on the screen. Android shows its notification, and only lets it start while the app is open. */
class ListenService : Service() {
    companion object {
        private const val CHANNEL = "listening"
        const val TALK = "turbonzl.suite.TALK"
        const val STOP = "turbonzl.suite.STOP"
        @Volatile private var here = false
        /** Starts or stops it, as the settings say. */
        fun match() {
            val c = Suite.app
            val want = Store.state.optBoolean("wake") && Store.state.optBoolean("welcomed") && Speech.ready() && Phone.allowed(Manifest.permission.RECORD_AUDIO)
            if (!want) { Ear.waitForWake(false); c.stopService(Intent(c, ListenService::class.java)) }
            else if (!here && MainActivity.showing) try { c.startForegroundService(Intent(c, ListenService::class.java)) } catch (e: Exception) { Log.w("TurboSuite", "Not allowed to listen now", e) }
        }
    }
    override fun onBind(intent: Intent?): IBinder? = null
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == TALK) { Ear.listen(); return START_NOT_STICKY }
        // Until the app is next opened: the setting stays as it is.
        if (intent?.action == STOP) { Ear.cancel(); Ear.waitForWake(false); stopSelf(); return START_NOT_STICKY }
        val m = getSystemService(NotificationManager::class.java)
        m.createNotificationChannel(NotificationChannel(CHANNEL, "Listening for the wake word", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val talk = PendingIntent.getService(this, 1, Intent(this, ListenService::class.java).setAction(TALK), PendingIntent.FLAG_IMMUTABLE)
        val off = PendingIntent.getService(this, 2, Intent(this, ListenService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_mark).setContentTitle("Listening for \"${Store.state.optString("wake_phrase").replaceFirstChar { it.uppercase() }}\"").setContentText("On this phone only").setContentIntent(open)
            .addAction(Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, R.drawable.ic_mic), "Talk", talk).build())
            .addAction(Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, R.drawable.ic_square), "Stop", off).build()).setOngoing(true).build()
        try { startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE); here = true; Ear.waitForWake(true) }
        catch (e: Exception) { Log.w("TurboSuite", "Not allowed to listen now", e); stopSelf() }
        return START_NOT_STICKY
    }
    override fun onDestroy() { here = false; Ear.waitForWake(false) }
}
