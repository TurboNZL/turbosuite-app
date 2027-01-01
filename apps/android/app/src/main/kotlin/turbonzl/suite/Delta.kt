package turbonzl.suite

import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest

/**
 * An update made from what is already installed. An APK is a zip whose table of contents says what every file inside it is,
 * so what has not changed is copied out of the installed APK and only the rest is fetched. The result must be the released
 * file to the byte (its SHA-256), or the caller downloads the whole of it instead. Nothing here is Android's.
 */
object Delta {
    /** smaller files are fetched with their surroundings: asking for them one by one costs more than they are */
    private const val WORTH = 16 * 1024

    private data class Same(val crc: Int, val packed: Long, val size: Long, val method: Short)
    private class Entry(val same: Same, val header: Long)
    private class Copy(val to: Long, val from: Long, val length: Long)
    private fun bad(): Nothing = throw IOException("not a file this can be made from")

    private fun little(b: ByteArray) = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN)
    private fun ByteBuffer.wide(at: Int) = getInt(at).toLong() and 0xffffffffL
    private fun ByteBuffer.word(at: Int) = getShort(at).toInt() and 0xffff

    /** the table of contents of a zip of `length` bytes, read through `at(from, count)` */
    private fun entries(length: Long, at: (Long, Int) -> ByteArray): List<Entry> {
        val tail = minOf(length, 22L + 0xffff).toInt()
        val end = little(at(length - tail, tail))
        val mark = (tail - 22 downTo 0).firstOrNull { end.getInt(it) == 0x06054b50 } ?: bad()
        val count = end.word(mark + 10); val size = end.wide(mark + 12); val start = end.wide(mark + 16)
        if (size > 8_000_000 || start + size > length) bad()
        val d = little(at(start, size.toInt()))
        var p = 0
        return List(count) {
            if (d.getInt(p) != 0x02014b50) bad()
            val e = Entry(Same(d.getInt(p + 16), d.wide(p + 20), d.wide(p + 24), d.getShort(p + 10)), d.wide(p + 42))
            p += 46 + d.word(p + 28) + d.word(p + 30) + d.word(p + 32)
            e
        }
    }

    /** where a file's bytes begin, after its own header */
    private fun data(header: Long, at: (Long, Int) -> ByteArray): Long { val h = little(at(header, 30)); if (h.getInt(0) != 0x04034b50) bad(); return header + 30 + h.word(26) + h.word(28) }

    /**
     * Writes the release at `url` (`length` bytes, `sha256`) to `to` out of `old` and what differs. `percent` is of what has to be
     * fetched. False when too little could be reused to be worth it; throws when it could not be done.
     */
    fun make(old: File, url: String, length: Long, sha256: String, to: File, percent: (Long) -> Unit): Boolean = RandomAccessFile(old, "r").use { here ->
        val local = { from: Long, count: Int -> ByteArray(count).also { here.seek(from); here.readFully(it) } }
        val address = whereIs(url)
        val remote = { from: Long, count: Int -> range(address, from, count.toLong()) { i -> ByteArray(count).also { b -> var got = 0; while (got < count) { val n = i.read(b, got, count - got); if (n < 0) throw IOException("The download broke off"); got += n } } } }
        val had = entries(here.length(), local).filter { it.same.packed >= WORTH }.associateBy { it.same }
        val wanted = entries(length, remote).mapNotNull { n -> had[n.same]?.let { n to it } }
        if (wanted.sumOf { it.first.same.packed } < length / 4) return false
        val copies = wanted.map { (n, o) -> Copy(data(n.header, remote), data(o.header, local), n.same.packed) }.sortedBy { it.to }
        val all = length - copies.sumOf { it.length }
        var got = 0L; var shown = -1L; var done = 0L
        val sum = MessageDigest.getInstance("SHA-256")
        val buffer = ByteArray(1 shl 16)
        to.parentFile?.mkdirs()
        to.outputStream().use { out ->
            fun move(i: InputStream, count: Long, o: OutputStream, fetched: Boolean) {
                var left = count
                while (left > 0) {
                    val n = i.read(buffer, 0, minOf(left, buffer.size.toLong()).toInt())
                    if (n < 0) throw IOException("The download broke off")
                    o.write(buffer, 0, n); sum.update(buffer, 0, n); left -= n
                    if (fetched) { got += n; if (got * 100 / all != shown) { shown = got * 100 / all; percent(shown) } }
                }
            }
            fun fetch(until: Long) { if (until > done) range(address, done, until - done) { move(it, until - done, out, true) }; done = until }
            for (c in copies) {
                if (c.to < done || c.to + c.length > length || c.from + c.length > here.length()) bad()
                fetch(c.to)
                here.seek(c.from)
                move(object : InputStream() { override fun read() = here.read(); override fun read(b: ByteArray, off: Int, len: Int) = here.read(b, off, len) }, c.length, out, false)
                done += c.length
            }
            fetch(length)
        }
        if (sum.digest().joinToString("") { "%02x".format(it) } != sha256.lowercase()) throw IOException("it did not come out as released")
        true
    }

    private fun connect(url: String): HttpURLConnection {
        require(url.startsWith("https://")) { "not a safe address" }
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 10_000; c.readTimeout = 30_000; c.setRequestProperty("User-Agent", "TurboSuite-Android")
        return c
    }

    /** GitHub sends a release's file on to its storage: asked once, not for every piece */
    private fun whereIs(url: String): String {
        val c = connect(url)
        c.instanceFollowRedirects = false; c.requestMethod = "HEAD"
        try { return if (c.responseCode in 300..399) c.getHeaderField("Location") ?: url else url } finally { c.disconnect() }
    }

    /** one piece; the connection is left open for the next one */
    private fun <T> range(url: String, from: Long, count: Long, take: (InputStream) -> T): T {
        val c = connect(url)
        c.setRequestProperty("Range", "bytes=$from-${from + count - 1}")
        if (c.responseCode != 206) { c.disconnect(); throw IOException("The server answered ${c.responseCode}") }
        return c.inputStream.use(take)
    }
}
