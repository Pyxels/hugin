package de.hugin.app.ui.checkins

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SheetState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.food.icon
import de.hugin.app.ui.food.label
import de.hugin.app.ui.habits.HabitCircle
import de.hugin.app.ui.habits.Mark
import de.hugin.app.ui.habits.TimerControls
import de.hugin.app.ui.habits.circleInset
import de.hugin.app.ui.habits.markSemantics
import de.hugin.app.ui.plan.ActionButtons
import de.hugin.app.ui.plan.DOT
import de.hugin.app.ui.plan.DayOfPlan
import de.hugin.app.ui.plan.PlanChanges
import de.hugin.app.ui.plan.SkipOnTimeOff
import de.hugin.app.ui.plan.TitleAndEffort
import de.hugin.app.ui.plan.outcomeText
import de.hugin.app.ui.plan.sizes
import de.hugin.app.ui.plan.timeOff
import de.hugin.app.ui.plan.timeOffUntil
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.CheckInMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.weight.WeightField
import de.hugin.app.ui.weight.input
import de.hugin.bridge.CheckInAnswer
import de.hugin.bridge.CheckInPain
import de.hugin.bridge.CheckInSheet
import de.hugin.bridge.CheckInTag
import de.hugin.bridge.DayMark
import de.hugin.bridge.HabitGoal
import de.hugin.bridge.HabitRow
import de.hugin.bridge.HabitToAvoid
import de.hugin.bridge.Meal
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.WeightForm
import java.time.LocalDate

/** The five faces, [more] below them, and once answered a way on or to delete it all. */
@Composable
internal fun RatingStep(
    rating: Int?,
    onRate: (Int) -> Unit,
    onNext: () -> Unit,
    onDelete: (() -> Unit)?,
    more: @Composable () -> Unit,
) {
    // Not for the answer just given: it goes on by itself.
    val wasAnswered = remember { rating != null }
    val wasThere = remember { onDelete != null }
    RatingAnswers(rating, onRate)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.tight).clearAndSetSemantics {},
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        listOf(RatingWords.first(), RatingWords.last()).forEach {
            Text(
                stringResource(it),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
        }
    }
    more()
    if (onDelete != null && wasThere) {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            DeleteButton(onClick = onDelete)
            SkipButton(isAnswered = wasAnswered, onNext, Modifier.weight(1f))
        }
    } else if (wasAnswered) SkipButton(isAnswered = true, onNext)
}

@Composable
internal fun RatingAnswers(rating: Int?, onRate: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth().selectableGroup()) {
        RatingWords.forEachIndexed { index, word ->
            val value = index + 1
            val isChosen = value == rating
            val description =
                stringResource(
                    R.string.rating_description,
                    stringResource(word),
                    value.toString(),
                )
            Box(
                Modifier.weight(1f)
                    .clip(MaterialTheme.shapes.small)
                    .selectable(isChosen, role = Role.RadioButton) { onRate(value) }
                    .semantics { contentDescription = description }
                    .padding(vertical = Space.gap),
                contentAlignment = Alignment.Center,
            ) {
                val ring = if (isChosen) Palette.accent else Color.Transparent
                Box(Modifier.border(ChartMark.ringLine, ring, CircleShape).padding(Space.tight)) {
                    // Smaller where five of them need it.
                    val size = Modifier.widthIn(max = CheckInMark.face).fillMaxWidth()
                    Canvas(size.aspectRatio(1f)) { ratingFace(value) }
                }
            }
        }
    }
}

/** Leads to the questions about pain, filled once there is some. */
@Composable
internal fun HurtButton(hurts: Boolean, onClick: () -> Unit) {
    Answer(
        stringResource(R.string.check_in_hurts),
        hurts,
        Modifier.fillMaxWidth()
            .heightIn(min = Space.touchTarget)
            .clip(CircleShape)
            .selectable(hurts, role = Role.Button, onClick = onClick),
    )
}

/** How much it hurts, and once told that nothing does any more. */
@Composable
internal fun PainStep(
    pain: CheckInPain?,
    onAnswer: (CheckInAnswer) -> Unit,
    onNext: () -> Unit,
) {
    val hurts = remember { pain != null && pain != CheckInPain.NONE }
    Column(
        Modifier.selectableGroup(),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        CheckInPain.entries
            .filter { it != CheckInPain.NONE || hurts }
            .forEach {
                val isChosen = it == pain
                Answer(
                    stringResource(it.answer),
                    isChosen,
                    Modifier.fillMaxWidth()
                        .heightIn(min = CheckInMark.answer)
                        .clip(CircleShape)
                        .selectable(isChosen, role = Role.RadioButton) {
                            onAnswer(CheckInAnswer.Pain(it))
                        },
                )
            }
    }
    if (hurts) SkipButton(isAnswered = true, onNext)
}

