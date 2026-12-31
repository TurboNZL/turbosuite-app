package turbonzl.suite

import android.app.Service
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.*

/** Sharing the car with TurboMusic, as the user chose (docs/PAIRING.md). Only TurboMusic, signed with its own key, is answered. */
object Pairing {
    val MUSIC = listOf("app.turbomusic.android", "app.turbomusic.next")
    private const val KEY = "b7598e490f7ecfbd8ce2419c664ba9bb42604aa5386d71750511bdcadab8a613"
    const val CHANGED = "turbonzl.suite.PAIRING_CHANGED"

    fun mode(): String = Core.get("state").optString("pairing", "off")
    fun music(uid: Int): Boolean {
        val pm = Suite.app.packageManager
        return pm.getPackagesForUid(uid).orEmpty().any { p -> p in MUSIC && Phone.signed(runCatching { pm.getPackageInfo(p, PackageManager.GET_SIGNING_CERTIFICATES) }.getOrNull())?.cert == KEY }
    }
    fun changed() { for (p in MUSIC) Suite.app.sendBroadcast(Intent(CHANGED).setPackage(p)) }
}

/** `content://…pairing`: one row, one column, the mode. */
class PairingProvider : ContentProvider() {
    override fun onCreate() = true
    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, args: Array<out String>?, order: String?): Cursor? {
        if (!Pairing.music(Binder.getCallingUid())) return null
        return MatrixCursor(arrayOf("mode")).apply { addRow(arrayOf(Pairing.mode())) }
    }
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, args: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?) = 0
}

/** The talk button on TurboMusic's screen in the car: message 1 listens for one sentence. */
class PairingService : Service() {
    private val messages = Messenger(Handler(Looper.getMainLooper()) { m ->
        val ok = m.what == 1 && Pairing.music(m.sendingUid) && Pairing.mode() == "inside"
        if (ok) Ear.listen()
        runCatching { m.replyTo?.send(Message.obtain(null, m.what).apply { data = Bundle().apply { putString("json", json("ok" to ok).toString()) } }) }
        true
    })
    override fun onBind(intent: Intent?): IBinder = messages.binder
}
