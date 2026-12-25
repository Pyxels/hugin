package de.hugin.app.ui

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Backup
import de.hugin.app.CheckInReminders
import de.hugin.app.Claude
import de.hugin.app.ClaudeKey
import de.hugin.app.Coach
import de.hugin.app.Core
import de.hugin.app.Feedback
import de.hugin.app.FoodLogger
import de.hugin.app.Garmin
import de.hugin.app.HabitTimer
import de.hugin.app.LabelReader
import de.hugin.app.LogMessage
import de.hugin.app.MealReader
import de.hugin.app.Page
import de.hugin.app.PlanImport
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.Subject
import de.hugin.app.ui.checkins.CheckInOnDay
import de.hugin.app.ui.checkins.CheckInSettingsScreen
import de.hugin.app.ui.checkins.CheckInSheet
import de.hugin.app.ui.checkins.CheckInsScreen
import de.hugin.app.ui.coach.CoachAboutScreen
import de.hugin.app.ui.coach.CoachScreen
import de.hugin.app.ui.components.BottomBar
import de.hugin.app.ui.components.BottomBarHeight
import de.hugin.app.ui.components.MovingScreens
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.Tab
import de.hugin.app.ui.components.ignoringTaps
import de.hugin.app.ui.feedback.FeedbackHost
import de.hugin.app.ui.feedback.FeedbackScreen
import de.hugin.app.ui.feedback.ReportScreen
import de.hugin.app.ui.feedback.ReportsScreen
import de.hugin.app.ui.food.AddFoodScreen
import de.hugin.app.ui.food.AddSheet
import de.hugin.app.ui.food.AdjustScreen
import de.hugin.app.ui.food.BarcodeScreen
import de.hugin.app.ui.food.DescribeScreen
import de.hugin.app.ui.food.FoodEntrySheet
import de.hugin.app.ui.food.FoodFormScreen
import de.hugin.app.ui.food.FoodLinks
import de.hugin.app.ui.food.FoodScreen
import de.hugin.app.ui.food.LogFoodSheet
import de.hugin.app.ui.food.LogMessages
import de.hugin.app.ui.food.MealMoveSheet
import de.hugin.app.ui.food.MealOnDay
import de.hugin.app.ui.food.MyFoodsScreen
import de.hugin.app.ui.food.OpenFood
import de.hugin.app.ui.food.PlateQuestionSheet
import de.hugin.app.ui.food.PlateScreen
import de.hugin.app.ui.food.ProductStart
import de.hugin.app.ui.food.RecipeFormScreen
import de.hugin.app.ui.food.RecipeKeptDialog
import de.hugin.app.ui.food.SavedAmount
import de.hugin.app.ui.food.ToAdjust
import de.hugin.app.ui.food.ToMove
import de.hugin.app.ui.food.mealChoice
import de.hugin.app.ui.habits.DiscardTimerDialog
import de.hugin.app.ui.habits.HabitFormScreen
import de.hugin.app.ui.habits.HabitOrder
import de.hugin.app.ui.habits.HabitOrderScreen
import de.hugin.app.ui.habits.HabitSheet
import de.hugin.app.ui.habits.HabitsScreen
import de.hugin.app.ui.habits.rememberTimerControls
import de.hugin.app.ui.health.ActivitiesScreen
import de.hugin.app.ui.health.ActivityScreen
import de.hugin.app.ui.health.DayScreen
import de.hugin.app.ui.health.HealthLinks
import de.hugin.app.ui.health.HealthScreen
import de.hugin.app.ui.health.HealthWeekScreen
import de.hugin.app.ui.health.NightScreen
import de.hugin.app.ui.health.ValueScreen
import de.hugin.app.ui.plan.TrainingScreen
import de.hugin.app.ui.settings.ClaudeScreen
import de.hugin.app.ui.settings.FoodDataScreen
import de.hugin.app.ui.settings.GarminScreen
import de.hugin.app.ui.settings.SettingsScreen
import de.hugin.app.ui.settings.YourDataScreen
import de.hugin.app.ui.targets.FoodAndWeightScreen
import de.hugin.app.ui.targets.TargetChangesScreen
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.today.TodayScreen
import de.hugin.app.ui.weight.WeightOnDay
import de.hugin.app.ui.weight.WeightScreen
import de.hugin.app.ui.weight.WeightSheet
import de.hugin.app.words
import de.hugin.bridge.Adjusted
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.CheckInStep
import de.hugin.bridge.CoachReady
import de.hugin.bridge.Food
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.HealthMeasure
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.dayAt
import java.io.Serializable
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive

/** Today is at the bottom of the back stack, another tab over it, and the others over a tab. */
private sealed interface Screen : Page {
    data object Today : Screen

    data object Food : Screen

    data object Habits : Screen

    data object Health : Screen

    data object Activities : Screen

    /** One value over time. */
    data class HealthValue(val measure: HealthMeasure) : Screen

    data class HealthNight(val day: LocalDate) : Screen

    data class HealthActivity(val id: Long) : Screen

    data object HealthWeek : Screen

    data class HealthDay(val day: LocalDate) : Screen

