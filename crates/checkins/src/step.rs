//! The questions of a check-in, one step each.

use crate::{CheckIn, Part};

/// In the order they are asked.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum Step {
    /// How you feel or how the day was, 1 to 5. The only one that must be answered.
    Rating,
    /// How much it hurts. Only asked on the user's own word that something does.
    Pain,
    Place,
    Weight,
    /// Which of the habits to avoid happened.
    Avoid,
    /// The tags and the note.
    Notes,
    /// The habits, the plate and the meals still open.
    Open,
}

impl Step {
    const ALL: [Self; 7] = [
        Self::Rating,
        Self::Pain,
        Self::Place,
        Self::Weight,
        Self::Avoid,
        Self::Notes,
        Self::Open,
    ];

    /// How it is stored.
    fn name(self) -> &'static str {
        match self {
            Self::Rating => "rating",
            Self::Pain => "pain",
            Self::Place => "place",
            Self::Weight => "weight",
            Self::Avoid => "avoid",
            Self::Notes => "notes",
            Self::Open => "open",
        }
    }

    pub(crate) fn write(steps: &[Self]) -> String {
        let names: Vec<_> = steps.iter().map(|step| step.name()).collect();
        names.join(" ")
    }

    pub(crate) fn read(names: &str) -> Vec<Self> {
        let named = |name| Self::ALL.into_iter().find(|step| step.name() == name);
        names.split(' ').filter_map(named).collect()
    }
}

/// What other modules know about the day.
#[derive(Debug, Clone, Copy, Default)]
pub struct Todo {
    pub weight_missing: bool,
    /// Whether a due habit is not done, a main meal has no entry or foods wait on the plate.
    pub anything_open: bool,
    /// Whether there is a habit to avoid.
    pub anything_to_avoid: bool,
}

/// The steps that apply, in order. `visited` are those a sheet has shown, the present one last. One
/// that was passed or visited stays, so that Back can return to it and the progress keeps its
/// length, but for the habits to avoid once there are none: it would be empty.
pub fn steps(part: Part, check_in: Option<&CheckIn>, todo: Todo, visited: &[Step]) -> Vec<Step> {
    let was_there =
        |step| visited.contains(&step) || check_in.is_some_and(|c| c.passed.contains(&step));
    let hurts = check_in.is_some_and(CheckIn::hurts);
    let hurts = hurts || visited.last() == Some(&Step::Pain);
    let is_rated = check_in.is_some_and(|check_in| check_in.rating.is_some());
    let all: &[Step] = match part {
        Part::Morning if hurts && !is_rated => {
            &[Step::Pain, Step::Place, Step::Rating, Step::Weight]
        }
        Part::Morning => &[Step::Rating, Step::Pain, Step::Place, Step::Weight],
        Part::Evening => &[Step::Rating, Step::Avoid, Step::Notes, Step::Open],
    };
    let applies = |step: &Step| match step {
        Step::Pain | Step::Place => hurts,
        Step::Weight => todo.weight_missing || was_there(Step::Weight),
        Step::Avoid => todo.anything_to_avoid,
        Step::Open => todo.anything_open || was_there(Step::Open),
        Step::Rating | Step::Notes => true,
    };
    all.iter().copied().filter(applies).collect()
}

/// Where a check-in goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Next {
    Ask(Step),
    /// Nothing is left to ask.
    Finish,
    /// It is finished already and shows its result.
    Result,
}

impl Next {
    fn of(step: Option<Step>) -> Self {
        step.map_or(Self::Finish, Self::Ask)
    }
}

/// Where a check-in goes on when it is opened. An evening has no result, so a finished one begins
/// again.
pub fn open_at(part: Part, steps: &[Step], check_in: Option<&CheckIn>) -> Next {
    match part {
        _ if !check_in.is_some_and(|check_in| check_in.finished) => {
            Next::of(next_open(steps, check_in))
        }
        Part::Morning => Next::Result,
        Part::Evening => Next::Ask(Step::Rating),
    }
}

