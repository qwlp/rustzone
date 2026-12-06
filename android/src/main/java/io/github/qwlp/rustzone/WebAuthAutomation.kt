package io.github.qwlp.rustzone

import android.annotation.SuppressLint
import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.webkit.CookieManager
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONObject

/**
 * Shared JS helpers for DMU IdP (`idpedir.dmu.ac.uk`) credential autofill and
 * Microsoft Entra ID (`login.microsoftonline.com`) KMSI / MFA detection, plus
 * an offscreen silent WebView re-authentication runner.
 */
object WebAuthAutomation {

    fun buildIdpAutofillJs(creds: CredentialStore.Credentials): String {
        val userJson = JSONObject.quote(creds.username)
        val passJson = JSONObject.quote(creds.password)
        return """
            (() => {
                if (document.readyState === 'loading') return 'loading';
                const u = document.querySelector('#Ecom_User_ID, input[name="Ecom_User_ID"]');
                const p = document.querySelector('#Ecom_Password, input[name="Ecom_Password"]');
                if (!u || !p) return 'no-form';
                u.focus();
                u.value = $userJson;
                u.dispatchEvent(new Event('input', { bubbles: true }));
                u.dispatchEvent(new Event('change', { bubbles: true }));
                p.focus();
                p.value = $passJson;
                p.dispatchEvent(new Event('input', { bubbles: true }));
                p.dispatchEvent(new Event('change', { bubbles: true }));
                const btn = document.querySelector('input[type="submit"], button[type="submit"], #loginButton2, .btn-primary');
                if (btn) { btn.click(); return 'submitted'; }
                const form = u.form || document.querySelector('#IDPLogin') || document.forms[0];
                if (form) { form.submit(); return 'submitted'; }
                return 'no-submit';
            })()
        """.trimIndent()
    }

    const val IDP_CHECK_ERROR_JS: String = """
        (() => {
            const text = (document.body && document.body.innerText || '').toLowerCase();
            const hasError = text.includes('failed') || text.includes('invalid') || text.includes('incorrect') || text.includes('denied');
            const p = document.querySelector('#Ecom_Password, input[name="Ecom_Password"]');
            if (hasError && p) return 'invalid';
            if (p && p.value === '') return 'invalid';
            return 'waiting';
        })()
    """

    fun buildMicrosoftStepJs(
        clickKmsi: Boolean,
        clickTile: Boolean,
        usernameHint: String?,
    ): String {
        val hintJson = JSONObject.quote(usernameHint.orEmpty())
        return """
            (() => {
                if (document.readyState === 'loading') return 'loading';
                const text = (document.body && document.body.innerText || '');
                const lower = text.toLowerCase();

                // 1. "Stay signed in?" (KMSI) prompt — always accept so MFA stays remembered.
                const kmsiBox = document.querySelector('#KmsiCheckboxField');
                const yesBtn = document.querySelector('#idSIButton9');
                if ($clickKmsi && yesBtn && (kmsiBox || lower.includes('stay signed in'))) {
                    if (kmsiBox && !kmsiBox.checked) kmsiBox.click();
                    yesBtn.click();
                    return 'kmsi-clicked';
                }

                // 2. MFA / Authenticator / OTP prompt — requires human approval.
                const mfaEl = document.querySelector('#idDiv_SAOTCAS_Title, #idRichContext_DisplaySign, #idTxtBx_SAOTCC_OTC, #idDiv_SAOTCS_Title');
                if (mfaEl || lower.includes('approve sign in request') || lower.includes('enter code') || lower.includes('verify your identity')) {
                    return 'mfa';
                }

                // 3. Account picker tile (if shown).
                if ($clickTile) {
                    const tiles = Array.from(document.querySelectorAll('.table[role="button"], div.tile[data-test-id], [data-test-id]'));
                    const hint = ($hintJson).toLowerCase();
                    if (hint) {
                        const match = tiles.find(t => (t.innerText || '').toLowerCase().includes(hint));
                        if (match) { match.click(); return 'tile-clicked'; }
                    }
                }

                return 'waiting';
            })()
        """.trimIndent()
    }

    fun decodeEvalResult(raw: String?): String {
        if (raw == null) return ""
        val trimmed = raw.trim()
        if (trimmed.length >= 2 && trimmed.startsWith("\"") && trimmed.endsWith("\"")) {
            return trimmed.substring(1, trimmed.length - 1)
        }
        return trimmed
    }

    fun isLearningZoneAuthenticatedUrl(url: String): Boolean {
        val lower = url.lowercase()
        if (!lower.contains("learningzone.dmu.ac.uk")) return false
        return !lower.contains("/d2l/login") &&
            !lower.contains("shibboleth") &&
            !lower.contains("saml")
    }

    fun readLearningZoneCookie(): String? {
        val cm = CookieManager.getInstance()
        cm.flush()
        val raw = cm.getCookie("https://learningzone.dmu.ac.uk").orEmpty().trim()
        return if (raw.contains("d2lSessionVal=") && raw.contains("d2lSecureSessionVal=")) {
            raw
        } else {
            null
        }
    }

