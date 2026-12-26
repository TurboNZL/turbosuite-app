package turbonzl.suite

import android.util.Log
import com.k2fsa.sherpa.onnx.*

/**
 * Reads a finished sentence a second time, with a stronger model than the one that listens along (Vosk). That one is quick to follow and spots the wake
 * word; this one understands accents. On two New Zealand voices that neither had met the smaller one made about 40 % fewer mistakes, the larger 60 % (scripts/accent-test).
 */
object Sharp {
    private var reader: OfflineRecognizer? = null
    private var from = ""

    /** Takes about a second, so it is done while somebody is still talking. */
    @Synchronized fun wake() {
        val url = Store.state.optString("better")
        if (!Speech.betterReady()) { if (url.isEmpty()) let() ; return }
        if (reader != null && from == url) return
        let()
        val d = Speech.folder(url)
        reader = try { OfflineRecognizer(null, OfflineRecognizerConfig(modelConfig = 
            if (java.io.File(d, "model.int8.onnx").exists()) OfflineModelConfig(nemo = OfflineNemoEncDecCtcModelConfig(model = "$d/model.int8.onnx"), tokens = "$d/tokens.txt", numThreads = 4)
            else OfflineModelConfig(transducer = OfflineTransducerModelConfig("$d/encoder.int8.onnx", "$d/decoder.int8.onnx", "$d/joiner.int8.onnx"), tokens = "$d/tokens.txt", numThreads = 4, modelType = "nemo_transducer"))) }
            catch (e: Throwable) { Log.e("TurboSuite", "The better model did not open", e); null }
        from = url
    }
    /** null: it is not there, or made nothing of it */
    @Synchronized fun read(sound: FloatArray): String? {
        wake()
        val r = reader ?: return null
        val s = r.createStream()
        return try { s.acceptWaveform(sound, 16_000); r.decode(s); r.getResult(s).text.trim().ifEmpty { null } } catch (e: Throwable) { Log.e("TurboSuite", "Reading again failed", e); null } finally { s.release() }
    }
    @Synchronized fun let() { reader?.release(); reader = null }
}
