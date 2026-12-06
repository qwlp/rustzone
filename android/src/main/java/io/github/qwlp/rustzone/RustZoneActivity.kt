package io.github.qwlp.rustzone

import android.content.Intent
import android.os.Bundle
import dev.rune.RuneActivity

/**
 * Main Android launcher Activity for RustZone.
 *
 * Subclasses [dev.rune.RuneActivity] to host the native Rune surface while attaching
 * [RustZoneBridge] for DMU LearningZone WebView SSO, native Android [android.graphics.pdf.PdfRenderer]
 * previews, local file intents, and app storage directories.
 */
class RustZoneActivity : RuneActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        // Load the native library and attach RustZoneBridge BEFORE super.onCreate(),
        // because RuneActivity.onCreate() creates RuneView and starts RustZone's init_state()
        // which immediately resolves filesDir / cacheDir / cookie path.
        System.loadLibrary(nativeLibraryName())
        RustZoneBridge.attach(this)
        super.onCreate(savedInstanceState)
    }

    override fun onResume() {
        super.onResume()
        RustZoneBridge.attach(this)
    }

    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == REQUEST_CODE_WEB_LOGIN) {
            val cookie = if (resultCode == RESULT_OK) {
                data?.getStringExtra(WebLoginActivity.EXTRA_COOKIE).orEmpty()
            } else {
                ""
            }
            val error = if (resultCode == RESULT_OK) {
                ""
            } else {
                data?.getStringExtra(WebLoginActivity.EXTRA_ERROR) ?: "Sign-in was cancelled."
            }
            RustZoneBridge.deliverWebLoginResult(cookie, error)
            return
        }
        super.onActivityResult(requestCode, resultCode, data)
    }

    @Suppress("DEPRECATION")
    fun startWebLogin(startUrl: String) {
        val intent = Intent(this, WebLoginActivity::class.java).apply {
            putExtra(WebLoginActivity.EXTRA_URL, startUrl)
        }
        startActivityForResult(intent, REQUEST_CODE_WEB_LOGIN)
    }

    companion object {
        private const val REQUEST_CODE_WEB_LOGIN: Int = 0x525A
    }
}
