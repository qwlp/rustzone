package io.github.qwlp.rustzone

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.webkit.MimeTypeMap
import java.io.File
import java.lang.ref.WeakReference
import java.util.concurrent.atomic.AtomicInteger

/**
 * JNI bridge between Rust (`src/android_bridge.rs`) and Android platform services.
 */
class RustZoneBridge private constructor(private val appContext: Context) {

    @Volatile
    private var activityRef: WeakReference<RustZoneActivity> = WeakReference(null)

    private fun updateActivity(activity: RustZoneActivity) {
        activityRef = WeakReference(activity)
    }

    /** Opens an external URL or local file via an Android VIEW intent. */
    fun openTarget(target: String): Boolean {
        val context: Context = activityRef.get() ?: appContext
        return try {
            val intent = if (target.startsWith("http://") || target.startsWith("https://")) {
                Intent(Intent.ACTION_VIEW, Uri.parse(target))
            } else {
                val file = File(target)
                val uri = RustZoneFileProvider.uriForFile(file)
                val ext = file.extension.lowercase()
                val mime = if (ext == "apk") {
                    "application/vnd.android.package-archive"
                } else {
                    MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "*/*"
                }
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, mime)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
            }
            if (context !is RustZoneActivity) {
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(intent)
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            false
        } catch (_: Throwable) {
            false
        }
    }

    /** Launches [WebLoginActivity] on the UI thread to sign into DMU LearningZone SSO. */
    fun launchWebLogin(startUrl: String): Boolean {
        val activity = activityRef.get() ?: return false
        activity.runOnUiThread {
            try {
                activity.startWebLogin(startUrl)
            } catch (e: Throwable) {
                deliverWebLoginResult("", e.message ?: "Could not open sign-in screen.")
            }
        }
        return true
    }

    /** Inspects PDF page aspect ratios using Android's native [android.graphics.pdf.PdfRenderer]. */
    fun inspectPdfAspects(path: String): FloatArray? {
        return PdfRendererHelper.inspectAspects(path)
    }

    /** Renders a single PDF page to `[width_u32_le, height_u32_le, rgba...]`. */
    fun renderPdfPage(path: String, pageIndex: Int, targetWidthPx: Int): ByteArray? {
        return PdfRendererHelper.renderPage(path, pageIndex, targetWidthPx)
    }

    /** Posts a best-effort Android notification (no-op if notification permission isn't granted). */
    fun sendNotification(title: String, body: String) {
        try {
            val nm = appContext.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
                ?: return
            if (Build.VERSION.SDK_INT >= 26) {
                val channel = NotificationChannel(
                    NOTIFICATION_CHANNEL_ID,
                    "RustZone Updates",
                    NotificationManager.IMPORTANCE_DEFAULT,
                )
                nm.createNotificationChannel(channel)
            }
            val builder = if (Build.VERSION.SDK_INT >= 26) {
                Notification.Builder(appContext, NOTIFICATION_CHANNEL_ID)
            } else {
                @Suppress("DEPRECATION")
                Notification.Builder(appContext)
            }
            val notif = builder
                .setContentTitle(title)
                .setContentText(body)
                .setSmallIcon(android.R.drawable.stat_notify_sync)
                .setAutoCancel(true)
                .build()
            nm.notify(nextNotificationId.getAndIncrement(), notif)
        } catch (_: SecurityException) {
            // POST_NOTIFICATIONS not granted; ignore cleanly.
        } catch (_: Throwable) {
            // Best-effort notification.
        }
    }

    companion object {
        private const val NOTIFICATION_CHANNEL_ID = "rustzone_updates"
        private val nextNotificationId = AtomicInteger(1000)

        @Volatile
        private var instance: RustZoneBridge? = null

        @JvmStatic
        external fun nativeInit(
            bridge: RustZoneBridge,
            filesDir: String,
            cacheDir: String,
            downloadsDir: String,
        )

        @JvmStatic
        external fun nativeOnWebLoginResult(cookieHeader: String, errorMessage: String)

        fun attach(activity: RustZoneActivity) {
            val appCtx = activity.applicationContext
            val bridge = instance ?: synchronized(this) {
                instance ?: RustZoneBridge(appCtx).also { instance = it }
            }
            bridge.updateActivity(activity)
            val downloadsDir = appCtx.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)
                ?: File(appCtx.filesDir, "downloads")
            downloadsDir.mkdirs()
            nativeInit(
                bridge,
                appCtx.filesDir.absolutePath,
                appCtx.cacheDir.absolutePath,
                downloadsDir.absolutePath,
            )
        }

        fun deliverWebLoginResult(cookieHeader: String, errorMessage: String) {
            nativeOnWebLoginResult(cookieHeader, errorMessage)
        }
    }
}
