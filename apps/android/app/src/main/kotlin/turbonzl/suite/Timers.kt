package turbonzl.suite

import android.app.*
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.RingtoneManager
import kotlinx.coroutines.launch
import turbonzl.suite.ui.MainActivity

/** The next timer rings through Android's alarm clock, so it comes when the app is not running too. */
object Timers {
    fun set() {
        val c = Suite.app
        val m = c.getSystemService(AlarmManager::class.java)
        val ring = PendingIntent.getBroadcast(c, 0, Intent(c, TimerReceiver::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val all = Store.state.list("timers")
        if (all.length() == 0) { m.cancel(ring); return }
        val open = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        try { m.setAlarmClock(AlarmManager.AlarmClockInfo(all.getLong(0) * 1000, open), ring) } catch (_: SecurityException) { m.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, all.getLong(0) * 1000, ring) }
    }
}
class TimerReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        val more = goAsync()
        Suite.work.launch { try {
            val say = Core.get("timer_done", "now" to System.currentTimeMillis() / 1000).text("say")
            Store.refresh(); Timers.set()
            if (say != null) {
                val m = c.getSystemService(NotificationManager::class.java)
                m.createNotificationChannel(NotificationChannel("timers", "Timers", NotificationManager.IMPORTANCE_HIGH).apply { setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM), AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()); enableVibration(true) })
                m.notify(2, Notification.Builder(c, "timers").setSmallIcon(R.drawable.ic_mark).setContentTitle(say).setCategory(Notification.CATEGORY_ALARM).setAutoCancel(true).setContentIntent(PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)).build())
                Mouth.say(say)
            }
        } finally { more.finish() } }
    }
}
