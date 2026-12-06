package io.github.qwlp.rustzone

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.TypedValue
import android.view.Gravity
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView

/**
 * Built-in Android WebView Activity for DMU LearningZone SSO + Microsoft Entra ID / MFA login.
 *
 * Watches [CookieManager] for live Brightspace session cookies (`d2lSessionVal` and
 * `d2lSecureSessionVal`) on `learningzone.dmu.ac.uk`, then automatically returns the captured
 * Cookie header to [RustZoneActivity].
 */
class WebLoginActivity : Activity() {

    private lateinit var webView: WebView
    private lateinit var progressBar: ProgressBar
    private var completed: Boolean = false
    private var savedCreds: CredentialStore.Credentials? = null
    private var initialCookie: String? = null
    private var clickedLzSso: Boolean = false
    private var submittedIdp: Boolean = false
    private var submittedMsEmail: Boolean = false
    private var submittedMsPass: Boolean = false
    private var clickedKmsi: Boolean = false
    private var clickedTile: Boolean = false
    private val mainHandler = Handler(Looper.getMainLooper())
    private val autofillPoller = object : Runnable {
        override fun run() {
            if (completed || !this@WebLoginActivity::webView.isInitialized) return
            val cur = webView.url
            if (!cur.isNullOrEmpty()) {
                runPageAutomation(cur)
            }
            if (!completed) {
                mainHandler.postDelayed(this, 600L)
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    @Suppress("DEPRECATION")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        window.statusBarColor = Color.parseColor("#101010")
        window.navigationBarColor = Color.parseColor("#181818")
        if (Build.VERSION.SDK_INT >= 28) {
            val attrs = window.attributes
            attrs.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            window.attributes = attrs
        }

        val startUrl = intent.getStringExtra(EXTRA_URL) ?: DEFAULT_URL
        savedCreds = CredentialStore.loadParsed(applicationContext)
        initialCookie = WebAuthAutomation.readLearningZoneCookie()
        WebAuthAutomation.clearStaleLearningZoneSessionCookies()
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            setBackgroundColor(Color.parseColor("#181818"))
            fitsSystemWindows = true
        }

        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(16), dp(12), dp(12), dp(12))
            setBackgroundColor(Color.parseColor("#101010"))
        }

        val title = TextView(this).apply {
            text = "Sign in to LearningZone"
            setTextColor(Color.parseColor("#E4E4EF"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }

        val doneBtn = Button(this).apply {
            text = "Done"
            setTextColor(Color.parseColor("#73D936"))
            setBackgroundColor(Color.TRANSPARENT)
            setOnClickListener {
                tryFinishWithCurrentCookies(showErrorIfMissing = true)
            }
        }

        val cancelBtn = Button(this).apply {
            text = "Cancel"
            setTextColor(Color.parseColor("#FFD60A"))
            setBackgroundColor(Color.TRANSPARENT)
            setOnClickListener {
                finishCancelled("Sign-in was cancelled.")
            }
        }

        header.addView(title)
        header.addView(doneBtn)
        header.addView(cancelBtn)

        progressBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(3))
        }

        webView = WebView(this).apply {
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.databaseEnabled = true
            settings.useWideViewPort = true
            settings.loadWithOverviewMode = true
            settings.setSupportMultipleWindows(false)
        }

        val cookieManager = CookieManager.getInstance()
        cookieManager.setAcceptCookie(true)
        cookieManager.setAcceptThirdPartyCookies(webView, true)

