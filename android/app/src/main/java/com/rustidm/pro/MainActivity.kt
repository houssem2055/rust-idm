package com.rustidm.pro

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import org.json.JSONObject
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

class MainActivity : AppCompatActivity() {

    private lateinit var webView: WebView
    private lateinit var setupLayout: LinearLayout
    private lateinit var ipInput: EditText
    private lateinit var statusText: TextView

    private val prefs by lazy { getSharedPreferences("rustidm_prefs", Context.MODE_PRIVATE) }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.statusBarColor = Color.parseColor("#0F111A")
        window.navigationBarColor = Color.parseColor("#0F111A")

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#0F111A"))
        }

        // Top compact bar to change PC IP anytime
        val topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(24, 16, 24, 16)
            setBackgroundColor(Color.parseColor("#141824"))
        }
        val title = TextView(this).apply {
            text = "RustIDM Pro Mobile"
            setTextColor(Color.parseColor("#F1F5F9"))
            textSize = 15f
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        val changeBtn = Button(this).apply {
            text = "PC IP"
            setTextColor(Color.WHITE)
            setBackgroundColor(Color.parseColor("#1A1F2E"))
            setOnClickListener { showSetup() }
        }
        topBar.addView(title)
        topBar.addView(changeBtn)

        // Setup panel (shown on first run or connection failure)
        setupLayout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(48, 48, 48, 48)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.MATCH_PARENT
            )
        }
        val heading = TextView(this).apply {
            text = "Connect to RustIDM Pro PC"
            setTextColor(Color.parseColor("#22D3EE"))
            textSize = 20f
            gravity = Gravity.CENTER
        }
        val hint = TextView(this).apply {
            text = "Open RustIDM Pro on your PC (same Wi-Fi),\nclick 'Copy Phone URL', and enter it below:"
            setTextColor(Color.parseColor("#94A3B8"))
            textSize = 13f
            gravity = Gravity.CENTER
            setPadding(0, 16, 0, 32)
        }
        ipInput = EditText(this).apply {
            setText(getSavedServerUrl())
            setHint("http://192.168.1.6:45678")
            setTextColor(Color.WHITE)
            setHintTextColor(Color.parseColor("#64748B"))
            setBackgroundColor(Color.parseColor("#1A1F2E"))
            setPadding(28, 28, 28, 28)
            isSingleLine = true
        }
        val connectBtn = Button(this).apply {
            text = "Connect"
            setTextColor(Color.WHITE)
            setBackgroundColor(Color.parseColor("#3B82F6"))
            setPadding(0, 20, 0, 20)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = 24 }
            setOnClickListener {
                val url = normalizeUrl(ipInput.text.toString())
                if (url.isNotEmpty()) {
                    saveServerUrl(url)
                    connectTo(url)
                }
            }
        }
        statusText = TextView(this).apply {
            text = ""
            setTextColor(Color.parseColor("#F59E0B"))
            textSize = 12f
            gravity = Gravity.CENTER
            setPadding(0, 20, 0, 0)
        }
        setupLayout.addView(heading)
        setupLayout.addView(hint)
        setupLayout.addView(ipInput)
        setupLayout.addView(connectBtn)
        setupLayout.addView(statusText)

        // Full-screen WebView hosting the built-in RustIDM Pro Mobile PWA
        webView = WebView(this).apply {
            setBackgroundColor(Color.parseColor("#0F111A"))
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.cacheMode = android.webkit.WebSettings.LOAD_DEFAULT
            webViewClient = object : WebViewClient() {
                override fun onReceivedError(
                    view: WebView?,
                    request: WebResourceRequest?,
                    error: WebResourceError?
                ) {
                    if (request?.isForMainFrame == true) {
                        runOnUiThread {
                            statusText.text = "Could not reach PC. Check Wi-Fi and IP."
                            showSetup()
                        }
                    }
                }
            }
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.MATCH_PARENT
            )
        }

        root.addView(topBar)
        root.addView(setupLayout)
        root.addView(webView)
        setContentView(root)

        val saved = getSavedServerUrl()
        if (saved.isNotEmpty()) {
            connectTo(saved)
        } else {
            showSetup()
        }

        handleShareIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShareIntent(intent)
    }

    private fun handleShareIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
            val shared = intent.getStringExtra(Intent.EXTRA_TEXT)?.trim() ?: return
            val urlRegex = Regex("""(https?://\S+|magnet:\?\S+)""", RegexOption.IGNORE_CASE)
            val foundUrl = urlRegex.find(shared)?.value ?: return
            val server = getSavedServerUrl()
            if (server.isEmpty()) {
                Toast.makeText(this, "Connect to your PC IP first", Toast.LENGTH_SHORT).show()
                return
            }
            thread {
                try {
                    val conn = (URL("$server/add").openConnection() as HttpURLConnection).apply {
                        requestMethod = "POST"
                        doOutput = true
                        connectTimeout = 4000
                        readTimeout = 4000
                        setRequestProperty("Content-Type", "application/json")
                    }
                    val payload = JSONObject().put("url", foundUrl).put("threads", 8).toString()
                    OutputStreamWriter(conn.outputStream).use { it.write(payload) }
                    val code = conn.responseCode
                    conn.disconnect()
                    runOnUiThread {
                        if (code in 200..299) {
                            Toast.makeText(this, "Sent to RustIDM Pro!", Toast.LENGTH_SHORT).show()
                            webView.reload()
                        } else {
                            Toast.makeText(this, "PC rejected link (HTTP $code)", Toast.LENGTH_SHORT).show()
                        }
                    }
                } catch (e: Exception) {
                    runOnUiThread {
                        Toast.makeText(this, "Could not reach PC: ${e.message}", Toast.LENGTH_SHORT).show()
                    }
                }
            }
        }
    }

    private fun normalizeUrl(raw: String): String {
        val t = raw.trim().trimEnd('/')
        if (t.isEmpty()) return ""
        val withScheme = if (t.startsWith("http://") || t.startsWith("https://")) t else "http://$t"
        return if (Regex(":\\d+$").containsMatchIn(withScheme)) withScheme else "$withScheme:45678"
    }

    private fun getSavedServerUrl(): String = prefs.getString("server_url", "") ?: ""

    private fun saveServerUrl(url: String) {
        prefs.edit().putString("server_url", url).apply()
    }

    private fun showSetup() {
        webView.visibility = View.GONE
        setupLayout.visibility = View.VISIBLE
    }

    private fun connectTo(url: String) {
        statusText.text = ""
        setupLayout.visibility = View.GONE
        webView.visibility = View.VISIBLE
        webView.loadUrl(url)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (webView.visibility == View.VISIBLE && webView.canGoBack()) {
            webView.goBack()
        } else {
            super.onBackPressed()
        }
    }
}
