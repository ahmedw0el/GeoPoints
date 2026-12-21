package com.geopoints

import android.app.NativeActivity
import android.content.Intent
import android.provider.OpenableColumns

class MainActivity : NativeActivity() {
    external fun nativeFile(name: String, data: ByteArray)
    external fun nativeBack(): Boolean

    @Suppress("unused")
    fun openPicker() {
        runOnUiThread {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
            }, 1)
        }
    }

    @Deprecated("simple")
    override fun onActivityResult(req: Int, res: Int, data: Intent?) {
        super.onActivityResult(req, res, data)
        if (req != 1 || res != RESULT_OK) return
        val uri = data?.data ?: return
        Thread {
            try {
                var name = "points.txt"
                contentResolver.query(uri, null, null, null, null)?.use { c ->
                    if (c.moveToFirst()) {
                        val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (i >= 0) name = c.getString(i)
                    }
                }
                val bytes = contentResolver.openInputStream(uri)!!.use { it.readBytes() }
                nativeFile(name, bytes)
            } catch (_: Exception) {
            }
        }.start()
    }

    @Deprecated("simple")
    override fun onBackPressed() {
        if (!nativeBack()) super.onBackPressed()
    }
}