@Composable
internal fun PlaceStep(
    places: List<String>,
    place: String?,
    onAnswer: (CheckInAnswer) -> Unit,
    onSkip: () -> Unit,
) {
    var entering by rememberSaveable { mutableStateOf(false) }
    var typed by rememberSaveable { mutableStateOf("") }
    // The one of an older day may no longer be offered.
    val offered = if (place == null || place in places) places else listOf(place) + places
    AnswerFlow(Modifier.selectableGroup()) {
        offered.forEach {
            val isChosen = it == place
            Answer(
                it,
                isChosen,
                Modifier.heightIn(min = Space.touchTarget).clip(CircleShape).selectable(
                    isChosen,
                    role = Role.RadioButton,
                ) {
                    onAnswer(CheckInAnswer.Place(it))
                },
            )
        }
        if (!entering) MoreAnswer(stringResource(R.string.place_other)) { entering = true }
    }
    if (entering) {
        EntryField(
            stringResource(R.string.place_name),
            stringResource(R.string.check_in_next),
            typed,
            onChange = { typed = it },
            onEnter = { onAnswer(CheckInAnswer.Place(typed)) },
        )
    }
    SkipButton(isAnswered = place != null, onSkip)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun WeightStep(
    state: SheetState,
    form: WeightForm,
    isError: Boolean,
    onChange: () -> Unit,
    onAnswer: (CheckInAnswer) -> Unit,
    onSkip: () -> Unit,
) {
    var input by
        rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(form.input()) }
    val kg = input.text.toDoubleOrNull()
    fun save() {
        if (kg != null) onAnswer(CheckInAnswer.Weight(kg))
    }
    WeightField(
        state,
        input,
        isError,
        onChange = {
            if (it.text != input.text) onChange()
            input = it
        },
        onDone = ::save,
    )
    MainButton(stringResource(R.string.save), ::save, enabled = kg != null)
    SkipButton(isAnswered = form.logged, onSkip)
}

/** The tags and the note. [onDone] gets an own tag that is typed but not added yet, too. */
@Composable
internal fun NotesStep(
    core: Core,
    day: LocalDate,
    tags: List<CheckInTag>,
    savedNote: String,
    isLast: Boolean,
    onDone: (ownTag: String?, note: String, onSaved: () -> Unit) -> Unit,
) {
    var entering by rememberSaveable { mutableStateOf(false) }
    var typed by rememberSaveable { mutableStateOf("") }
    AnswerFlow {
        tags.forEach { tag ->
            Answer(
                tag.name,
                tag.chosen,
                Modifier.heightIn(min = Space.touchTarget).clip(CircleShape).toggleable(
                    tag.chosen,
                    role = Role.Checkbox,
                ) { chosen ->
                    core.send { it.setCheckInTag(day, tag.id, chosen) }
                },
            )
        }
        if (!entering) MoreAnswer(stringResource(R.string.tag_own)) { entering = true }
    }
    if (entering) {
        EntryField(
            stringResource(R.string.tag_name),
            stringResource(R.string.tag_add),
            typed,
            onChange = { typed = it },
            onEnter = {
                val name = typed
                // A second tap before the field is gone
                if (name.isBlank()) return@EntryField
                core.send { it.addCheckInTag(day, name) }
                typed = ""
                entering = false
            },
        )
    }
    var note by rememberSaveable { mutableStateOf(savedNote) }
    // What is typed is kept when the step or the app is left in another way than with the button.
    var kept by remember { mutableStateOf(savedNote) }
    val typedNote by rememberUpdatedState(note)
    LifecycleStartEffect(day) {
        onStopOrDispose {
            val last = typedNote
            if (last != kept) {
                kept = last
                core.send { it.saveCheckInNote(day, last) }
            }
        }
    }
    OutlinedTextField(
        note,
        { note = it },
        Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.check_in_note)) },
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences),
        shape = MaterialTheme.shapes.small,
    )
    MainButton(
        stringResource(if (isLast) R.string.check_in_done else R.string.check_in_next),
        {
            val saved = note
            onDone(typed.takeIf { it.isNotBlank() }, saved) { kept = saved }
        },
    )
}

/** Taps mark what happened. Leaving it out leaves the day free. */
@Composable
internal fun AvoidStep(
    timer: TimerControls,
    habits: List<HabitToAvoid>,
    day: LocalDate,
    onNext: () -> Unit,
) {
    Column(
        // On a day before its creation one goes with its mark.
        Modifier.ignoringTapsAfter(habits.map { it.id }, SETTLE_MILLIS),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        habits.forEach { AvoidAnswer(it, timer, day) }
        val happened = habits.any { it.state.times > 0u }
        MainButton(
            stringResource(if (happened) R.string.check_in_next else R.string.check_in_avoid_none),
            onNext,
        )
    }
}

