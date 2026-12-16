package com.rustypen.app

import android.content.Context
import android.util.AttributeSet
import android.view.MotionEvent
import androidx.appcompat.widget.AppCompatImageButton

class StylusPassThroughImageButton @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : AppCompatImageButton(context, attrs) {
    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (event.pointerCount > 0 &&
            event.getToolType(0) == MotionEvent.TOOL_TYPE_STYLUS
        ) {
            return false
        }
        return super.dispatchTouchEvent(event)
    }
}
