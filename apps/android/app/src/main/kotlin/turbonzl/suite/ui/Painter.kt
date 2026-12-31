// Draws a page from the core's list of parts (native/core/src/screens.rs). It knows how each kind of part looks and nothing about what a page is for.
package turbonzl.suite.ui

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import turbonzl.kit.*
import turbonzl.suite.*
import turbonzl.suite.R

@Composable
fun Page(id: String, window: MainActivity, palettes: List<Palette>, room: PaddingValues, back: (() -> Unit)?, go: (String) -> Unit) {
    var page by remember(id) { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(id, Store.turn) { page = withContext(Dispatchers.IO) { Core.get("screen", "id" to id) } }
    val now = page ?: return
    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(room), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (back != null) IconKey(R.drawable.ic_chevron_left, "Back", bare = true, onClick = back)
            Text(now.optString("title"), Modifier.padding(start = if (back == null) 6.dp else 0.dp), style = MaterialTheme.typography.headlineMedium)
        }
        for ((i, s) in now.list("sections").each { it }.withIndex()) key(i) {
            val rows = s.list("rows").each { it }
            val draw: @Composable ColumnScope.() -> Unit = { for ((j, r) in rows.withIndex()) key(r.optString("id").ifEmpty { "$j" }) { Part(r, window, palettes, go) } }
            s.text("title")?.let { Section(it, draw) } ?: Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp), content = draw)
        }
    }
}

@Composable
private fun ColumnScope.Part(r: JSONObject, window: MainActivity, palettes: List<Palette>, go: (String) -> Unit) {
    val p = LocalPalette.current
    val id = r.optString("id"); val label = r.optString("label")
    when (r.optString("kind")) {
        "toggle" -> Column { Toggle(label, r.optBoolean("on")) { Store.set(id, it) }; r.text("note")?.let { Small(it) } }
        "text" -> Field(id, label, r.optString("value"), false)
        "secret" -> Field(id, label, r.optString("value"), true)
        "pick" -> { val all = r.list("options").each { it.optString("id") to it.optString("label") }; Pick(label, all, all.firstOrNull { it.first == r.optString("value") } ?: all.first(), { it.second }, { null }) { does(id, it.first, window) } }
        "level" -> {
            val from = r.optDouble("from").toFloat(); val wide = r.optDouble("to").toFloat() - from
            var v by remember(r.optDouble("value")) { mutableFloatStateOf((r.optDouble("value").toFloat() - from) / wide) }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(label, style = MaterialTheme.typography.bodyMedium)
                Level(v, { v = it }, { v = it; Store.set(id, (from + it * wide).toDouble()) }, Modifier.weight(1f), steps = r.optInt("steps", 20))
                Text(r.optString("text"), Modifier.width(44.dp), style = MaterialTheme.typography.bodyMedium)
            }
        }
        "button" -> KButton(label, Modifier.fillMaxWidth(), strong = r.optBoolean("strong")) { does(id, null, window) }
        "note" -> Small(label, if (r.optBoolean("bad")) p.bad else p.muted)
        "say" -> Column { Text("“$label”", style = MaterialTheme.typography.bodyMedium); r.text("note")?.let { Small(it) } }
        "link" -> Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 16.dp))).clickable { go(id) }.padding(horizontal = 6.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            val own = r.text("package")?.let { rememberAppIcon(it) }
            if (own != null) Image(own, null, Modifier.size(38.dp).clip(RoundedCornerShape(10.dp))) else Glyph(appIcon(r.optString("icon")), null, Modifier.size(24.dp), p.accent)
            Column(Modifier.weight(1f)) { Text(label, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium); r.text("note")?.let { Small(it) } }
            r.text("badge")?.let { Text(it, Modifier.clip(RoundedCornerShape(100.dp)).background(p.accent).padding(horizontal = 9.dp, vertical = 3.dp), color = p.accentInk, style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.SemiBold) }
            Glyph(R.drawable.ic_chevron_right, null, Modifier.size(18.dp), p.muted)
        }
        "look" -> AppearancePanel(r.optString("style"), r.optString("palette"), r.optBoolean("follow"), palettes, PreviewWords("Ask or tell it something", "Talk", "TurboSuite", listOf("Play Like That" to "Playing Like That", "Add milk to my tasks" to "Added milk"), listOf("Connect", "Open")), { Store.set("style", it) }, { Store.set("palette", it) }, { Store.set("follow", it) })
        else -> error("no such part: ${r.optString("kind")}")
    }
}