    /**
     * Opens at [day], else at today, with the usual week over it when it [setsUp] a plan, or with
     * the [workout] of that day.
     */
    data class Training(
        val day: LocalDate? = null,
        val setsUp: Boolean = false,
        val workout: String? = null,
    ) : Screen

    /** Opens with the [question] in the field, if there is one, and to ask about the [week]. */
    data class Coach(val question: CoachReady? = null, val week: LocalDate? = null) : Screen

    data object CoachAbout : Screen

    /** [meal] is null while the clock decides. */
    data class AddFood(val meal: MealOnDay?) : Screen

    /** Food at another day than today. */
    data class FoodDay(val day: LocalDate) : Screen

    data object Plate : Screen

    data object Barcode : Screen

    data object Describe : Screen

    /**
     * [id] is null for a new food, which is that of a barcode with a [start], or begins with a
     * [name]. Saving opens the amount sheet.
     */
    data class FoodForm(
        val id: String?,
        val start: ProductStart? = null,
        val name: String = "",
    ) : Screen

    /** Over Add food, with the same [meal]. */
    data class MyFoods(val meal: MealOnDay?) : Screen

    /** [id] is null for a new recipe. Saving opens the amount sheet, unless it is of a [meal]. */
    data class RecipeForm(val id: String?, val meal: MealOnDay? = null) : Screen

    data class Adjust(val target: ToAdjust) : Screen

    data object FoodAndWeight : Screen

    data object TargetChanges : Screen

    data object Weight : Screen

    data object Settings : Screen

    data object Garmin : Screen

    data object Claude : Screen

    data object YourData : Screen

    data object FoodData : Screen

    data object Feedback : Screen

    data object Reports : Screen

    data class Report(val id: String) : Screen

    data object CheckIns : Screen

    data object CheckInSettings : Screen

    /** [id] is null for a new habit. */
    data class HabitForm(val id: String?) : Screen

    data object HabitOrder : Screen
}

/** What the habit sheet shows. The day stays when a new one begins. */
data class HabitOnDay(val id: String, val day: LocalDate) : Serializable

/** The entry of the food log in the sheet. */
private data class EntryOnDay(val id: String, val day: LocalDate) : Serializable

/**
 * A screen in the stack. The [key] keeps its state, and is a new one each time the screen is opened
 * anew: the one before may still be below it or on its way out. A tab keeps its own.
 */
private data class OpenScreen(val screen: Screen, val key: Int) : Serializable

/** A screen at its [depth] in the stack. */
private data class ShownScreen(val screen: Screen, val key: Int, val depth: Int)

/** The check-in in the sheet. Add food can cover it: it comes back with the screen it is [over]. */
private data class OpenCheckIn(val checkIn: CheckInOnDay, val over: Screen) : Serializable

private fun Screen.isTab() =
    this == Screen.Today || this == Screen.Food || this == Screen.Habits || this == Screen.Health

/** Whether it shows what the plate has to say in its own place. */
private fun Screen.saysPlate() =
    this is Screen.AddFood || this is Screen.MyFoods || this == Screen.Plate

/**
 * Opens the core, then shows the screens, or what went wrong until the app comes back.
 * [habitToOpen] and [checkInToOpen] were tapped in a notification.
 */
@Composable
fun App(
    core: Core,
    foodLogger: FoodLogger,
    productFinder: ProductFinder,
    backup: Backup,
    planImport: PlanImport,
    garmin: Garmin,
    claude: Claude,
    labelReader: LabelReader,
    mealReader: MealReader,
    coach: Coach,
    habitTimer: HabitTimer,
    reminders: CheckInReminders,
    feedback: Feedback,
    habitToOpen: HabitOnDay?,
    onHabitOpened: () -> Unit,
    checkInToOpen: CheckInOnDay?,
    onCheckInOpened: () -> Unit,
) {
    val now = core.about(Subject.Day).timeOfBegunDay()
    val failure by core.failure.collectAsStateWithLifecycle()
    LifecycleResumeEffect(core) {
        core.retry()
        onPauseOrDispose {}
    }
    LifecycleStartEffect(garmin, habitTimer, reminders) {
        garmin.onAppShown()
        habitTimer.onShown()
        reminders.onShown()
        onStopOrDispose { garmin.onAppHidden() }
    }
    Refusal(core)
    failure?.let {
        Text(
            stringResource(
                R.string.read_failed,
                (it as? BridgeException.Store)?.v1 ?: it.toString(),
            ),
            Modifier.safeDrawingPadding().padding(Space.screen),
        )
        return
    }
    if (now != null) {
        FeedbackHost(feedback) {
            Screens(
                core,
                now,
                foodLogger,
                productFinder,
                backup,
                planImport,
                garmin,
                claude,
                labelReader,
                mealReader,
                coach,
                habitTimer,
                reminders,
                feedback,
                habitToOpen,
                onHabitOpened,
                checkInToOpen,
                onCheckInOpened,
            )
        }
    }
}

