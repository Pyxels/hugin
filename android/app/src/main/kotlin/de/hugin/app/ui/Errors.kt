package de.hugin.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanFileProblem
import de.hugin.bridge.PlanNumber

/** Why a write was refused, in the words of the form that shows it. */
@Composable
fun BridgeException.text(): String =
    when (this) {
        is BridgeException.Gone -> stringResource(R.string.gone)
        is BridgeException.WeightOutOfRange -> stringResource(R.string.weight_out_of_range)
        is BridgeException.WeightDayTaken -> stringResource(R.string.weight_day_taken, kg)
        is BridgeException.FutureDay -> stringResource(R.string.future_day)
        is BridgeException.HabitNameMissing -> stringResource(R.string.habit_name_missing)
        is BridgeException.HabitUnitMissing -> stringResource(R.string.habit_unit_missing)
        is BridgeException.HabitNoWeekday -> stringResource(R.string.habit_no_weekday)
        is BridgeException.HabitNumberOutOfRange ->
            stringResource(R.string.habit_out_of_range, low.toInt(), high.toInt())
        is BridgeException.HabitScheduleOutOfRange ->
            stringResource(R.string.habit_out_of_range, low.toInt(), high.toInt())
        is BridgeException.TargetWithoutWeight -> stringResource(R.string.target_without_weight)
        is BridgeException.TargetWithoutExpenditure ->
            stringResource(R.string.target_without_expenditure)
        is BridgeException.ExpenditureOutOfRange ->
            stringResource(R.string.expenditure_out_of_range, low, high)
        is BridgeException.UnknownFood -> stringResource(R.string.food_unknown)
        is BridgeException.FoodNameMissing -> stringResource(R.string.food_name_missing)
        is BridgeException.FoodValueOutOfRange ->
            stringResource(R.string.food_value_out_of_range, kcal, grams)
        is BridgeException.PortionNameTaken -> stringResource(R.string.food_portion_name_taken)
        is BridgeException.TagNameTaken -> stringResource(R.string.tag_name_taken)
        is BridgeException.RecipeNoIngredients -> stringResource(R.string.recipe_no_ingredients)
        is BridgeException.RecipeInside -> stringResource(R.string.recipe_inside)
        is BridgeException.AmountOutOfRange -> stringResource(R.string.food_amount_out_of_range)
        is BridgeException.BarcodeInvalid -> stringResource(R.string.barcode_invalid)
        is BridgeException.ProductsOffline -> stringResource(R.string.products_offline)
        is BridgeException.ProductsTooManyRequests ->
            stringResource(R.string.products_too_many_requests)
        is BridgeException.ProductsNotAnswering -> stringResource(R.string.products_not_answering)
        is BridgeException.NoSpace -> stringResource(R.string.no_space)
        is BridgeException.DataDamaged -> stringResource(R.string.export_data_damaged)
        is BridgeException.ExportNotWritten -> stringResource(R.string.export_not_written)
        is BridgeException.ImportPasswordNeeded,
        is BridgeException.ImportWrongPassword -> stringResource(R.string.import_wrong_password)
        is BridgeException.ImportDamaged -> stringResource(R.string.import_damaged)
        is BridgeException.ImportForeign -> stringResource(R.string.import_foreign)
        is BridgeException.ImportNewer -> stringResource(R.string.import_newer)
        is BridgeException.NothingToUndo -> stringResource(R.string.import_nothing_to_undo)
        is BridgeException.GarminBusy -> stringResource(R.string.garmin_busy)
        is BridgeException.GarminOffline -> stringResource(R.string.garmin_offline)
        is BridgeException.GarminKeyRejected -> stringResource(R.string.garmin_key_rejected)
        is BridgeException.GarminNotAnswering -> stringResource(R.string.garmin_not_answering)
        is BridgeException.GarminTooManyRequests ->
            stringResource(R.string.garmin_too_many_requests, dayAndTime(until))
        is BridgeException.ClaudeOffline -> stringResource(R.string.claude_offline)
        is BridgeException.ClaudeKeyRejected -> stringResource(R.string.claude_key_rejected)
        is BridgeException.ClaudeNoCredit -> stringResource(R.string.claude_no_credit)
        is BridgeException.ClaudeTooManyRequests ->
            stringResource(R.string.claude_too_many_requests)
        is BridgeException.ClaudeModelUnavailable ->
            stringResource(R.string.claude_model_unavailable)
        is BridgeException.ClaudeRetentionNeeded -> stringResource(R.string.claude_retention_needed)
        is BridgeException.ClaudeNotAnswering -> stringResource(R.string.claude_not_answering)
        is BridgeException.ClaudeUnusable -> stringResource(R.string.claude_unusable)
        is BridgeException.ClaudeNotAgreed -> stringResource(R.string.claude_not_agreed)
        is BridgeException.ClaudeNothingFound -> stringResource(R.string.label_not_found)
        is BridgeException.CoachRefused -> stringResource(R.string.coach_refused)
        is BridgeException.CoachCutOff -> stringResource(R.string.coach_cut_off)
        is BridgeException.CoachQuestionEmpty -> stringResource(R.string.coach_question_empty)
        is BridgeException.CoachConversationDeleted ->
            stringResource(R.string.coach_conversation_deleted)
        is BridgeException.CoachAboutTooLong ->
            stringResource(R.string.coach_about_too_long, high.toInt())
        is BridgeException.CoachProposalOutdated -> stringResource(R.string.coach_proposal_outdated)
        is BridgeException.CoachCardOutdated -> stringResource(R.string.coach_card_outdated)
        is BridgeException.CoachCardChanged -> stringResource(R.string.coach_card_changed)
        is BridgeException.PlanDayOutside -> stringResource(R.string.plan_day_outside)
        is BridgeException.PlanEntryDeleted -> stringResource(R.string.plan_entry_deleted)
        is BridgeException.PlanDateNameMissing -> stringResource(R.string.plan_date_name_missing)
        is BridgeException.PlanTypicalWeekNameMissing ->
            stringResource(R.string.plan_typical_week_name_missing)
        is BridgeException.PlanSeveralLongWorkouts ->
            stringResource(R.string.plan_several_long_workouts)
        is BridgeException.PlanDateReversed -> stringResource(R.string.plan_date_reversed)
        is BridgeException.PlanNumberInvalid -> stringResource(R.string.plan_number_invalid)
        is BridgeException.PlanNumberOutOfRange ->
            stringResource(
                when (number) {
                    PlanNumber.WEEK_MINUTES -> R.string.plan_hours_out_of_range
                    PlanNumber.WORKOUT_MINUTES -> R.string.plan_minutes_out_of_range
                    PlanNumber.WEEK_LONGEST,
                    PlanNumber.WEEK_DISTANCE,
                    PlanNumber.WORKOUT_DISTANCE -> R.string.plan_distance_out_of_range
                    PlanNumber.WEEK_CLIMB,
                    PlanNumber.WORKOUT_CLIMB -> R.string.plan_climb_out_of_range
                },
                high.toInt(),
            )
        is BridgeException.PlanInclineOutOfRange ->
            stringResource(R.string.plan_incline_out_of_range, high.toInt())
        is BridgeException.PlanFileInvalid ->
            stringResource(R.string.plan_file_invalid, place, problem.text())
        is BridgeException.Store -> stringResource(R.string.write_failed, v1)
    }

@Composable
private fun PlanFileProblem.text(): String =
    when (this) {
        is PlanFileProblem.NotJson -> stringResource(R.string.plan_file_not_json)
        is PlanFileProblem.Missing -> stringResource(R.string.plan_file_missing)
        is PlanFileProblem.NotUnderstood -> stringResource(R.string.plan_file_not_understood)
        is PlanFileProblem.NotMonday -> stringResource(R.string.plan_file_not_monday)
        is PlanFileProblem.OutOfRange ->
            stringResource(R.string.plan_file_out_of_range, high.toInt())
        is PlanFileProblem.Unknown -> stringResource(R.string.plan_file_unknown)
        is PlanFileProblem.Repeated -> stringResource(R.string.plan_file_repeated)
        is PlanFileProblem.OnRest -> stringResource(R.string.plan_file_on_rest)
        is PlanFileProblem.OutsideWeeks -> stringResource(R.string.plan_file_outside_weeks)
        is PlanFileProblem.EndsBeforeStart -> stringResource(R.string.plan_file_ends_before_start)
    }
