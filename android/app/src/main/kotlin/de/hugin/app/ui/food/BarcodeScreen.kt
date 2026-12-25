package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import de.hugin.app.Asked
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.rememberSheetCloser
import de.hugin.app.ui.plan.SheetTitle
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.readCode

/** The longest barcode, with a digit for the outer pack. */
private const val MOST_DIGITS = 14

/**
 * Finds a product by its barcode, read by the camera or typed. When that fails, [onByHand] opens
 * the own-food form, with the code if it is one. The camera still reads while the screen closes, so
 * a code only counts while it [isOpen].
 */
@Composable
fun BarcodeScreen(
    finder: ProductFinder,
    isOpen: () -> Boolean,
    onBack: () -> Unit,
    onFound: (FoodLookup) -> Unit,
    onByHand: (code: String?) -> Unit,
) {
    var typed by rememberSaveable { mutableStateOf("") }
    finder.OnFound(onFound)
    val permission = rememberCameraPermission()
    val offline = finder.lookup?.takeIf { it.error is BridgeException.ProductsOffline }
    var closed by remember { mutableStateOf<Asked<FoodLookup>?>(null) }
    if (offline != null && offline !== closed) {
        OfflineSheet(
            onByHand = { onByHand(readCode(offline.text)) },
            onTryAgain = { finder.lookUp(offline.text) },
            onClose = { closed = offline },
        )
    }

    Scaffold { padding ->
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(stringResource(R.string.barcode_scan), onBack)
            if (permission.isGranted) {
                BarcodeCamera(onRead = { if (isOpen() && finder.scan(it)) typed = it })
            } else {
                NoCameraPermission(R.string.barcode_no_permission, permission)
            }
            CodeCard(
                typed,
                // An answer to another code says nothing about this one.
                finder.lookup?.takeIf { it.text == typed },
                onChange = { typed = it },
                onLookUp = { finder.lookUp(typed) },
                onByHand = { onByHand(readCode(typed)) },
            )
        }
    }
}

/** What to do about a new barcode without a connection. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun OfflineSheet(onByHand: () -> Unit, onTryAgain: () -> Unit, onClose: () -> Unit) {
    val closer = rememberSheetCloser(onClose)
    HuginSheet(onClose, closer.state) {
        Column {
            SheetTitle(stringResource(R.string.no_connection))
            About(stringResource(R.string.barcode_offline))
        }
        TwoButtons(
            stringResource(R.string.barcode_type_in),
            onNo = { closer.close(onByHand) },
            stringResource(R.string.barcode_try_again),
            onYes = { closer.close(onTryAgain) },
        )
    }
}

/** Hands over what the lookup found, once. */
@Composable
fun ProductFinder.OnFound(onFound: (FoodLookup) -> Unit) {
    val found = lookup?.answer ?: return
    LaunchedEffect(found) {
        // Back may have given it up since.
        if (lookup?.answer !== found) return@LaunchedEffect
        clear()
        onFound(found)
    }
}

@Composable
private fun CodeCard(
    typed: String,
    asked: Asked<FoodLookup>?,
    onChange: (String) -> Unit,
    onLookUp: () -> Unit,
    onByHand: () -> Unit,
) {
    val isWaiting = asked?.isWaiting == true
    HuginCard {
        OutlinedTextField(
            typed,
            { text -> onChange(text.filter { it in '0'..'9' }.take(MOST_DIGITS)) },
            Modifier.fillMaxWidth(),
            label = { Text(stringResource(R.string.barcode_number)) },
            isError = asked?.error is BridgeException.BarcodeInvalid,
            singleLine = true,
            keyboardOptions =
                KeyboardOptions(
                    keyboardType = KeyboardType.Number,
                    imeAction = ImeAction.Search,
                ),
            keyboardActions = KeyboardActions { if (typed.isNotEmpty()) onLookUp() },
            shape = MaterialTheme.shapes.small,
        )
        if (isWaiting) {
            Text(
                stringResource(R.string.barcode_looking_up),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        asked?.error?.let {
            ErrorText(it.text())
        }
        Button(
            onLookUp,
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = typed.isNotEmpty() && !isWaiting,
        ) {
            Text(stringResource(R.string.barcode_look_up))
        }
        if (asked?.error != null) {
            TextButton(onByHand, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.barcode_by_hand))
            }
        }
    }
}