/** Says why a write was refused. A toast, for a sheet would cover a snackbar. */
@Composable
private fun Refusal(core: Core) {
    val refusal by core.refusal.collectAsStateWithLifecycle()
    val context = LocalContext.current
    refusal?.let {
        val text = it.text()
        LaunchedEffect(it) {
            Toast.makeText(context, text, Toast.LENGTH_SHORT).show()
            core.refusalShown()
        }
    }
}

@Composable
private fun Screens(
    core: Core,
    now: LocalDateTime,
    foodLogger: FoodLogger,
    productFinder: ProductFinder,
    backup: Backup,
    planImport: PlanImport,
    garmin: Garmin,
    claude: Claude,
    labelReader: LabelReader,
    mealReader: MealReader,
    coach: Coach,
    habitTimer: HabitTimer,
    reminders: CheckInReminders,
    feedback: Feedback,
    habitToOpen: HabitOnDay?,
    onHabitOpened: () -> Unit,
    checkInToOpen: CheckInOnDay?,
    onCheckInOpened: () -> Unit,
) {
    val today = dayAt(now)
    val timer = rememberTimerControls(core.about(Subject.Habit), habitTimer, today)
    val access by claude.state.collectAsStateWithLifecycle()
    val garminState by garmin.state.collectAsStateWithLifecycle()
    // The pages of Health wait until it is known whether there is a key.
    val moment = garminState?.let { HealthMoment(today, now, it.expiresOn != null) }

    var openScreens by rememberSaveable { mutableStateOf(listOf(OpenScreen(Screen.Today, 0))) }
    val stack by remember { derivedStateOf { openScreens.map { it.screen } } }
    var adding by rememberSaveable { mutableStateOf(false) }
    // What was picked in Add food or on its plate, for both. Kept until Add food opens anew.
    var mealPick by rememberSaveable { mutableStateOf<MealOnDay?>(null) }
    var foodSheet by rememberSaveable { mutableStateOf<OpenFood?>(null) }
    var moveSheet by rememberSaveable { mutableStateOf<ToMove?>(null) }
    var entrySheet by rememberSaveable { mutableStateOf<EntryOnDay?>(null) }
    var recipeKept by rememberSaveable { mutableStateOf(false) }
    // Not saved: it would be old news after Android ended the app.
    var savedRecipe by remember { mutableStateOf<Screen.RecipeForm?>(null) }
    var weightSheet by rememberSaveable { mutableStateOf<WeightOnDay?>(null) }
    val logWeight = { weightSheet = WeightOnDay(today, isEntry = false) }
    var habitSheet by rememberSaveable { mutableStateOf<HabitOnDay?>(null) }
    LaunchedEffect(habitToOpen) {
        if (habitToOpen != null) {
            habitSheet = habitToOpen
            onHabitOpened()
        }
    }
    var checkIn by rememberSaveable { mutableStateOf<OpenCheckIn?>(null) }
    // Its card on Today was hidden, which can be undone for a moment.
    var dismissedCheckIn by rememberSaveable { mutableStateOf<CheckInOnDay?>(null) }
    fun openCheckIn(opened: CheckInOnDay) {
        checkIn = OpenCheckIn(opened, over = stack.last())
    }
    LaunchedEffect(checkInToOpen) {
        if (checkInToOpen != null) {
            openCheckIn(checkInToOpen)
            onCheckInOpened()
        }
    }
    val askPermission = rememberPermissionRequest(onResult = {})
    LaunchedEffect(backup, reminders, askPermission) {
        backup.replaced.collect { if (reminders.lackPermission()) askPermission() }
    }
    // Keeps the scroll position and choices of the screens under the current one, and of the tabs.
    val states = rememberSaveableStateHolder()
    var lastKey by rememberSaveable { mutableIntStateOf(0) }
    val tabKeys = rememberSaveable { hashMapOf<Screen, Int>(Screen.Today to 0) }
    fun shownAt(depth: Int) = openScreens[depth].let { ShownScreen(it.screen, it.key, depth) }

    /** Those of [next] that stay keep their key, in the order of the stack. */
    fun keyed(next: List<Screen>): List<OpenScreen> {
        var rest = openScreens
        return next.map { screen ->
            if (screen.isTab())
                return@map OpenScreen(screen, tabKeys.getOrPut(screen) { ++lastKey })
            val at = rest.indexOfFirst { it.screen == screen }
            if (at < 0) return@map OpenScreen(screen, ++lastKey)
            rest[at].also { rest = rest.drop(at + 1) }
        }
    }

    fun show(next: List<Screen>) {
        val opened = keyed(next)
        (openScreens - opened.toSet())
            .filterNot { it.screen.isTab() }
            .forEach { states.removeState(it.key) }
        // What was logged or saved is only news on the screen it was done from or led to.
        if (stack.last() != next.last()) {
            foodLogger.clear()
            productFinder.clear()
            savedRecipe = null
            dismissedCheckIn = null
        }
        if (checkIn?.over !in next) checkIn = null
        val addFood = next.lastOrNull { it is Screen.AddFood }
        if (addFood != null && addFood != stack.lastOrNull { it is Screen.AddFood }) mealPick = null
        openScreens = opened
    }
    fun open(screen: Screen) {
        if (stack.last() != screen) show(stack + screen)
    }
    fun openTab(tab: Tab) =
        show(
            when (tab) {
                Tab.Today -> listOf(Screen.Today)
                Tab.Food -> listOf(Screen.Today, Screen.Food)
                Tab.Habits -> listOf(Screen.Today, Screen.Habits)
                Tab.Health -> listOf(Screen.Today, Screen.Health)
            }
        )
    /** The cards that lead there are about today, whatever day the tab showed before. */
    fun openFoodToday() {
        tabKeys.remove(Screen.Food)?.let(states::removeState)
        openTab(Tab.Food)
    }
    val goBack = { if (stack.size > 1) show(stack.dropLast(1)) }
    // Add food and the plate close once it is logged, with all that is over them.
    val logged = foodLogger.message as? LogMessage.Logged
    LaunchedEffect(foodLogger.message) {
        // These messages lie below the sheet of the plus.
        if (logged != null || foodLogger.message is LogMessage.Refused) adding = false
    }
    var isLogSettling by remember { mutableStateOf(false) }
    LaunchedEffect(logged) {
        val before = stack.takeWhile { it !is Screen.AddFood && it != Screen.Plate }
        if (logged == null || before.size == stack.size) return@LaunchedEffect
        foodSheet = null
        show(before)
        foodLogger.offerUndo(logged)
        isLogSettling = true
        try {
            delay(SETTLE_MILLIS)
        } finally {
            isLogSettling = false
        }
    }
    // Where all that adds food puts it, as it is chosen in Add food.
    val addsTo = stack.lastOrNull { it is Screen.AddFood } as Screen.AddFood?
    val choice = mealChoice(addsTo?.meal, mealPick, now) { mealPick = it }
    fun openForm(start: ProductStart?) =
        show(stack.filterNot { it == Screen.Barcode } + Screen.FoodForm(null, start))
    fun openFound(found: FoodLookup) =
        when (found) {
            is FoodLookup.Food -> {
                show(stack.filterNot { it == Screen.Barcode })
                foodSheet = OpenFood(found.id)
            }
            is FoodLookup.Form -> openForm(ProductStart(found.code, found.prefill))
        }
    fun onAdjusted(adjusted: Adjusted, added: LogMessage.Added?) {
        goBack()
        recipeKept = adjusted == Adjusted.RECIPE_KEPT
        added?.let(foodLogger::offerUndo)
    }
    /** Photo or text for the meal of Add food, which is opened below it for a [meal]. */
    fun describe(meal: MealOnDay? = null) {
        when (access?.key ?: return) {
            ClaudeKey.STORED -> {
                mealReader.start()
                val below = if (meal == null) stack else stack + Screen.AddFood(meal)
                if (stack.last() != Screen.Describe) show(below + Screen.Describe)
            }
            // Add food says itself that a key is missing.
            ClaudeKey.NONE if meal == null -> open(Screen.Claude)
            else -> claude.isSetUpOffered = true
        }
    }
    fun foodLinks(isOpen: () -> Boolean) =
        FoodLinks(
            onAdd = { open(Screen.AddFood(it)) },
            onOpen = { id, day -> entrySheet = EntryOnDay(id, day) },
            onMove = { moveSheet = it },
            onBarcode = { if (isOpen()) show(stack + Screen.AddFood(it) + Screen.Barcode) },
            onDescribe = { if (isOpen()) describe(it) },
            onOpenPlate = { open(Screen.Plate) },
            onOpenWeek = { open(Screen.FoodAndWeight) },
            onLogWeight = logWeight,
            onOpenTraining = { open(Screen.Training(it)) },
            onSaveAsRecipe = { open(Screen.RecipeForm(null, it)) },
        )
    val openData = {
        backup.clear()
        planImport.clear()
        open(Screen.YourData)
    }
    val bottomBar =
        @Composable { tab: Tab ->
            BottomBar(tab, onTab = ::openTab, onAdd = { adding = true })
        }

    // The page that is open in a screen with several, by the key of the screen.
    var pages by rememberSaveable { mutableStateOf(mapOf<Int, String>()) }
    val page =
        openScreens.last().let {
            // Null until such a screen has said it.
            val hasPages = it.screen is Screen.Training || it.screen is Screen.Coach
            if (hasPages) pages[it.key] else it.screen.words()
        }
    LaunchedEffect(page) { page?.let(feedback.steps::opened) }
    // The amount sheet gets Back itself only once its window is up.
    BackHandler(foodSheet != null) { foodSheet = null }
    val top = stack.lastIndex
    // The second of two taps on "Log" must not reach what is revealed.
    Box(Modifier.ignoringTaps(isLogSettling)) {
        MovingScreens(
            remember(openScreens) { shownAt(top) },
            previous =
                remember(openScreens) { if (top > 0) shownAt(top - 1) else null }
                    .takeIf { foodSheet == null },
            onBack = goBack,
            id = { it.key },
            direction = { from, to ->
                if (from.screen.isTab() && to.screen.isTab()) 0
                else if (to.depth < from.depth) -1 else 1
            },
        ) { (screen, key) ->
            // What a screen still writes when it is left must not lead anywhere.
            val isOpen = { openScreens.last().key == key }
            val back = { if (isOpen()) goBack() }
            states.SaveableStateProvider(key) {
                when (screen) {
                    Screen.Today ->
                        TodayScreen(
                            core = core.about(Subject.CheckIn),
                            logger = foodLogger,
                            garmin = garmin,
                            timer = timer,
                            now = now,
                            bottomBar = { bottomBar(Tab.Today) },
                            onOpenFood = ::openFoodToday,
                            onOpenPlate = { open(Screen.Plate) },
                            onOpenTraining = { open(Screen.Training(setsUp = it)) },
                            onOpenHealth = { openTab(Tab.Health) },
                            onOpenFoodAndWeight = { open(Screen.FoodAndWeight) },
                            onLogWeight = logWeight,
                            onOpenHabit = { id, day -> habitSheet = HabitOnDay(id, day) },
                            onOpenHabits = { openTab(Tab.Habits) },
                            onNewHabit = { open(Screen.HabitForm(id = null)) },
                            onOpenSettings = { open(Screen.Settings) },
                            onOpenGarmin = { open(Screen.Garmin) },
                            onOpenData = openData,
                            // Not in place of the one that a tap just before opened.
                            onOpenCheckIn = {
                                if (checkIn?.over != stack.last()) openCheckIn(it)
                            },
                            onOpenPastCheckIns = { open(Screen.CheckIns) },
                            dismissed = dismissedCheckIn,
                            onDismissed = {
                                // One message takes the place of the other.
                                foodLogger.clear()
                                dismissedCheckIn = it
                            },
                        )
                    Screen.Food,
                    is Screen.FoodDay ->
                        FoodScreen(
                            core = core.about(Subject.Food),
                            logger = foodLogger,
                            now = now,
                            start = (screen as? Screen.FoodDay)?.day,
                            bottomBar = { bottomBar(Tab.Food) },
                            links = foodLinks(isOpen),
                            isRecipeSaved = savedRecipe != null,
                            onOpenRecipe = { savedRecipe?.let(::open) },
                            onRecipeSeen = { savedRecipe = null },
                        )
                    is Screen.AddFood ->
                        AddFoodScreen(
                            core = core.about(Subject.Food),
                            logger = foodLogger,
                            finder = productFinder,
                            choice = mealChoice(screen.meal, mealPick, now) { mealPick = it },
                            now = now,
                            needsKey = access?.let { it.key != ClaudeKey.STORED } == true,
                            onClose = back,
                            onOpen = {
                                // What is still looked up must not take the place of this sheet.
                                productFinder.clear()
                                foodSheet = it
                            },
                            onFound = ::openFound,
                            onBarcode = { open(Screen.Barcode) },
                            onDescribe = { describe() },
                            onNewFood = { name -> open(Screen.FoodForm(null, name = name)) },
                            onMyFoods = { open(Screen.MyFoods(screen.meal)) },
                            onPlate = { open(Screen.Plate) },
                        )
                    Screen.Plate ->
                        PlateScreen(
                            core = core.about(Subject.Food),
                            logger = foodLogger,
                            now = now,
                            onBack = back,
                            onAddFood = {
                                // Back to where it was opened from, or for the meal of the plate.
                                if (choice.meal == it && addsTo != null) back()
                                else open(Screen.AddFood(it))
                            },
                        )
                    Screen.Barcode ->
                        BarcodeScreen(
                            finder = productFinder,
                            isOpen = isOpen,
                            onBack = back,
                            onFound = ::openFound,
                            onByHand = { code -> openForm(code?.let { ProductStart(it) }) },
                        )
                    Screen.Describe ->
                        DescribeScreen(
                            core = core.about(Subject.Food),
                            finder = productFinder,
                            labels = labelReader,
                            reader = mealReader,
                            choice = choice,
                            now = now,
                            onBack = back,
                            onAdded = {
                                back()
                                foodLogger.offerUndo(it)
                            },
                        )
                    is Screen.FoodForm ->
                        FoodFormScreen(
                            core = core.about(Subject.Food),
                            labels = labelReader,
                            id = screen.id,
                            start = screen.start,
                            name = screen.name,
                            onBack = back,
                            onSaved = {
                                if (isOpen()) {
                                    goBack()
                                    foodSheet = OpenFood(it)
                                }
                            },
                        )
                    is Screen.MyFoods ->
                        MyFoodsScreen(
                            core = core.about(Subject.Food),
                            logger = foodLogger,
                            meal = mealChoice(screen.meal, mealPick, now) {}.meal,
                            now = now,
                            onBack = back,
                            onOpen = { foodSheet = it },
                            onNewFood = { name -> open(Screen.FoodForm(null, name = name)) },
                            onNewRecipe = { open(Screen.RecipeForm(id = null)) },
                            onPlate = { open(Screen.Plate) },
                        )
                    is Screen.RecipeForm ->
                        RecipeFormScreen(
                            core = core.about(Subject.Food),
                            finder = productFinder,
                            labels = labelReader,
                            id = screen.id,
                            meal = screen.meal,
                            onBack = back,
                            onSaved = {
                                if (isOpen()) {
                                    goBack()
                                    if (screen.meal == null) foodSheet = OpenFood(it)
                                    else if (screen.id == null) savedRecipe = screen.copy(id = it)
                                }
                            },
                        )
                    is Screen.Adjust ->
                        AdjustScreen(
                            core = core.about(Subject.Food),
                            finder = productFinder,
                            labels = labelReader,
                            target = screen.target,
                            now = now,
                            onBack = back,
                            onSaved = { adjusted, added ->
                                if (isOpen()) onAdjusted(adjusted, added)
                            },
                        )
                    Screen.Habits ->
                        HabitsScreen(
                            core = core.about(Subject.Habit),
                            timer = timer,
                            today = today,
                            bottomBar = { bottomBar(Tab.Habits) },
                            onOpen = { id, day -> habitSheet = HabitOnDay(id, day) },
                            onEdit = { open(Screen.HabitForm(it)) },
                            onNew = { open(Screen.HabitForm(id = null)) },
                            onOrder = { open(Screen.HabitOrder) },
                        )
                    Screen.Health ->
                        HealthScreen(
                            core = core.about(Subject.Coach),
                            garmin = garmin,
                            claude = claude,
                            now = now,
                            moment = moment,
                            bottomBar = { bottomBar(Tab.Health) },
                            links =
                                HealthLinks(
                                    onOpenGarmin = { open(Screen.Garmin) },
                                    onOpenTraining = { open(Screen.Training(setsUp = it)) },
                                    onReviewWeek = { open(Screen.Coach(CoachReady.REVIEW_WEEK)) },
                                    onOpenCheckIn = {
                                        openCheckIn(CheckInOnDay(today, CheckInPart.MORNING))
                                    },
                                    onOpenValue = { open(Screen.HealthValue(it)) },
                                    onOpenNight = { open(Screen.HealthNight(it)) },
                                    onOpenActivity = { open(Screen.HealthActivity(it)) },
                                    onOpenWeek = { open(Screen.HealthWeek) },
                                    onOpenActivities = { open(Screen.Activities) },
                                    onOpenPastCheckIns = { open(Screen.CheckIns) },
                                ),
                        )
                    is Screen.HealthValue ->
                        moment?.let {
                            ValueScreen(
                                core = core,
                                measure = screen.measure,
                                moment = it,
                                onBack = back,
                                onOpenDay = { day -> open(Screen.HealthDay(day)) },
                            )
                        }
                    is Screen.HealthNight ->
                        moment?.let {
                            NightScreen(
                                core = core,
                                day = screen.day,
                                moment = it,
                                onBack = back,
                                onOpenSleep = { open(Screen.HealthValue(HealthMeasure.SLEEP)) },
                            )
                        }
                    is Screen.HealthActivity ->
                        moment?.let {
                            ActivityScreen(
                                core = core,
                                id = screen.id,
                                moment = it,
                                onBack = back,
                                onOpenWorkout = { id, day ->
                                    open(Screen.Training(day, workout = id))
                                },
                            )
                        }
                    Screen.HealthWeek ->
                        moment?.let {
                            HealthWeekScreen(
                                core = core,
                                claude = claude,
                                moment = it,
                                onBack = back,
                                onOpenDay = { day -> open(Screen.HealthDay(day)) },
                                onOpenValue = { measure -> open(Screen.HealthValue(measure)) },
                                onReview = { week ->
                                    open(Screen.Coach(CoachReady.REVIEW_WEEK, week))
                                },
                            )
                        }
                    is Screen.HealthDay ->
                        moment?.let {
                            DayScreen(
                                core = core,
                                day = screen.day,
                                moment = it,
                                onBack = back,
                                onOpenNight = { day -> open(Screen.HealthNight(day)) },
                                onOpenActivity = { id -> open(Screen.HealthActivity(id)) },
                                onOpenCheckIn = { day, part ->
                                    openCheckIn(CheckInOnDay(day, part, CheckInStep.RATING))
                                },
                            )
                        }
                    is Screen.Training ->
                        TrainingScreen(
                            core = core.about(Subject.Plan),
                            now = now,
                            day = screen.day,
                            setsUp = screen.setsUp,
                            workout = screen.workout,
                            onPage = { pages = pages + (key to it) },
                            onBack = back,
                            onImport = openData,
                            onOpenCoach = { open(Screen.Coach(week = it)) },
                            onOpenFood = ::openFoodToday,
                        )
                    is Screen.Coach ->
                        CoachScreen(
                            core = core.about(Subject.Coach),
                            coach = coach,
                            today = today,
                            question = screen.question,
                            week = screen.week,
                            onPage = { pages = pages + (key to it) },
                            onBack = back,
                            onOpenClaude = { open(Screen.Claude) },
                            onOpenAbout = { open(Screen.CoachAbout) },
                        )
                    Screen.CoachAbout -> CoachAboutScreen(core.about(Subject.Coach), onBack = back)
                    Screen.Activities ->
                        ActivitiesScreen(
                            core = core,
                            today = today,
                            onBack = back,
                            onOpen = { open(Screen.HealthActivity(it)) },
                        )
                    Screen.FoodAndWeight ->
                        FoodAndWeightScreen(
                            core = core.about(Subject.Target),
                            today = today,
                            onBack = back,
                            onLogWeight = logWeight,
                            onOpenDay = { open(Screen.FoodDay(it)) },
                            onOpenChanges = { open(Screen.TargetChanges) },
                            onOpenWeighIns = { open(Screen.Weight) },
                        )
                    Screen.TargetChanges -> TargetChangesScreen(core, today, onBack = back)
                    Screen.Weight ->
                        WeightScreen(
                            core = core,
                            today = today,
                            onBack = back,
                            onLog = logWeight,
                            onEdit = { weightSheet = WeightOnDay(it, isEntry = true) },
                        )
                    Screen.Settings ->
                        SettingsScreen(
                            core = core,
                            garmin = garmin,
                            claude = claude,
                            now = now,
                            onBack = back,
                            onOpenGarmin = { open(Screen.Garmin) },
                            onOpenClaude = { open(Screen.Claude) },
                            onOpenFoodAndWeight = { open(Screen.FoodAndWeight) },
                            onOpenData = openData,
                            onOpenFoodData = { open(Screen.FoodData) },
                            isFeedbackOn = feedback.isOn,
                            onOpenFeedback = { open(Screen.Feedback) },
                            onOpenCheckIns = { open(Screen.CheckInSettings) },
                        )
                    Screen.Garmin ->
                        GarminScreen(core.about(Subject.Garmin), garmin, now, onBack = back)
                    Screen.Claude ->
                        ClaudeScreen(
                            core = core.about(Subject.Claude),
                            claude = claude,
                            today = today,
                            onBack = back,
                            onOpenAbout = { open(Screen.CoachAbout) },
                        )
                    Screen.YourData ->
                        YourDataScreen(core, backup, planImport, today, onBack = back)
                    Screen.FoodData -> FoodDataScreen(onBack = back)
                    Screen.Feedback ->
                        FeedbackScreen(
                            feedback,
                            onBack = back,
                            onOpenReports = {
                                feedback.forgetZip()
                                open(Screen.Reports)
                            },
                        )
                    Screen.Reports ->
                        ReportsScreen(
                            feedback,
                            today,
                            onBack = back,
                            onOpen = { open(Screen.Report(it)) },
                        )
                    is Screen.Report -> ReportScreen(feedback, screen.id, onBack = back)
                    Screen.CheckIns ->
                        CheckInsScreen(
                            core = core,
                            today = today,
                            onBack = back,
                            onOpen = { open(Screen.HealthDay(it)) },
                        )
                    Screen.CheckInSettings ->
                        CheckInSettingsScreen(
                            core = core.about(Subject.CheckIn),
                            reminders = reminders,
                            onBack = back,
                            onOpenPast = { open(Screen.CheckIns) },
                        )
                    Screen.HabitOrder ->
                        HabitOrderScreen(core.about(Subject.Habit), today, onBack = back)
                    is Screen.HabitForm ->
                        HabitFormScreen(
                            core = core.about(Subject.Habit),
                            garmin = garmin,
                            id = screen.id,
                            today = today,
                            onBack = back,
                            onOpenGarmin = { open(Screen.Garmin) },
                            onDeleted = { show(stack.filterNot { it == screen }) },
                        )
                }
            }
        }
        LoggedMessage(
            foodLogger,
            // A check-in would lie over it, and says it itself, as do the screens of the plate.
            isShown = !stack.last().saysPlate() && checkIn?.over != stack.last(),
            isOverTabs = stack.last().let { it.isTab() || it is Screen.FoodDay },
        )
    }
    if (adding) {
        AddSheet(
            core = core.about(Subject.Food),
            logger = foodLogger,
            now = now,
            onOpenPlate = {
                adding = false
                open(Screen.Plate)
            },
            onFood = {
                adding = false
                open(Screen.AddFood(meal = null))
            },
            onWeight = {
                adding = false
                logWeight()
            },
            onClose = { adding = false },
        )
    }
    foodSheet?.let { food ->
        key(food.id) {
            LogFoodSheet(
                core = core.about(Subject.Food),
                open = food,
                mealAtStart = choice.meal,
                now = now,
                onEditFood = { isRecipe ->
                    foodSheet = null
                    open(if (isRecipe) Screen.RecipeForm(food.id) else Screen.FoodForm(food.id))
                },
                onAdjust = { meal, amount ->
                    foodSheet = null
                    val target = ToAdjust(food.id, meal, isLogged = false, SavedAmount(amount))
                    open(Screen.Adjust(target))
                },
                onAdded = foodLogger::offerUndo,
                onClose = { foodSheet = null },
            )
        }
    }
    entrySheet?.let { (id, day) ->
        key(id) {
            FoodEntrySheet(
                core = core.about(Subject.Food),
                id = id,
                day = day,
                now = now,
                onMove = {
                    entrySheet = null
                    moveSheet = it
                },
                onAdjust = { meal, amount ->
                    entrySheet = null
                    val place = MealOnDay(day, meal)
                    val target = ToAdjust(id, place, isLogged = true, SavedAmount(amount))
                    open(Screen.Adjust(target))
                },
                onClose = { entrySheet = null },
            )
        }
    }
    MealMoveSheet(
        core.about(Subject.Food),
        foodLogger,
        moveSheet,
        today,
        onClose = { moveSheet = null },
    )
    val question = foodLogger.question
    PlateQuestionSheet(
        core.about(Subject.Food),
        question?.on,
        question?.added?.place ?: choice.meal.place,
        question?.added?.name,
        now,
        onAnswer = { first -> question?.let { foodLogger.answer(it, first) } },
        onClose = { question?.let(foodLogger::endQuestion) },
    )
    if (recipeKept) RecipeKeptDialog(onClose = { recipeKept = false })
    weightSheet?.let {
        WeightSheet(core.about(Subject.Weight), it, today, onClose = { weightSheet = null })
    }
    habitSheet?.let { (id, day) ->
        key(id) {
            HabitSheet(
                core = core.about(Subject.Habit),
                timer = timer,
                id = id,
                day = day,
                today = today,
                onPickDay = { habitSheet = HabitOnDay(id, it) },
                onEdit = {
                    habitSheet = null
                    open(Screen.HabitForm(id))
                },
                onClose = { habitSheet = null },
            )
        }
    }
    checkIn
        ?.takeIf { it.over == stack.last() && !isLogSettling }
        ?.let { opened ->
            val shown = opened.checkIn
            key(shown.day, shown.part) {
                CheckInSheet(
                    core = core.about(Subject.CheckIn),
                    garmin = garmin,
                    timer = timer,
                    checkIn = shown,
                    now = now,
                    message = {
                        val snackbar = remember { SnackbarHostState() }
                        LogMessages(foodLogger, snackbar, ofLog = true)
                        SnackbarHost(snackbar)
                    },
                    onStep = {
                        checkIn = opened.copy(checkIn = shown.copy(step = it, rating = null))
                    },
                    onAddFood = { meal ->
                        val food = Screen.AddFood(MealOnDay(shown.day, meal))
                        // A reminder can have opened the sheet over that very screen. The second
                        // tap of a double tap finds it on top too, and leaves the sheet for Back.
                        if (opened.over == food) checkIn = null else open(food)
                    },
                    onAskCoach =
                        { question: CoachReady ->
                                val coachScreen = Screen.Coach(question)
                                if (opened.over == coachScreen) checkIn = null
                                else open(coachScreen)
                            }
                            .takeIf { access?.key == ClaudeKey.STORED },
                    onOpenPlate = {
                        if (opened.over == Screen.Plate) checkIn = null else open(Screen.Plate)
                    },
                    onClose = { checkIn = null },
                )
            }
        }
    if (claude.isSetUpOffered) {
        ClaudeSetUp(
            isKeyUnreadable = access?.key == ClaudeKey.UNREADABLE,
            onSetUp = {
                claude.isSetUpOffered = false
                open(Screen.Claude)
            },
            onClose = { claude.isSetUpOffered = false },
        )
    }
    DiscardTimerDialog(timer)
}

