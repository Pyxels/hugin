package de.hugin.app.ui.food

import android.graphics.Bitmap
import android.graphics.Matrix
import androidx.camera.core.ImageProxy
import java.io.ByteArrayOutputStream

/** In px, the longest edge of a photo that Claude reads without scaling it down itself. */
private const val LONG_EDGE = 1568f
private const val QUALITY = 85

/**
 * What the camera showed, upright and small, as a JPEG that Claude may get. It is drawn anew, so
 * nothing but the picture is in it.
 */
fun ImageProxy.asPhotoToSend(): ByteArray {
    val visible = cropRect
    val scale = (LONG_EDGE / maxOf(visible.width(), visible.height())).coerceAtMost(1f)
    val upright =
        Matrix().apply {
            postScale(scale, scale)
            postRotate(imageInfo.rotationDegrees.toFloat())
        }
    val photo =
        Bitmap.createBitmap(
            toBitmap(),
            visible.left,
            visible.top,
            visible.width(),
            visible.height(),
            upright,
            true,
        )
    return ByteArrayOutputStream()
        .also { photo.compress(Bitmap.CompressFormat.JPEG, QUALITY, it) }
        .toByteArray()
}