/// What follows `step`, whether it is answered or not: Back may have led there. The step itself may
/// no longer apply. Only the pain and its place are not asked again after the rating, whose screen
/// leads to them.
pub fn after(steps: &[Step], check_in: Option<&CheckIn>, step: Step) -> Next {
    let is_rated = check_in.is_some_and(|check_in| check_in.rating.is_some());
    if !is_rated && !(step == Step::Pain && steps.contains(&Step::Place)) {
        return Next::Ask(Step::Rating);
    }
    let follows = |other: &Step| {
        let is_told = matches!(other, Step::Pain | Step::Place)
            && check_in.is_some_and(|check_in| is_settled(check_in, *other));
        *other > step && !(step == Step::Rating && is_told)
    };
    Next::of(steps.iter().copied().find(follows))
}

/// The first of `steps` neither answered nor passed. None when the check-in can be finished.
fn next_open(steps: &[Step], check_in: Option<&CheckIn>) -> Option<Step> {
    let Some(check_in) = check_in else {
        return Some(Step::Rating);
    };
    let is_open = |step: &Step| !is_settled(check_in, *step);
    steps.iter().copied().find(is_open)
}

fn is_settled(check_in: &CheckIn, step: Step) -> bool {
    match step {
        Step::Rating => check_in.rating.is_some(),
        Step::Pain => true,
        Step::Place if check_in.place.is_some() => true,
        step => check_in.passed.contains(&step),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, hurting, rated, store};
    use crate::{Pain, check_in, finish, pass, set_place};
    use hugin_store::Store;

    const MISSING: Todo = Todo {
        weight_missing: true,
        anything_open: true,
        anything_to_avoid: true,
    };
    const NOTHING: Todo = Todo {
        weight_missing: false,
        anything_open: false,
        anything_to_avoid: false,
    };

    fn next(store: &Store, part: Part, todo: Todo) -> Option<Step> {
        let check_in = check_in(store, TODAY, part).unwrap();
        let steps = steps(part, check_in.as_ref(), todo, &[]);
        next_open(&steps, check_in.as_ref())
    }

    fn morning(store: &Store) -> Option<CheckIn> {
        check_in(store, TODAY, Part::Morning).unwrap()
    }

    #[test]
    fn a_morning_without_pain_and_with_a_weight_takes_one_answer() {
        let store = store();
        let next = |todo| next(&store, Part::Morning, todo);
        assert_eq!(next(NOTHING), Some(Step::Rating));
        rated(&store, TODAY, Part::Morning, 4);
        assert_eq!(next(NOTHING), None);
        assert_eq!(next(MISSING), Some(Step::Weight));
    }

    #[test]
    fn a_change_of_the_pain_opens_or_drops_the_place() {
        let store = store();
        let next = || next(&store, Part::Morning, MISSING);
        rated(&store, TODAY, Part::Morning, 2);
        hurting(&store, TODAY, Pain::Minor);
        assert_eq!(next(), Some(Step::Place));
        pass(&store, 1, TODAY, Part::Morning, Step::Place).unwrap();
        assert_eq!(next(), Some(Step::Weight));
        pass(&store, 1, TODAY, Part::Morning, Step::Weight).unwrap();
        assert_eq!(next(), None);

        // Going back.
        hurting(&store, TODAY, Pain::None);
        assert_eq!(next(), None);
        hurting(&store, TODAY, Pain::Noticeable);
        assert_eq!(next(), Some(Step::Place));
        set_place(&store, 1, TODAY, "Knee").unwrap();
        // A place stays with another pain, but not without any.
        hurting(&store, TODAY, Pain::Minor);
        assert_eq!(next(), None);
        hurting(&store, TODAY, Pain::None);
        assert_eq!(morning(&store).unwrap().place, None);
        set_place(&store, 1, TODAY, "Knee").unwrap();
        assert_eq!(morning(&store).unwrap().place, None);
    }

    #[test]
    fn pain_told_first_leads_over_its_place_to_the_rating() {
        let store = store();
        let of = |shown: &[Step]| steps(Part::Morning, morning(&store).as_ref(), MISSING, shown);
        let follows = |step| after(&of(&[]), morning(&store).as_ref(), step);
        let hurts_first = [Step::Pain, Step::Place, Step::Rating, Step::Weight];
        // The count is right before the pain has its answer.
        assert_eq!(of(&[Step::Pain]), hurts_first);
        hurting(&store, TODAY, Pain::Minor);
        assert_eq!(of(&[]), hurts_first);
        assert_eq!(follows(Step::Pain), Next::Ask(Step::Place));
        // Left here, the check-in is not over.
        pass(&store, 1, TODAY, Part::Morning, Step::Place).unwrap();
        assert_eq!(next(&store, Part::Morning, NOTHING), Some(Step::Rating));
        assert_eq!(follows(Step::Place), Next::Ask(Step::Rating));
        rated(&store, TODAY, Part::Morning, 2);
        assert_eq!(follows(Step::Rating), Next::Ask(Step::Weight));
        assert_eq!(
            of(&[]),
            [Step::Rating, Step::Pain, Step::Place, Step::Weight]
        );
    }

    #[test]
    fn pain_told_first_and_taken_back_leads_to_the_rating() {
        let store = store();
        hurting(&store, TODAY, Pain::Minor);
        hurting(&store, TODAY, Pain::None);
        let morning = morning(&store);
        let steps = steps(Part::Morning, morning.as_ref(), NOTHING, &[]);
        assert_eq!(
            after(&steps, morning.as_ref(), Step::Pain),
            Next::Ask(Step::Rating)
        );
    }

    #[test]
    fn an_evening_goes_on_after_what_was_skipped() {
        let store = store();
        rated(&store, TODAY, Part::Evening, 3);
        for step in [Step::Avoid, Step::Notes] {
            assert_eq!(next(&store, Part::Evening, MISSING), Some(step));
            pass(&store, 1, TODAY, Part::Evening, step).unwrap();
        }
        assert_eq!(next(&store, Part::Evening, MISSING), Some(Step::Open));
        assert_eq!(next(&store, Part::Evening, NOTHING), None);
        let evening = check_in(&store, TODAY, Part::Evening).unwrap();
        let of = |shown: &[Step]| steps(Part::Evening, evening.as_ref(), NOTHING, shown);
        assert_eq!(of(&[]), [Step::Rating, Step::Notes]);
        // The last habit to avoid went while it was asked about.
        let next = after(&of(&[]), evening.as_ref(), Step::Avoid);
        assert_eq!(next, Next::Ask(Step::Notes));

        // What was open when the sheet opened stays a step when it is done.
        let shown = [Step::Rating, Step::Notes, Step::Open];
        assert_eq!(of(&shown), shown);
        pass(&store, 1, TODAY, Part::Evening, Step::Open).unwrap();
        let evening = check_in(&store, TODAY, Part::Evening).unwrap();
        let steps = steps(Part::Evening, evening.as_ref(), NOTHING, &[]);
        assert_eq!(steps, shown);
    }

    #[test]
    fn an_answer_leads_to_the_step_after_it_whether_that_is_answered_or_not() {
        let store = store();
        rated(&store, TODAY, Part::Morning, 2);
        hurting(&store, TODAY, Pain::Minor);
        let of = |step, todo| {
            let morning = morning(&store);
            let steps = steps(Part::Morning, morning.as_ref(), todo, &[]);
            after(&steps, morning.as_ref(), step)
        };
        assert_eq!(of(Step::Rating, NOTHING), Next::Ask(Step::Place));
        set_place(&store, 1, TODAY, "Knee").unwrap();
        assert_eq!(of(Step::Rating, NOTHING), Next::Finish);
        assert_eq!(of(Step::Pain, NOTHING), Next::Ask(Step::Place));
        assert_eq!(of(Step::Place, NOTHING), Next::Finish);
        assert_eq!(of(Step::Place, MISSING), Next::Ask(Step::Weight));
    }

    #[test]
    fn a_finished_morning_opens_at_its_result_and_an_evening_begins_again() {
        let store = store();
        let open = |part| {
            let check_in = check_in(&store, TODAY, part).unwrap();
            // Something new to do does not reopen it.
            let steps = steps(part, check_in.as_ref(), MISSING, &[]);
            open_at(part, &steps, check_in.as_ref())
        };
        for (part, second, finished) in [
            (Part::Morning, Step::Weight, Next::Result),
            (Part::Evening, Step::Avoid, Next::Ask(Step::Rating)),
        ] {
            assert_eq!(open(part), Next::Ask(Step::Rating));
            rated(&store, TODAY, part, 4);
            assert_eq!(open(part), Next::Ask(second));
            finish(&store, 1, TODAY, part).unwrap();
            assert_eq!(open(part), finished);
        }
    }
}
