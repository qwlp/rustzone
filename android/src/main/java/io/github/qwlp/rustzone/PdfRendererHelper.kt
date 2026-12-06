package io.github.qwlp.rustzone

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Native Android PDF inspection and rasterization using [PdfRenderer].
 *
 * Avoids cross-compiling MuPDF C/C++ for Android while still supporting both native PDFs and
 * Office documents converted to PDF in-process by WordCraft / DeckCraft.
 */
object PdfRendererHelper {

    fun inspectAspects(path: String): FloatArray? {
        val file = File(path)
        if (!file.isFile) return null
        return try {
            ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { pfd ->
                PdfRenderer(pfd).use { renderer ->
                    val count = renderer.pageCount
                    val aspects = FloatArray(count)
                    for (i in 0 until count) {
                        renderer.openPage(i).use { page ->
                            val w = page.width.coerceAtLeast(1).toFloat()
                            val h = page.height.coerceAtLeast(1).toFloat()
                            aspects[i] = (h / w).coerceIn(0.35f, 2.5f)
                        }
                    }
                    aspects
                }
            }
        } catch (_: Throwable) {
            null
        }
    }

    /**
     * Renders [pageIndex] at [targetWidthPx] into a byte array prefixed by two 32-bit little-endian
     * integers `(width, height)` followed by tight RGBA8888 pixel bytes.
     */
    fun renderPage(path: String, pageIndex: Int, targetWidthPx: Int): ByteArray? {
        val file = File(path)
        if (!file.isFile) return null
        return try {
            ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { pfd ->
                PdfRenderer(pfd).use { renderer ->
                    if (pageIndex < 0 || pageIndex >= renderer.pageCount) return null
                    renderer.openPage(pageIndex).use { page ->
                        val srcW = page.width.coerceAtLeast(1)
                        val srcH = page.height.coerceAtLeast(1)
                        val dstW = targetWidthPx.coerceIn(128, 2400)
                        val dstH = ((dstW.toLong() * srcH.toLong()) / srcW.toLong())
                            .toInt()
                            .coerceIn(128, 4096)

                        val bitmap = Bitmap.createBitmap(dstW, dstH, Bitmap.Config.ARGB_8888)
                        try {
                            bitmap.eraseColor(Color.WHITE)
                            page.render(
                                bitmap,
                                null,
                                null,
                                PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY,
                            )

                            val pixelBytes = dstW * dstH * 4
                            val out = ByteArray(8 + pixelBytes)
                            ByteBuffer.wrap(out, 0, 8)
                                .order(ByteOrder.LITTLE_ENDIAN)
                                .putInt(dstW)
                                .putInt(dstH)

                            val pixelBuf = ByteBuffer.wrap(out, 8, pixelBytes)
                            bitmap.copyPixelsToBuffer(pixelBuf)
                            out
                        } finally {
                            bitmap.recycle()
                        }
                    }
                }
            }
        } catch (_: Throwable) {
            null
        }
    }
}