@Composable
private fun AvoidAnswer(habit: HabitToAvoid, timer: TimerControls, day: LocalDate) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.weight(1f)
                .heightIn(min = CheckInMark.answer)
                .clip(CircleShape)
                .background(Palette.track)
                .clickable { timer.mark(habit.id, day, habit.state) }
                .markSemantics(habit.name, habit.state)
                .padding(horizontal = Space.card, vertical = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Mark(habit.state, enabled = true, IconSize.circle)
            Text(habit.name, style = MaterialTheme.typography.bodyLarge)
        }
        if (habit.state.goal is HabitGoal.AtMost) {
            // Also there with nothing to take: a second tap must not reach the answer.
            RoundButton(
                R.drawable.ic_minus,
                stringResource(R.string.avoid_take_one, habit.name),
                { timer.takeOne(habit.id, day) },
                color = Palette.track,
                enabled = habit.state.times > 0u,
            )
        }
    }
}

@Composable
internal fun OpenStep(
    core: Core,
    timer: TimerControls,
    sheet: CheckInSheet,
    day: LocalDate,
    today: LocalDate,
    onAddFood: (Meal) -> Unit,
    onOpenPlate: () -> Unit,
    onNext: () -> Unit,
) {
    // One that is ticked here stays, so that it can be taken back.
    val opened = rememberSaveable { ArrayList(sheet.habits.filter { !it.done }.map { it.id }) }
    val habits = sheet.habits.filter { !it.done || it.id in opened }
    val onPlate = sheet.onPlate.toInt()
    if (habits.isEmpty() && sheet.openMeals.isEmpty() && onPlate == 0) {
        Text(
            stringResource(R.string.open_done),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
    if (habits.isNotEmpty()) {
        Habits(stringResource(R.string.open_habits), habits, timer, day)
    }
    if (onPlate > 0) {
        Column {
            Label(stringResource(R.string.plate))
            FoodRow(
                R.drawable.ic_food,
                pluralStringResource(R.plurals.plate_not_logged, onPlate, onPlate),
                stringResource(R.string.plate_open),
                R.drawable.ic_chevron_right,
                Palette.muted,
                onOpenPlate,
            )
        }
    }
    if (sheet.openMeals.isNotEmpty()) {
        Column {
            Label(stringResource(R.string.open_meals))
            sheet.openMeals.forEach {
                val meal = stringResource(it.label)
                FoodRow(
                    it.icon,
                    meal,
                    stringResource(R.string.food_add_to, meal),
                    R.drawable.ic_plus,
                    Palette.accent,
                    onClick = { onAddFood(it) },
                )
            }
        }
    }
    sheet.isFoodIncomplete?.let { isIncomplete ->
        SwitchRow(
            stringResource(R.string.mark_incomplete),
            stringResource(R.string.mark_incomplete_about),
            isOn = isIncomplete,
            onChange = { isOn ->
                val mark = if (isOn) DayMark.INCOMPLETE else DayMark.COMPLETE
                core.send { it.markDay(day, mark, today) }
            },
        )
    }
    MainButton(stringResource(R.string.check_in_done), onNext)
}

@Composable
private fun FoodRow(
    @DrawableRes icon: Int,
    text: String,
    action: String,
    @DrawableRes end: Int,
    endTint: Color,
    onClick: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = Space.touchTarget)
            .clip(CircleShape)
            .clickable(onClickLabel = action, role = Role.Button, onClick = onClick),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.muted,
        )
        Text(
            text,
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyLarge,
        )
        Icon(
            painterResource(end),
            contentDescription = null,
            Modifier.padding(end = Space.tight).size(IconSize.large),
            tint = endTint,
        )
    }
}