/** Says that the plate was logged, with Undo, on whatever screen was below Add food. */
@Composable
private fun LoggedMessage(logger: FoodLogger, isShown: Boolean, isOverTabs: Boolean) {
    val snackbar = remember { SnackbarHostState() }
    if (isShown) LogMessages(logger, snackbar, ofLog = true)
    Box(
        Modifier.fillMaxSize()
            .safeDrawingPadding()
            .padding(bottom = if (isOverTabs) BottomBarHeight else 0.dp),
        contentAlignment = Alignment.BottomCenter,
    ) {
        SnackbarHost(snackbar)
    }
}

/**
 * The time once the core has begun its day; null until then. At 4:00 the old day stays until the
 * new one has begun, so that no screen reads targets that are about to change.
 */
@Composable
private fun Core.timeOfBegunDay(): LocalDateTime? {
    val now = currentTime()
    var shown by remember { mutableStateOf<LocalDateTime?>(null) }
    var begun by remember { mutableStateOf<LocalDate?>(null) }
    LaunchedEffect(now) {
        try {
            // The first call loads the core, which is not for the main thread.
            val today = read { dayAt(now) }
            if (begun != today) {
                write { it.beginDay(today) }
                begun = today
            }
        } catch (e: BridgeException) {
            ensureActive()
            fail(e)
            return@LaunchedEffect
        }
        ensureActive()
        shown = now
    }
    return shown
}

/** The time, read every minute and whenever the clock is set, so a new day shows at once. */
@Composable
private fun currentTime(): LocalDateTime {
    val context = LocalContext.current
    var now by remember { mutableStateOf(LocalDateTime.now()) }
    LifecycleResumeEffect(context) {
        now = LocalDateTime.now()
        val clock =
            object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent) {
                    now = LocalDateTime.now()
                }
            }
        val filter = IntentFilter(Intent.ACTION_TIME_TICK)
        filter.addAction(Intent.ACTION_TIME_CHANGED)
        filter.addAction(Intent.ACTION_TIMEZONE_CHANGED)
        context.registerReceiver(clock, filter)
        onPauseOrDispose { context.unregisterReceiver(clock) }
    }
    return now
}
