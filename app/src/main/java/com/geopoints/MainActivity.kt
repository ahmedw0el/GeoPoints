package com.geopoints

import android.app.AlertDialog
import android.app.Dialog
import android.app.NativeActivity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.text.InputType
import android.text.TextUtils
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.OverScroller
import android.widget.TextView

class MainActivity : NativeActivity() {
    companion object {
        init {
            // NativeActivity loads the library with dlopen; JNI lookup for the external funs below
            // only works once the class loader knows the library too.
            System.loadLibrary("geopoints")
        }
    }

    private val tiles = java.util.concurrent.Executors.newFixedThreadPool(2)

    // Android's own fling physics for the lists drawn by Rust. Positions are in pixels.
    private lateinit var scroller: OverScroller
    private var editor: Dialog? = null

    external fun nativeEdited(kind: Int, text: String)
    external fun nativeFile(name: String, data: ByteArray)
    external fun nativeBack(): Boolean
    external fun nativeInsets(l: Int, t: Int, r: Int, b: Int)

    override fun onCreate(savedInstanceState: Bundle?) {
        // Created first: the native thread starts inside super.onCreate.
        scroller = OverScroller(this)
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
                c.setRequestProperty("User-Agent", "GeoPoints/0.10 (com.geopoints)")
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
    @Synchronized
    fun fling(y: Int, velocity: Int, max: Int) {
        scroller.fling(0, y, 0, velocity, 0, 0, 0, max)
    }

    /** Current position, or -1 once the fling has finished. */
    @Suppress("unused")
    @Synchronized
    fun flingStep(): Int = if (scroller.computeScrollOffset()) scroller.currY else -1

    @Suppress("unused")
    @Synchronized
    fun stopFling() {
        scroller.forceFinished(true)
    }

    /** Full screen native editor: real keyboard, selection, copy and paste, smooth scrolling. */
    @Suppress("unused")
    fun editText(kind: Int, title: String, text: String, single: Boolean, dark: Boolean) {
        runOnUiThread {
            if (isFinishing || editor?.isShowing == true) return@runOnUiThread
            val theme = if (dark) android.R.style.Theme_Material_NoActionBar
                else android.R.style.Theme_Material_Light_NoActionBar
            val d = Dialog(this, theme)
            val c = d.context
            val pad = (12 * resources.displayMetrics.density).toInt()

            val field = EditText(c).apply {
                setText(text)
                gravity = Gravity.TOP or Gravity.START
                typeface = Typeface.MONOSPACE
                textSize = 14f
                setPadding(pad, pad, pad, pad)
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or
                    if (single) 0 else InputType.TYPE_TEXT_FLAG_MULTI_LINE
                imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI
                if (!single) setHorizontallyScrolling(true)
            }

            fun leave() {
                if (field.text.toString() == text) d.dismiss()
                else AlertDialog.Builder(c)
                    .setMessage("Discard changes?")
                    .setPositiveButton("Discard") { _, _ -> d.dismiss() }
                    .setNegativeButton("Keep editing", null)
                    .show()
            }

            fun button(label: String, action: () -> Unit) = Button(c, null, android.R.attr.borderlessButtonStyle).apply {
                this.text = label
                setOnClickListener { action() }
            }

            val bar = LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(button("Cancel") { leave() })
                addView(TextView(c).apply {
                    this.text = title
                    textSize = 16f
                    maxLines = 1
                    ellipsize = TextUtils.TruncateAt.MIDDLE
                    this.gravity = Gravity.CENTER
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(button("Done") {
                    try {
                        nativeEdited(kind, field.text.toString())
                    } catch (_: Throwable) {
                    }
                    d.dismiss()
                })
            }

            d.setContentView(LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                addView(bar)
                addView(field, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            })
            d.setOnKeyListener { _, key, e ->
                if (key == KeyEvent.KEYCODE_BACK) {
                    if (e.action == KeyEvent.ACTION_UP) leave()
                    true
                } else false
            }
            d.window?.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
            d.setOnDismissListener { editor = null }
            editor = d
            d.show()
        }
    }

    override fun onDestroy() {
        editor?.dismiss()
        super.onDestroy()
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