        webView.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView?, newProgress: Int) {
                progressBar.progress = newProgress
                progressBar.visibility = if (newProgress >= 100) android.view.View.GONE else android.view.View.VISIBLE
            }
        }

        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val url = request?.url?.toString() ?: return false
                checkCookiesForUrl(url)
                return false
            }

            override fun onPageStarted(view: WebView?, url: String?, favicon: android.graphics.Bitmap?) {
                super.onPageStarted(view, url, favicon)
                if (url != null) {
                    checkCookiesForUrl(url)
                }
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                super.onPageFinished(view, url)
                if (url != null) {
                    checkCookiesForUrl(url)
                    runPageAutomation(url)
                }
            }
        }

        root.addView(header)
        root.addView(progressBar)
        root.addView(webView)
        setContentView(root)

        mainHandler.postDelayed(autofillPoller, 600L)
        webView.loadUrl(startUrl)
    }

    private fun runPageAutomation(url: String) {
        if (completed || !this::webView.isInitialized) return
        val uri = try {
            Uri.parse(url)
        } catch (_: Throwable) {
            null
        }
        val host = uri?.host?.lowercase().orEmpty()
        val path = uri?.path?.lowercase().orEmpty()
        if (host == "learningzone.dmu.ac.uk" && path.contains("/d2l/login") && !clickedLzSso) {
            webView.evaluateJavascript(WebAuthAutomation.LZ_LOGIN_SSO_JS) { res ->
                if (!completed && WebAuthAutomation.decodeEvalResult(res) == "clicked") {
                    clickedLzSso = true
                }
            }
            return
        }
        if (host == "idpedir.dmu.ac.uk") {
            val c = savedCreds ?: return
            if (!submittedIdp) {
                webView.evaluateJavascript(WebAuthAutomation.buildIdpAutofillJs(c)) { res ->
                    if (!completed && WebAuthAutomation.decodeEvalResult(res) == "submitted") {
                        submittedIdp = true
                    }
                }
            }
        } else if (host == "login.microsoftonline.com") {
            val js = WebAuthAutomation.buildMicrosoftStepJs(
                clickKmsi = !clickedKmsi,
                clickTile = !clickedTile,
                fillEmail = !submittedMsEmail && savedCreds != null,
                fillPass = !submittedMsPass && savedCreds != null,
                creds = savedCreds,
            )
            webView.evaluateJavascript(js) { res ->
                if (completed) return@evaluateJavascript
                when (WebAuthAutomation.decodeEvalResult(res)) {
                    "kmsi-clicked" -> clickedKmsi = true
                    "tile-clicked" -> clickedTile = true
                    "email-submitted" -> submittedMsEmail = true
                    "pass-submitted" -> submittedMsPass = true
                }
            }
        }
    }

    private fun checkCookiesForUrl(url: String) {
        if (completed) return
        val lower = url.lowercase()
        if (!lower.contains("learningzone.dmu.ac.uk")) return
        if (lower.contains("/d2l/login") || lower.contains("shibboleth") || lower.contains("saml")) {
            return
        }

        tryFinishWithCurrentCookies(showErrorIfMissing = false)
    }

    private fun tryFinishWithCurrentCookies(showErrorIfMissing: Boolean) {
        if (completed) return
        val cookieManager = CookieManager.getInstance()
        cookieManager.flush()
        val raw = cookieManager.getCookie(LEARNINGZONE_ORIGIN).orEmpty().trim()
        if (raw.contains("d2lSessionVal=") && raw.contains("d2lSecureSessionVal=") &&
            (showErrorIfMissing || raw != initialCookie)
        ) {
            completed = true
            val result = Intent().apply {
                putExtra(EXTRA_COOKIE, raw)
            }
            setResult(RESULT_OK, result)
            finish()
        } else if (showErrorIfMissing) {
            android.widget.Toast.makeText(
                this,
                "Finish signing in to LearningZone first.",
                android.widget.Toast.LENGTH_SHORT,
            ).show()
        }
    }

    private fun finishCancelled(message: String) {
        if (completed) return
        completed = true
        val result = Intent().apply {
            putExtra(EXTRA_ERROR, message)
        }
        setResult(RESULT_CANCELED, result)
        finish()
    }

    @Suppress("DEPRECATION")
    @Deprecated("Deprecated in Android 13; used to keep WebLoginActivity free of AndroidX dependencies.")
    override fun onBackPressed() {
        if (this::webView.isInitialized && webView.canGoBack()) {
            webView.goBack()
        } else {
            finishCancelled("Sign-in was cancelled.")
        }
    }

    override fun onDestroy() {
        mainHandler.removeCallbacks(autofillPoller)
        if (this::webView.isInitialized) {
            webView.stopLoading()
            webView.destroy()
        }
        super.onDestroy()
    }

    private fun dp(value: Int): Int {
        return TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()
    }

    companion object {
        const val EXTRA_URL = "io.github.qwlp.rustzone.EXTRA_URL"
        const val EXTRA_COOKIE = "io.github.qwlp.rustzone.EXTRA_COOKIE"
        const val EXTRA_ERROR = "io.github.qwlp.rustzone.EXTRA_ERROR"
        private const val LEARNINGZONE_ORIGIN = "https://learningzone.dmu.ac.uk"
        private const val DEFAULT_URL = "$LEARNINGZONE_ORIGIN/d2l/home"
    }
}
