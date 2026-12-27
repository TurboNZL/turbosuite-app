@file:OptIn(ExperimentalLayoutApi::class)

// The window: the page, and along the bottom the places. Every page but the conversation is drawn by Painter.kt from what the core says is on it.
package turbonzl.suite.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import kotlinx.coroutines.delay
import org.json.JSONObject
import turbonzl.kit.*
import turbonzl.suite.*
import turbonzl.suite.R

private val ROOTS = listOf("talk", "apps", "settings")

@Composable
fun App(window: MainActivity) {
    val palettes = remember { readPalettes(window.assets.open("palettes.json").bufferedReader().use { it.readText() }) }
    val s = Store.state
    KitTheme(s.optString("style", "liquid"), s.optString("palette", "red"), s.optBoolean("follow", true), palettes) {
        val behind = rememberLayerBackdrop()
        val menus = remember { Menus() }
        val layers = remember { Layers() }
        val look = LocalLook.current
        val p = LocalPalette.current
        val density = LocalDensity.current
        var at by rememberSaveable { mutableIntStateOf(0) }
        // the pages opened from Apps and Settings, each with its own way back
        val open = rememberSaveable(saver = listSaver({ it.toList() }, { mutableStateListOf(*it.toTypedArray()) })) { mutableStateListOf<String>() }
        val welcomed = s.optBoolean("welcomed")
        val dock = remember(s.optInt("updates"), s.optBoolean("own_update")) { listOf(DockItem(R.drawable.ic_message_circle, "Talk"), DockItem(R.drawable.ic_layout_grid, "Apps", s.optInt("updates")), DockItem(R.drawable.ic_settings, "Settings", if (s.optBoolean("own_update")) 1 else 0)) }
        val page = if (!welcomed) "welcome" else open.lastOrNull() ?: ROOTS[at]
        val attached = !look.glass && !look.grouped
        val typing = WindowInsets.isImeVisible
        var bottom by remember { mutableIntStateOf(0) }
        if (look.glass) LaunchedEffect(Unit) { GlassStage.open() }
        BackHandler(welcomed && (open.isNotEmpty() || at != 0)) { if (open.isNotEmpty()) open.removeAt(open.lastIndex) else at = 0 }
        CompositionLocalProvider(LocalMenus provides menus, LocalLayers provides layers) { Box(Modifier.fillMaxSize().background(p.bg)) {
            Box(Modifier.fillMaxSize().layerBackdrop(behind).wash()) {
                val room = with(density) { WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal).asPaddingValues().let { PaddingValues(start = 14.dp, end = 14.dp, top = it.calculateTopPadding() + 14.dp, bottom = bottom.toDp() + 14.dp) } }
                val kept = rememberSaveableStateHolder()
                AnimatedContent(page to open.size, label = "page", contentKey = { it.first }, transitionSpec = {
                    val right = targetState.second > initialState.second
                    if (targetState.second == initialState.second) fadeIn(spring(stiffness = 900f)) togetherWith fadeOut(spring(stiffness = 1500f))
                    else (slideInHorizontally(spring(dampingRatio = 0.9f, stiffness = 500f)) { if (right) it / 5 else -it / 5 } + fadeIn()) togetherWith fadeOut(spring(stiffness = 1500f))
                }) { (id, _) ->
                    kept.SaveableStateProvider(id) {
                        if (id == "talk") Talk(room) else Page(id, window, palettes, room, back = if (open.isEmpty() || !welcomed) null else ({ open.removeAt(open.lastIndex) })) { open.add(it) }
                    }
                }
            }
            Box(Modifier.fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars.add(WindowInsets(top = 10.dp))).background(Brush.verticalGradient(0f to p.bg.copy(alpha = 0.92f), 0.6f to p.bg.copy(alpha = 0.7f), 1f to p.bg.copy(alpha = 0f))))
            if (look.grouped) Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(with(density) { bottom.toDp() } + 18.dp).background(Brush.verticalGradient(0f to p.bg.copy(alpha = 0f), 0.22f to p.bg, 1f to p.bg)))
            Column(Modifier.align(Alignment.BottomCenter).onSizeChanged { bottom = it.height }.imePadding().then(if (typing || attached) Modifier else Modifier.navigationBarsPadding()).then(if (attached) Modifier else Modifier.padding(start = 12.dp, end = 12.dp, bottom = 8.dp)), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val message = Store.notice
                LaunchedEffect(message) { if (message != null) { delay(5000); Store.notice = null } }
                Box(Modifier.padding(horizontal = if (attached) 8.dp else 0.dp)) { Notice(message, behind, "", null) { Store.notice = null } }
                if (page == "talk") Box(Modifier.padding(horizontal = if (attached) 8.dp else 0.dp)) { AskBar(behind) }
                if (welcomed && !typing) Dock(dock, at, behind) { if (it == at) open.clear() else { open.clear(); at = it } }
            }
            LayerHost(layers, behind)
            MenuHost(menus, behind)
        } }
    }
}

