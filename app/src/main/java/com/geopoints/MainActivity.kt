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
    external fun nativeLocation(lat: Double, lon: Double, acc: Float, alt: Double)
    external fun nativePhoto(lat: Double, lon: Double, alt: Double, name: String)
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
                c.setRequestProperty("User-Agent", "GeoPoints/0.19 (com.geopoints)")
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

    // Speed of a fling that a new touch caught, so repeated swipes build up speed.
    private var caughtSpeed = 0f
    private var caughtDirection = 0
    private var caughtAt = 0L

    @Suppress("unused")
    @Synchronized
    fun fling(y: Int, velocity: Int, max: Int) {
        var v = velocity
        val recent = android.os.SystemClock.uptimeMillis() - caughtAt < 400
        if (recent && Integer.signum(v) == caughtDirection) v += (caughtSpeed * caughtDirection).toInt()
        caughtSpeed = 0f
        scroller.fling(0, y, 0, v, 0, 0, 0, max)
    }

    /** Current position, or -1 once the fling has finished. */
    @Suppress("unused")
    @Synchronized
    fun flingStep(): Int = if (scroller.computeScrollOffset()) scroller.currY else -1

    @Suppress("unused")
    @Synchronized
    fun stopFling() {
        if (!scroller.isFinished) {
            caughtSpeed = scroller.currVelocity
            caughtDirection = Integer.signum(scroller.finalY - scroller.startY)
            caughtAt = android.os.SystemClock.uptimeMillis()
        }
        scroller.forceFinished(true)
    }

    // In-place editor: a borderless window laid exactly over the file text.
    fun editInline(x: Int, y: Int, w: Int, h: Int, text: String, dark: Boolean) {
        runOnUiThread {
            if (isFinishing || editor?.isShowing == true) return@runOnUiThread
            val theme = if (dark) android.R.style.Theme_Material_NoActionBar
                else android.R.style.Theme_Material_Light_NoActionBar
            val d = Dialog(this, theme)
            val c = d.context
            val dp = resources.displayMetrics.density
            val pad = (12 * dp).toInt()
            val field = EditText(c).apply {
                setText(text)
                hint = "One point per line: P,E,N,Z,D"
                gravity = Gravity.TOP or Gravity.START
                typeface = Typeface.MONOSPACE
                textSize = 14f
                setPadding(pad, pad, pad, pad)
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or
                    InputType.TYPE_TEXT_FLAG_MULTI_LINE
                imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI
                setHorizontallyScrolling(true)
            }
            val original = field.text.toString()

            fun leave() {
                if (field.text.toString() == original) d.dismiss()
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
                gravity = Gravity.END
                addView(button("Cancel") { leave() })
                addView(button("Save") {
                    try {
                        nativeEdited(0, field.text.toString())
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
            d.setCanceledOnTouchOutside(false)
            d.setOnKeyListener { _, key, e ->
                if (key == KeyEvent.KEYCODE_BACK) {
                    if (e.action == KeyEvent.ACTION_UP) leave()
                    true
                } else false
            }
            val win = d.window ?: return@runOnUiThread
            win.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
            win.addFlags(WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN)
            win.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
            win.setGravity(Gravity.TOP or Gravity.LEFT)
            win.decorView.setPadding(0, 0, 0, 0)

            fun place(top: Int, height: Int) {
                val a = win.attributes
                if (a.y == top && a.height == height && a.width == w) return
                a.x = x
                a.y = top
                a.width = w
                a.height = height
                win.attributes = a
            }

            // Shrink above the keyboard; move up if too little room would remain.
            val frame = android.graphics.Rect()
            win.decorView.viewTreeObserver.addOnGlobalLayoutListener {
                win.decorView.getWindowVisibleDisplayFrame(frame)
                val room = minOf(y + h, frame.bottom)
                val height = maxOf(room - y, minOf(h, (160 * dp).toInt()))
                place(maxOf(minOf(y, room - height), frame.top), height)
            }
            d.setOnDismissListener { editor = null }
            editor = d
            d.show()
            place(y, h)
            field.requestFocus()
        }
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
                if (!single) hint = "One point per line: P,E,N,Z,D"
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
    fun dynamicColor(): Int = if (Build.VERSION.SDK_INT >= 31) getColor(android.R.color.system_accent1_500) else 0

    @Suppress("unused")
    fun systemDark(): Int = if ((resources.configuration.uiMode and 0x30) == 0x20) 1 else 0

    @Suppress("unused")
    fun openSystem(): Int {
        runOnUiThread {
            startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
        }
        return 0
    }

    @Suppress("unused")
    fun hasFiles(): Int {
        val ok = if (Build.VERSION.SDK_INT >= 30) android.os.Environment.isExternalStorageManager()
            else checkSelfPermission(android.Manifest.permission.READ_EXTERNAL_STORAGE) == android.content.pm.PackageManager.PERMISSION_GRANTED
        return if (ok) 1 else 0
    }

    @Suppress("unused")
    fun askFiles(): Int {
        runOnUiThread {
            if (Build.VERSION.SDK_INT >= 30) {
                val a = android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION
                try {
                    startActivity(Intent(a, Uri.fromParts("package", packageName, null)))
                } catch (_: Exception) {
                    startActivity(Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                }
            } else {
                requestPermissions(arrayOf(android.Manifest.permission.READ_EXTERNAL_STORAGE), 2)
            }
        }
        return 0
    }

    private var lastGps = 0L
    private val listener = object : android.location.LocationListener {
        override fun onLocationChanged(l: android.location.Location) {
            val now = android.os.SystemClock.elapsedRealtime()
            if (l.provider == "gps") lastGps = now else if (lastGps > 0 && now - lastGps < 10000) return
            try { nativeLocation(l.latitude, l.longitude, l.accuracy, if (l.hasAltitude()) l.altitude else Double.NaN) } catch (_: Throwable) {}
        }
        // Required on Android 10.
        @Deprecated("unused")
        override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
        override fun onProviderEnabled(provider: String) {}
        override fun onProviderDisabled(provider: String) {}
    }

    private fun locationAllowed() = checkSelfPermission(android.Manifest.permission.ACCESS_COARSE_LOCATION) ==
        android.content.pm.PackageManager.PERMISSION_GRANTED

    private fun locations() = getSystemService(LOCATION_SERVICE) as android.location.LocationManager

    private fun startLocation() {
        if (!locationAllowed()) return
        locations().removeUpdates(listener)
        for (p in listOf("gps", "network")) {
            try { locations().requestLocationUpdates(p, 1000L, 0f, listener, mainLooper) } catch (_: Exception) {}
        }
    }

    override fun onResume() {
        super.onResume()
        startLocation()
        fastestRefresh()
    }

    /** Ask for the screen's highest refresh rate at the current resolution. */
    private fun fastestRefresh() {
        @Suppress("DEPRECATION")
        val screen = windowManager.defaultDisplay
        val now = screen.mode
        val best = screen.supportedModes
            .filter { it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight }
            .maxByOrNull { it.refreshRate } ?: return
        window.attributes = window.attributes.apply { preferredDisplayModeId = best.modeId }
    }

    override fun onPause() {
        locations().removeUpdates(listener)
        super.onPause()
    }

    /** 0 not allowed, 1 ready, 2 the phone's location is off. */
    @Suppress("unused")
    fun locationState(): Int = when {
        !locationAllowed() -> 0
        locations().getProviders(true).none { it == "gps" || it == "network" } -> 2
        else -> 1
    }

    @Suppress("unused")
    fun askLocation(): Int {
        runOnUiThread {
            if (locationAllowed()) startActivity(Intent(android.provider.Settings.ACTION_LOCATION_SOURCE_SETTINGS))
            else requestPermissions(arrayOf(android.Manifest.permission.ACCESS_FINE_LOCATION, android.Manifest.permission.ACCESS_COARSE_LOCATION), 3)
        }
        return 0
    }

    override fun onRequestPermissionsResult(req: Int, perms: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(req, perms, results)
        if (req == 4) pickImage()
        if (req != 3) return
        if (locationAllowed()) startLocation()
        // Denied for good: only app settings can grant it now.
        else if (results.isNotEmpty() && !shouldShowRequestPermissionRationale(android.Manifest.permission.ACCESS_COARSE_LOCATION)) openSystem()
    }

    @Suppress("unused")
    fun keepAwake(on: Boolean) {
        runOnUiThread {
            if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    @Suppress("unused")
    fun openPhoto(): Int {
        runOnUiThread {
            // Android hides the location inside photos without this permission.
            if (checkSelfPermission(android.Manifest.permission.ACCESS_MEDIA_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                requestPermissions(arrayOf(android.Manifest.permission.ACCESS_MEDIA_LOCATION), 4)
            } else pickImage()
        }
        return 0
    }

    private fun pickImage() {
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "image/*"
        }, 5)
    }

    private fun readPhoto(uri: Uri) {
        Thread {
            var name = "Photo"
            var lat = Double.NaN
            var lon = Double.NaN
            var alt = Double.NaN
            try {
                contentResolver.query(uri, null, null, null, null)?.use { c ->
                    val k = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (c.moveToFirst() && k >= 0) name = c.getString(k) ?: name
                }
                contentResolver.openInputStream(uri)!!.use {
                    val exif = android.media.ExifInterface(it)
                    val at = FloatArray(2)
                    @Suppress("DEPRECATION")
                    if (exif.getLatLong(at)) {
                        lat = at[0].toDouble()
                        lon = at[1].toDouble()
                        alt = exif.getAltitude(Double.NaN)
                    }
                }
            } catch (_: Throwable) {
            }
            nativePhoto(lat, lon, alt, name)
        }.start()
    }

    @Suppress("unused")
    fun share(path: String) {
        runOnUiThread {
            val uri = Uri.Builder().scheme("content").authority("$packageName.share").path(path).build()
            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_STREAM, uri)
            send.clipData = android.content.ClipData.newRawUri("", uri)
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            startActivity(Intent.createChooser(send, "Share file"))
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
        if (req == 5 && res == RESULT_OK) data?.data?.let { readPhoto(it) }
    }

    @Deprecated("simple")
    override fun onBackPressed() {
        val handled = try { nativeBack() } catch (_: Throwable) { false }
        if (!handled) super.onBackPressed()
    }
}
