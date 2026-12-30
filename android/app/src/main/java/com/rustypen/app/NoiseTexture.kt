package com.rustypen.app

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.drawable.Drawable
import java.util.Random

object NoiseTexture {
    private const val TILE_SIZE = 256
    @Volatile
    private var tile: Bitmap? = null

    fun newDrawable(): Drawable {
        val bitmap = tile ?: createTile().also { tile = it }
        return TiledNoiseDrawable(bitmap)
    }

    private fun createTile(): Bitmap {
        val random = Random(0x525553545950454eL)
        val pixels = IntArray(TILE_SIZE * TILE_SIZE)
        for (y in 0 until TILE_SIZE - 1) {
            for (x in 0 until TILE_SIZE - 1) {
                val red = (18 + random.nextInt(13) - 6).coerceIn(0, 255)
                val green = (18 + random.nextInt(13) - 6).coerceIn(0, 255)
                val blue = (20 + random.nextInt(13) - 6).coerceIn(0, 255)
                pixels[y * TILE_SIZE + x] =
                    (0xFF shl 24) or (red shl 16) or (green shl 8) or blue
            }
        }
        for (y in 0 until TILE_SIZE - 1) {
            pixels[y * TILE_SIZE + TILE_SIZE - 1] = pixels[y * TILE_SIZE]
        }
        for (x in 0 until TILE_SIZE) {
            pixels[(TILE_SIZE - 1) * TILE_SIZE + x] = pixels[x]
        }

        return Bitmap.createBitmap(TILE_SIZE, TILE_SIZE, Bitmap.Config.ARGB_8888).apply {
            setPixels(pixels, 0, TILE_SIZE, 0, 0, TILE_SIZE, TILE_SIZE)
        }
    }

    private class TiledNoiseDrawable(bitmap: Bitmap) : Drawable() {
        private val paint = Paint(Paint.FILTER_BITMAP_FLAG).apply {
            shader = BitmapShader(bitmap, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT)
        }

        override fun draw(canvas: Canvas) {
            canvas.drawRect(bounds, paint)
        }

        override fun setAlpha(alpha: Int) {
            paint.alpha = alpha
            invalidateSelf()
        }

        override fun setColorFilter(colorFilter: android.graphics.ColorFilter?) {
            paint.colorFilter = colorFilter
            invalidateSelf()
        }

        @Deprecated("Deprecated in Android")
        override fun getOpacity(): Int = android.graphics.PixelFormat.OPAQUE
    }
}
