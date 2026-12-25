package de.hugin.app.ui.feedback

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import de.hugin.app.Mark
import de.hugin.app.R
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.ReportPicture
import de.hugin.app.ui.theme.Space

private fun DrawScope.drawMarks(marks: List<Mark>) {
    val stroke =
        Stroke(
            size.minDimension * ReportPicture.INK_SHARE,
            cap = StrokeCap.Round,
            join = StrokeJoin.Round,
        )
    for (mark in marks) {
        val path = Path()
        mark.forEachIndexed { at, point ->
            val x = point.x * size.width
            val y = point.y * size.height
            if (at == 0) path.moveTo(x, y)
            // From a single point too, which the round ends make a dot.
            if (at > 0 || mark.size == 1) path.lineTo(x, y)
        }
        drawPath(path, Palette.ink, style = stroke)
    }
}

/** Draws the [marks] into this picture, which must be mutable. */
fun Bitmap.drawMarks(marks: List<Mark>) =
    CanvasDrawScope().draw(
        Density(1f),
        LayoutDirection.Ltr,
        Canvas(asImageBitmap()),
        Size(width.toFloat(), height.toFloat()),
    ) {
        drawMarks(marks)
    }

/** The [picture] as large as it fits, with its [marks]. */
@Composable
fun MarkedPicture(
    picture: Bitmap,
    marks: List<Mark>,
    description: String?,
    modifier: Modifier = Modifier,
) {
    Image(
        remember(picture) { picture.asImageBitmap() },
        description,
        modifier
            .aspectRatio(picture.width.toFloat() / picture.height)
            // Its ground is that of the screen it lies on.
            .border(Space.border, Palette.outline)
            .drawWithContent {
                drawContent()
                drawMarks(marks)
            },
        contentScale = ContentScale.FillBounds,
    )
}

private val MarksSaver =
    listSaver<List<Mark>, FloatArray>(
        save = { marks ->
            marks.map { mark -> mark.flatMap { listOf(it.x, it.y) }.toFloatArray() }
        },
        restore = { marks ->
            marks.map { mark -> List(mark.size / 2) { Offset(mark[2 * it], mark[2 * it + 1]) } }
        },
    )

/**
 * Over the whole screen: a finger draws on the [picture], which has the marks of [start]. Belongs
 * after the sheet it lies over. It says so when storing what was done [hasFailed].
 */
@Composable
fun MarkUp(
    picture: Bitmap,
    start: List<Mark>,
    onDone: (List<Mark>) -> Unit,
    onClose: () -> Unit,
    hasFailed: Boolean = false,
) {
    var marks by rememberSaveable(stateSaver = MarksSaver) { mutableStateOf(start) }
    // Undo brings them back.
    var cleared by rememberSaveable(stateSaver = MarksSaver) { mutableStateOf(emptyList()) }
    var isAsking by rememberSaveable { mutableStateOf(false) }
    val close = { if (marks == start) onClose() else isAsking = true }
    val canvas =
        @Composable { modifier: Modifier ->
            Box(modifier, contentAlignment = Alignment.Center) {
                Canvas(picture, marks) { marks = marks + listOf(it) }
            }
        }
    val buttons =
        @Composable {
            if (hasFailed) ErrorText(stringResource(R.string.feedback_not_saved))
            Row(
                Modifier.height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                val half = Modifier.weight(1f).fillMaxHeight()
                LineButton(
                    stringResource(R.string.undo),
                    {
                        if (marks.isNotEmpty()) marks = marks.dropLast(1)
                        else {
                            marks = cleared
                            cleared = emptyList()
                        }
                    },
                    half,
                    enabled = marks.isNotEmpty() || cleared.isNotEmpty(),
                )
                LineButton(
                    stringResource(R.string.feedback_clear),
                    {
                        cleared = marks
                        marks = emptyList()
                    },
                    half,
                    enabled = marks.isNotEmpty(),
                )
            }
            TwoButtons(
                stringResource(R.string.cancel),
                close,
                stringResource(R.string.feedback_done),
                { onDone(marks) },
            )
        }
    Dialog(
        close,
        DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        DarkBarIcons()
        BoxWithConstraints(
            Modifier.fillMaxSize()
                .background(Palette.ground)
                .safeDrawingPadding()
                .padding(Space.screen)
        ) {
            val gap = Arrangement.spacedBy(Space.gap)
            if (maxWidth > maxHeight) {
                Row(horizontalArrangement = gap) {
                    canvas(Modifier.weight(1f).fillMaxHeight())
                    Column(
                        Modifier.weight(1f).verticalScroll(rememberScrollState()),
                        verticalArrangement = gap,
                    ) {
                        buttons()
                    }
                }
            } else {
                Column(verticalArrangement = gap) {
                    canvas(Modifier.weight(1f).fillMaxWidth())
                    buttons()
                }
            }
        }
    }
    if (isAsking) {
        DeleteDialog(
            stringResource(R.string.discard_question),
            onDelete = onClose,
            onClose = { isAsking = false },
            action = stringResource(R.string.discard),
        )
    }
}

/** As over the screens, for a dialog of its own begins with light ones. */
@Composable
private fun DarkBarIcons() {
    val view = LocalView.current
    val window = (view.parent as? DialogWindowProvider)?.window ?: return
    SideEffect {
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = true
            isAppearanceLightNavigationBars = true
        }
    }
}

@Composable
private fun Canvas(picture: Bitmap, marks: List<Mark>, onMark: (Mark) -> Unit) {
    var drawn by remember { mutableStateOf<Mark>(emptyList()) }
    MarkedPicture(
        picture,
        if (drawn.isEmpty()) marks else marks + listOf(drawn),
        stringResource(R.string.feedback_draw),
        Modifier.pointerInput(Unit) {
            awaitEachGesture {
                val finger = awaitFirstDown()
                drawn = listOf(finger.position.within(size))
                while (true) {
                    val change = awaitPointerEvent().changes.find { it.id == finger.id }
                    if (change == null || !change.pressed) break
                    val point = change.position.within(size)
                    if (point != drawn.last()) drawn = drawn + point
                    change.consume()
                }
                onMark(drawn)
                drawn = emptyList()
            }
        },
    )
}

private fun Offset.within(size: IntSize) =
    Offset((x / size.width).coerceIn(0f, 1f), (y / size.height).coerceIn(0f, 1f))