@Composable
internal fun ResultStep(
    core: Core,
    garmin: Garmin,
    timer: TimerControls,
    sheet: CheckInSheet,
    plan: DayOfPlan?,
    changes: PlanChanges,
    onAskCoach: (() -> Unit)?,
    day: LocalDate,
    today: LocalDate,
) {
    val access by garmin.state.collectAsStateWithLifecycle()
    val signal = sheet.signal
    val garminState = access
    val checkIn = sheet.checkIn?.takeIf { it.isFinished }
    if (checkIn == null) return
    Column(
        // The signal comes with a sync and brings offers, and each choice puts another in its
        // place.
        Modifier.ignoringTapsAfter(
            listOf(signal?.level, plan, onAskCoach == null, changes.isWriting),
            SETTLE_MILLIS,
        ),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        if (signal != null) {
            SignalView(signal)
        } else if (garminState?.expiresOn != null) {
            if (day == today) {
                NightMissing(core, garmin, garminState, today)
                About(stringResource(R.string.night_missing_about))
            } else {
                About(stringResource(R.string.night_missing_past))
            }
        }
        val isToday = day == today
        if (isToday && checkIn.pain == CheckInPain.NOTICEABLE) {
            Text(
                stringResource(R.string.pain_ease),
                style = MaterialTheme.typography.titleMedium,
            )
        }
        plan?.let { TodaysTraining(it, changes) }
        if (onAskCoach != null) {
            LineButton(stringResource(R.string.coach_ask), onAskCoach, Modifier.fillMaxWidth())
        }
        if (sheet.habits.isEmpty()) {
            About(
                stringResource(
                    if (isToday) R.string.habits_none_due else R.string.habits_none_due_on
                )
            )
        } else {
            Habits(
                stringResource(if (isToday) R.string.habits_due_today else R.string.open_habits),
                sheet.habits,
                timer,
                day,
            )
        }
    }
}

/** What is to do today, and on a bad morning the choice to do less. */
@Composable
private fun TodaysTraining(plan: DayOfPlan, changes: PlanChanges) {
    val workouts = plan.training.day.workouts
    if (workouts.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        Label(stringResource(R.string.plan_training_today))
        plan.training.day.timeOff?.let {
            Text(it.name, style = MaterialTheme.typography.titleLarge)
            About(timeOffUntil(it.name, it.lastDay, plan.training.day.day))
        }
        workouts.forEach { workout ->
            TitleAndEffort(workout.workout, MaterialTheme.typography.titleLarge)
            val line = workout.workout.draft.sizes().joinToString(DOT)
            (workout.outcomeText() ?: line.takeIf { it.isNotEmpty() })?.let { About(it) }
            if (PlanDayAction.KEEP in workout.actions) {
                ActionButtons(
                    workout,
                    plan.easier,
                    changes,
                    onMove = {},
                    Modifier.padding(vertical = Space.tight),
                )
            }
            SkipOnTimeOff(workout, changes)
        }
    }
}

@Composable
private fun Habits(label: String, habits: List<HabitRow>, timer: TimerControls, day: LocalDate) {
    Column {
        Label(label)
        habits.forEach { habit ->
            Row(
                // The circle lines up with the label, not its touch target.
                Modifier.offset(x = -circleInset(IconSize.circle)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                HabitCircle(
                    habit.name,
                    habit.done,
                    enabled = true,
                    onTick = { timer.tick(habit.id, day, it) },
                )
                Text(habit.name, style = MaterialTheme.typography.bodyLarge)
            }
        }
    }
}

@Composable
private fun AnswerFlow(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    FlowRow(
        modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        content()
    }
}

/** An answer to tap, filled when it [isChosen]. The [modifier] makes it a button. */
@Composable
private fun Answer(text: String, isChosen: Boolean, modifier: Modifier) {
    Box(
        modifier
            .background(if (isChosen) Palette.accent else Palette.track)
            .padding(horizontal = Space.card, vertical = Space.gap),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text,
            color = if (isChosen) Palette.onAccent else Palette.text,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}

@Composable
private fun MoreAnswer(text: String, onClick: () -> Unit) {
    TextButton(onClick, Modifier.heightIn(min = Space.touchTarget)) { Text(text) }
}

/** A name to type, opened by a tap and therefore with the keyboard. */
@Composable
private fun EntryField(
    label: String,
    action: String,
    text: String,
    onChange: (String) -> Unit,
    onEnter: () -> Unit,
) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    fun enter() {
        if (text.isNotBlank()) onEnter()
    }
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OutlinedTextField(
            text,
            onChange,
            Modifier.weight(1f).focusRequester(focus),
            label = { Text(label) },
            singleLine = true,
            keyboardOptions =
                KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions { enter() },
            shape = MaterialTheme.shapes.small,
        )
        Button(
            ::enter,
            Modifier.heightIn(min = Space.touchTarget),
            enabled = text.isNotBlank(),
        ) {
            Text(action)
        }
    }
}

/** Leaves the step as it is. After Back there may be an answer already, which it keeps. */
@Composable
private fun SkipButton(isAnswered: Boolean, onSkip: () -> Unit, modifier: Modifier = Modifier) {
    TextButton(onSkip, modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
        Text(stringResource(if (isAnswered) R.string.check_in_next else R.string.check_in_skip))
    }
}