/** Kept when the field is left or Done is pressed, not at every letter. */
@Composable
private fun Field(id: String, label: String, value: String, secret: Boolean) {
    var text by remember(value) { mutableStateOf(value) }
    var here by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    val done = { if (text.trim() != value) does(id, text.trim()) }
    KField(text, { text = it }, label, Modifier.onFocusChanged { if (here && !it.isFocused) done(); here = it.isFocused }, hide = if (secret && !here) PasswordVisualTransformation() else VisualTransformation.None,
        keys = KeyboardOptions(autoCorrectEnabled = !secret, keyboardType = if (secret) KeyboardType.Password else KeyboardType.Text, imeAction = ImeAction.Done), actions = KeyboardActions(onDone = { focus.clearFocus() }))
}

@Composable
private fun rememberAppIcon(name: String) = LocalContext.current.let { c -> remember(name) { runCatching { c.packageManager.getApplicationIcon(name).toBitmap(114, 114).asImageBitmap() }.getOrNull() } }

/** Names from the core: its sections and the suite's apps. */
fun appIcon(name: String) = when (name) {
    "mic" -> R.drawable.ic_mic; "sparkles" -> R.drawable.ic_sparkles; "house" -> R.drawable.ic_house; "car" -> R.drawable.ic_car; "palette" -> R.drawable.ic_palette; "shield" -> R.drawable.ic_shield; "info" -> R.drawable.ic_info
    "music" -> R.drawable.ic_music; "keep" -> R.drawable.ic_notebook_pen; "pantry" -> R.drawable.ic_shopping_basket; "viewer" -> R.drawable.ic_circle_play; "cut" -> R.drawable.ic_scissors; "box" -> R.drawable.ic_app_window; "docs" -> R.drawable.ic_notebook_pen; "chat" -> R.drawable.ic_blocks
    else -> R.drawable.ic_blocks
}

/** What a button, or a part whose id begins with `do:`, asks of the phone. Anything else is a setting. */
fun does(what: String, value: String?, window: MainActivity? = null) {
    fun screen(action: String, own: Boolean = true) { runCatching { window?.startActivity(if (own) Intent(action, Uri.parse("package:${window.packageName}")) else Intent(action)) }.onFailure { Store.notice = "This phone has no such screen" } }
    when {
        what == "do:language" -> value?.let { Speech.language(it) }
        what == "do:home" -> Suite.work.launch { Places.setHome(value.orEmpty()) }
        what == "speech" -> Speech.get()
        what == "clear" -> Suite.work.launch { Core.get("clear"); Store.refresh() }
        what == "welcomed" -> { Store.set("welcomed", true) }
        what == "check" -> Updates.check()
        what == "allow:mic" -> window?.let { w -> if (w.shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO) || !asked) { asked = true; w.allow(Manifest.permission.RECORD_AUDIO) } else screen(Settings.ACTION_APPLICATION_DETAILS_SETTINGS) }
        what == "allow:notify" -> window?.allow("android.permission.POST_NOTIFICATIONS")
        what == "allow:overlay" -> screen(Settings.ACTION_MANAGE_OVERLAY_PERMISSION)
        what == "allow:battery" -> screen(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS)
        what.startsWith("install:") -> Updates.install(what.removePrefix("install:"))
        what.startsWith("tryout:") -> Updates.tryout(what.removePrefix("tryout:"))
        // only the suite's own project pages
        what.startsWith("web:https://github.com/TurboNZL/") -> window?.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(what.removePrefix("web:"))))
        what.startsWith("open:") -> window?.packageManager?.getLaunchIntentForPackage(what.removePrefix("open:"))?.let(window::startActivity)
        else -> Store.set(what, value)
    }
}
/** Android stops asking after two refusals; from then on only its settings can change it */
private var asked = false
