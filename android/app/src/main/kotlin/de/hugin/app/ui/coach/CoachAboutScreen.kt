package de.hugin.app.ui.coach

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.coachAboutLength
import de.hugin.bridge.mostCoachAbout
import kotlinx.coroutines.launch

/** The page about the user. The length and Save stay below what scrolls. */
@Composable
fun CoachAboutScreen(core: Core, onBack: () -> Unit) {
    val saved = core.query { it.coachAbout() }?.value
    // Null until it is changed.
    var typed by rememberSaveable { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    var isWriting by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    val text = typed ?: saved.orEmpty()
    val isChanged = saved != null && text != saved
    val back = askingBack(isChanged && !isWriting, onBack)
    LaunchedEffect(text) { error = null }

    Scaffold(Modifier.imePadding()) { padding ->
        if (saved == null) return@Scaffold
        Column(Modifier.fillMaxSize().padding(padding)) {
            Column(
                Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(Space.screen),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                SubHeader(stringResource(R.string.coach_page), back)
                Column(Modifier.padding(horizontal = Space.tight)) {
                    About(stringResource(R.string.coach_page_about))
                }
                OutlinedTextField(
                    text,
                    { typed = it },
                    Modifier.fillMaxWidth(),
                    placeholder = { Text(stringResource(R.string.coach_page_example)) },
                    textStyle = MaterialTheme.typography.bodyLarge,
                    keyboardOptions =
                        KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                    minLines = 4,
                    shape = MaterialTheme.shapes.small,
                )
            }
            val length = remember(text) { coachAboutLength(text) }
            val isTooLong = length > mostCoachAbout()
            Column(Modifier.padding(horizontal = Space.screen, vertical = Space.gap)) {
                error?.let { ErrorText(it.text()) }
                StartAndEnd(
                    Modifier.fillMaxWidth(),
                    end = {
                        Button(
                            {
                                isWriting = true
                                scope.launch {
                                    try {
                                        core.write { it.setCoachAbout(text) }
                                        onBack()
                                    } catch (e: BridgeException) {
                                        error = e
                                        isWriting = false
                                    }
                                }
                            },
                            Modifier.padding(start = Space.gap).heightIn(min = Space.touchTarget),
                            enabled = isChanged && !isTooLong && !isWriting,
                        ) {
                            Text(stringResource(R.string.save))
                        }
                    },
                ) {
                    Text(
                        stringResource(
                            R.string.coach_page_length,
                            length.toInt(),
                            mostCoachAbout().toInt(),
                        ),
                        Modifier.align(Alignment.Start),
                        color = if (isTooLong) Palette.error else Palette.muted,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }
    }
}
