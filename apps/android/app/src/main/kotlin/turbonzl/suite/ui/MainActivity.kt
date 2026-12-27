package turbonzl.suite.ui

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import kotlinx.coroutines.launch
import turbonzl.suite.*

class MainActivity : ComponentActivity() {
    companion object { @Volatile var showing = false; private set }
    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { Suite.work.launch { Phone.permissions(); ListenService.match() } }
    fun allow(permission: String) = ask.launch(permission)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { App(this) }
    }
    override fun onStart() { super.onStart(); showing = true }
    override fun onResume() {
        super.onResume()
        // coming back from Android's settings, or with an app installed since
        Suite.work.launch { Phone.look(); ListenService.match(); Updates.quietly() }
    }
    override fun onStop() { super.onStop(); showing = false }
}
