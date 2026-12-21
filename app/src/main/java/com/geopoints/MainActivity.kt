package com.geopoints

import android.app.NativeActivity
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController

class MainActivity : NativeActivity() {
    companion object {
        init {
            // NativeActivity loads the library with dlopen; JNI lookup for the external funs below
            // only works once the class loader knows the library too.
            System.loadLibrary("geopoints")
        }
    }

    private val tiles = java.util.concurrent.Executors.newFixedThreadPool(2)

    external fun nativeFile(name: String, data: ByteArray)
    external fun nativeBack(): Boolean
    external fun nativeInsets(l: Int, t: Int, r: Int, b: Int)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        }
        window.decorView.setOnApplyWindowInsetsListener { _, ins ->
            val i = if (Build.VERSION.SDK_INT >= 30) {
                ins.getInsets(
                    WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime()
                )
            } else {
                @Suppress("DEPRECATION")
                ins.systemWindowInsets
            }
            try {
                nativeInsets(i.left, i.top, i.right, i.bottom)
            } catch (_: Throwable) {
            }
            ins
        }
        window.decorView.requestApplyInsets()
        if (savedInstanceState == null) handleIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    private fun handleIntent(i: Intent?) {
        i ?: return
        val uri: Uri? = when (i.action) {
            Intent.ACTION_VIEW -> i.data
            Intent.ACTION_SEND ->
                if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                else @Suppress("DEPRECATION") i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
            else -> null
        }
        if (uri != null) readUri(uri)
    }

    private fun readUri(uri: Uri) {
        Thread {
            try {
                var name: String? = null
                contentResolver.query(uri, null, null, null, null)?.use { c ->
                    if (c.moveToFirst()) {
                        val k = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (k >= 0) name = c.getString(k)
                    }
                }
                val bytes = contentResolver.openInputStream(uri)!!.use { it.readBytes() }
                nativeFile(name ?: uri.lastPathSegment ?: "points.txt", bytes)
            } catch (_: Throwable) {
            }
        }.start()
    }

    @Suppress("unused")
    fun fetchTile(url: String, path: String) {
        tiles.execute {
            try {
                val c = java.net.URL(url).openConnection() as java.net.HttpURLConnection
                c.setRequestProperty("User-Agent", "GeoPoints/0.9 (com.geopoints)")
                c.connectTimeout = 10000
                c.readTimeout = 10000
                if (c.responseCode == 200) {
                    val part = java.io.File("$path.part")
                    c.inputStream.use { i -> part.outputStream().use { i.copyTo(it) } }
                    part.renameTo(java.io.File(path))
                }
                c.disconnect()
            } catch (_: Throwable) {
            }
        }
    }

    @Suppress("unused")
    fun openPicker() {
        runOnUiThread {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
            }, 1)
        }
    }

    @Suppress("unused")
    fun setLightBars(light: Boolean) {
        runOnUiThread {
            if (Build.VERSION.SDK_INT >= 30) {
                val m = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
                window.insetsController?.setSystemBarsAppearance(if (light) m else 0, m)
            } else {
                @Suppress("DEPRECATION")
                var f = window.decorView.systemUiVisibility
                f = if (light) f or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR else f and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv()
                @Suppress("DEPRECATION")
                window.decorView.systemUiVisibility = f
            }
        }
    }

    @Deprecated("simple")
    override fun onActivityResult(req: Int, res: Int, data: Intent?) {
        super.onActivityResult(req, res, data)
        if (req == 1 && res == RESULT_OK) data?.data?.let { readUri(it) }
    }

    @Deprecated("simple")
    override fun onBackPressed() {
        val handled = try { nativeBack() } catch (_: Throwable) { false }
        if (!handled) super.onBackPressed()
    }
}