/** What was asked and answered. */
@Composable
private fun Talk(room: PaddingValues) {
    val p = LocalPalette.current
    val lines = Store.chat.each { it }
    val state = rememberLazyListState()
    LaunchedEffect(lines.size, lines.lastOrNull()?.optBoolean("busy"), Ear.partly.isNotEmpty()) { state.animateScrollToItem(0) }
    // built from the lower end up, so that the newest line stays above the field when the keyboard comes; few lines still begin at the top
    LazyColumn(Modifier.fillMaxSize(), state, room, reverseLayout = true, verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.Top)) {
        if (Ear.partly.isNotEmpty()) item("now") { Said(Ear.partly, p.fg.copy(alpha = 0.6f), false) }
        items(lines.asReversed(), key = { it.optLong("id") }) { Line(it) }
        if (lines.isEmpty()) item("blank") {
            val wake = Store.state.optString("wake_phrase").split(' ').joinToString(" ") { w -> w.replaceFirstChar { it.uppercase() } }
            Blank(R.drawable.ic_mic, if (Store.state.optBoolean("wake")) "Say \"$wake\", or tap the microphone" else "Tap the microphone, or type")
        }
        item("head") { Row(verticalAlignment = Alignment.CenterVertically) {
            Text("TurboSuite", Modifier.weight(1f).padding(start = 6.dp), style = MaterialTheme.typography.headlineMedium)
            if (lines.isNotEmpty()) IconKey(R.drawable.ic_trash_2, "Clear the conversation", bare = true) { does("clear", null) }
        } }
    }
}

private val CAR = Color(0xFF1B5FA8)

@Composable
private fun Said(text: String, ink: Color, car: Boolean, press: (() -> Unit)? = null) {
    val p = LocalPalette.current
    val l = LocalLook.current
    val fill = if (car) CAR else if (l.expressive) p.ex.pc else p.accent.copy(alpha = if (p.dark) 0.30f else 0.20f)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
        Row(Modifier.widthIn(max = 320.dp).clip(RoundedCornerShape(minOf(l.card, 22.dp))).background(fill).then(if (press != null) Modifier.clickable(onClickLabel = "Put this right", onClick = press) else Modifier).padding(horizontal = 16.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (car) Glyph(R.drawable.ic_car, "Asked in the car", Modifier.size(17.dp), Color.White)
            Text(text, color = if (car) Color.White else ink, style = MaterialTheme.typography.bodyLarge)
        }
    }
}

@Composable
private fun Line(i: JSONObject) {
    val p = LocalPalette.current
    val by = i.optString("by")
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        var fixing by remember { mutableStateOf(false) }
        i.text("you")?.let { you ->
            Said(you, p.fg, i.optBoolean("car")) { fixing = true }
            if (fixing) {
                var text by remember { mutableStateOf(you) }
                Ask({ fixing = false }, "What did you say?", confirm = { KButton("Do this", strong = true, enabled = text.isNotBlank()) { fixing = false; Assistant.fix(i.optLong("id"), text.trim()) } }) { KField(text, { text = it }, "Your words", single = false) }
            }
        }
        Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            // who answered, beside the answer and never over it
            Box(Modifier.padding(top = 6.dp).size(30.dp).clip(CircleShape).background(p.fg.copy(alpha = 0.08f)), contentAlignment = Alignment.Center) {
                Glyph(if (by == "gemini") R.drawable.ic_sparkles else if (by == "phone") R.drawable.ic_mark else appIcon(by), if (by == "gemini") "Gemini" else i.text("name") ?: "TurboSuite", Modifier.size(17.dp), p.accent)
            }
            Column(Modifier.weight(1f, fill = false).card(RoundedCornerShape(minOf(LocalLook.current.card, 22.dp))).padding(horizontal = 16.dp, vertical = 11.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
                i.text("name")?.let { Small(it) }
                if (i.optBoolean("busy")) Loading(Modifier.size(26.dp)) else Text(i.optString("answer"), style = MaterialTheme.typography.bodyLarge)
            }
        }
    }
}

/** Type or talk. */
@Composable
private fun AskBar(behind: LayerBackdrop) {
    val p = LocalPalette.current
    val l = LocalLook.current
    val keyboard = LocalSoftwareKeyboardController.current
    var text by rememberSaveable { mutableStateOf("") }
    val listening = Ear.doing == Ear.Doing.LISTENING || Ear.doing == Ear.Doing.STARTING && !Store.state.optBoolean("wake")
    fun send() { if (text.isNotBlank()) { Assistant.hear(text, false); text = ""; keyboard?.hide() } }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val beat by rememberInfiniteTransition(label = "mic").animateFloat(1f, 1.10f, infiniteRepeatable(tween(600), RepeatMode.Reverse), label = "beat")
        Box(Modifier.graphicsLayer { val k = if (listening) beat else 1f; scaleX = k; scaleY = k }.size(52.dp).clip(CircleShape).background(if (listening) p.bad else p.accent).clickable(onClickLabel = null) { if (listening) Ear.cancel() else Ear.listen() }.semantics { contentDescription = if (listening) "Stop listening" else "Talk" }, contentAlignment = Alignment.Center) {
            Glyph(if (listening) R.drawable.ic_square else R.drawable.ic_mic, null, Modifier.size(if (listening) 18.dp else 24.dp), p.accentInk)
        }
        val shape = RoundedCornerShape(if (l.glass || l.expressive) 26.dp else minOf(l.control, 26.dp))
        Row(Modifier.weight(1f).heightIn(min = 52.dp).bar(behind, shape).padding(start = 18.dp, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            BasicTextField(text, { text = it }, Modifier.weight(1f).padding(vertical = 14.dp).semantics { contentDescription = "Ask or tell it something" }, textStyle = MaterialTheme.typography.bodyLarge.copy(color = p.fg), cursorBrush = SolidColor(p.accent), maxLines = 4,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send), keyboardActions = KeyboardActions(onSend = { send() }),
                decorationBox = { f -> Box { if (text.isEmpty()) Text(if (listening) "Listening…" else "Ask or tell it something", color = p.muted, style = MaterialTheme.typography.bodyLarge, maxLines = 1); f() } })
            if (text.isNotBlank()) IconKey(R.drawable.ic_arrow_up, "Send", size = 40.dp, on = true) { send() }
        }
    }
}