    /**
     * Runs a headless/offscreen WebView on the main looper to silently refresh LearningZone cookies
     * using persisted Microsoft "Stay signed in?" cookies and/or Android Keystore credentials.
     */
    @SuppressLint("SetJavaScriptEnabled")
    fun runSilentLogin(
        context: Context,
        startUrl: String,
        onResult: (status: String, cookieHeader: String) -> Unit,
    ) {
        val handler = Handler(Looper.getMainLooper())
        handler.post {
            val creds = CredentialStore.loadParsed(context)
            var finished = false
            var submittedIdp = false
            var submittedAtMs = 0L
            var idpSeenWithoutCredsAtMs = 0L
            var clickedKmsi = false
            var clickedTile = false
            var lastUrl = ""
            val startedAtMs = SystemClock.uptimeMillis()

            lateinit var webView: WebView
            lateinit var pollRunnable: Runnable

            fun finish(status: String, cookie: String = "") {
                if (finished) return
                finished = true
                handler.removeCallbacks(pollRunnable)
                try {
                    webView.stopLoading()
                    webView.webViewClient = WebViewClient()
                    webView.destroy()
                } catch (_: Throwable) {
                }
                onResult(status, cookie)
            }

            try {
                webView = WebView(context).apply {
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    settings.databaseEnabled = true
                    settings.useWideViewPort = true
                    settings.loadWithOverviewMode = true
                    settings.setSupportMultipleWindows(false)
                }
                val cm = CookieManager.getInstance()
                cm.setAcceptCookie(true)
                cm.setAcceptThirdPartyCookies(webView, true)
            } catch (_: Throwable) {
                onResult("needs_interactive", "")
                return@post
            }

            fun inspectCurrentPage(url: String) {
                if (finished || url.isEmpty()) return
                lastUrl = url
                if (isLearningZoneAuthenticatedUrl(url)) {
                    readLearningZoneCookie()?.let { cookie ->
                        finish("ok", cookie)
                        return
                    }
                }
                val host = try {
                    Uri.parse(url).host?.lowercase().orEmpty()
                } catch (_: Throwable) {
                    ""
                }
                if (host == "idpedir.dmu.ac.uk") {
                    val c = creds
                    if (c == null) {
                        val now = SystemClock.uptimeMillis()
                        if (idpSeenWithoutCredsAtMs == 0L) {
                            idpSeenWithoutCredsAtMs = now
                        } else if (now - idpSeenWithoutCredsAtMs > 1500L) {
                            finish("needs_interactive")
                        }
                        return
                    }
                    if (!submittedIdp) {
                        webView.evaluateJavascript(buildIdpAutofillJs(c)) { res ->
                            if (!finished && decodeEvalResult(res) == "submitted") {
                                submittedIdp = true
                                submittedAtMs = SystemClock.uptimeMillis()
                            }
                        }
                    } else if (SystemClock.uptimeMillis() - submittedAtMs > 3200L) {
                        webView.evaluateJavascript(IDP_CHECK_ERROR_JS) { res ->
                            if (!finished && decodeEvalResult(res) == "invalid") {
                                finish("invalid_credentials")
                            }
                        }
                    }
                } else if (host == "login.microsoftonline.com") {
                    val js = buildMicrosoftStepJs(!clickedKmsi, !clickedTile, creds?.username)
                    webView.evaluateJavascript(js) { res ->
                        if (finished) return@evaluateJavascript
                        when (decodeEvalResult(res)) {
                            "kmsi-clicked" -> clickedKmsi = true
                            "tile-clicked" -> clickedTile = true
                            "mfa" -> finish("needs_interactive")
                        }
                    }
                }
            }

            pollRunnable = object : Runnable {
                override fun run() {
                    if (finished) return
                    if (SystemClock.uptimeMillis() - startedAtMs > 24_000L) {
                        finish("needs_interactive")
                        return
                    }
                    val curUrl = webView.url ?: lastUrl
                    inspectCurrentPage(curUrl)
                    if (!finished) {
                        handler.postDelayed(this, 500L)
                    }
                }
            }

            webView.webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView?,
                    request: WebResourceRequest?,
                ): Boolean {
                    val u = request?.url?.toString() ?: return false
                    inspectCurrentPage(u)
                    return false
                }

                override fun onPageFinished(view: WebView?, url: String?) {
                    super.onPageFinished(view, url)
                    if (url != null) {
                        inspectCurrentPage(url)
                    }
                }

                override fun onReceivedError(
                    view: WebView?,
                    request: WebResourceRequest?,
                    error: WebResourceError?,
                ) {
                    if (request?.isForMainFrame == true) {
                        finish("needs_interactive")
                    }
                }
            }

            handler.postDelayed(pollRunnable, 600L)
            webView.loadUrl(startUrl)
        }
    }
}
