package com.r914studio.unitv

// Dragging rows of a list to new places (Quick Access in Edit order, Live
// categories): hold the row's handle, drag it up or down, let go.

import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.zIndex

class ReorderState(
    val list: LazyListState,
    /** Moves the list item at the first lazy index to the second; false if that's not a place it can go. */
    private val move: (Int, Int) -> Boolean,
) {
    /** The lazy index of the row being dragged. */
    var dragging by mutableStateOf<Int?>(null)
        private set
    var offset by mutableFloatStateOf(0f)
        private set

    fun start(index: Int) {
        dragging = index
        offset = 0f
    }

    fun drag(dy: Float) {
        val from = dragging ?: return
        offset += dy
        val info = list.layoutInfo.visibleItemsInfo
        val me = info.firstOrNull { it.index == from } ?: return
        val middle = me.offset + offset + me.size / 2
        val target = info.firstOrNull { it.index != from && middle >= it.offset && middle < it.offset + it.size } ?: return
        if (move(from, target.index)) {
            // The row moved: keep it under the finger.
            offset -= (target.offset - me.offset)
            dragging = target.index
        }
    }

    fun end() {
        dragging = null
        offset = 0f
    }
}

@Composable
fun rememberReorderState(list: LazyListState, move: (Int, Int) -> Boolean): ReorderState {
    val current = rememberUpdatedState(move)
    return remember(list) { ReorderState(list) { a, b -> current.value(a, b) } }
}

/** The dragged row floats above the others and follows the finger. */
fun Modifier.reorderItem(state: ReorderState, index: Int): Modifier =
    if (state.dragging == index) this.zIndex(1f).graphicsLayer { translationY = state.offset; shadowElevation = 12f } else this

/** Drag starts at once on a handle. */
fun Modifier.reorderHandle(state: ReorderState, index: Int): Modifier = composed {
    val at = rememberUpdatedState(index)
    pointerInput(state) {
        detectDragGestures(
            onDragStart = { state.start(at.value) },
            onDrag = { change, d ->
                change.consume()
                state.drag(d.y)
            },
            onDragEnd = { state.end() },
            onDragCancel = { state.end() },
        )
    }
}

/** Drag starts after holding the row a moment. */
fun Modifier.reorderLongPress(state: ReorderState, index: Int): Modifier = composed {
    val at = rememberUpdatedState(index)
    pointerInput(state) {
        detectDragGesturesAfterLongPress(
            onDragStart = { state.start(at.value) },
            onDrag = { change, d ->
                change.consume()
                state.drag(d.y)
            },
            onDragEnd = { state.end() },
            onDragCancel = { state.end() },
        )
    }
}
