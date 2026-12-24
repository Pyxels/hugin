//! The questions of a check-in, one step each.

use crate::{CheckIn, Part};

/// In the order they are asked.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum Step {
    /// How you feel or how the day was, 1 to 5. The only one that must be answered.
    Rating,
    Pain,
    Place,
    Weight,
    Tags,
    /// Which of the habits to avoid happened.
    Avoid,
    Note,
    /// The habits, the plate and the meals still open.
    Open,
}

impl Step {
    const ALL: [Self; 8] = [
        Self::Rating,
        Self::Pain,
        Self::Place,
        Self::Weight,
        Self::Tags,
        Self::Avoid,
        Self::Note,
        Self::Open,
    ];

    /// How it is stored.
    fn name(self) -> &'static str {
        match self {
            Self::Rating => "rating",
            Self::Pain => "pain",
            Self::Place => "place",
            Self::Weight => "weight",
            Self::Tags => "tags",
            Self::Avoid => "avoid",
            Self::Note => "note",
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

/// The steps that apply, in order. One that was passed stays, so that Back can return to it, but
/// for the habits to avoid once there are none: it would be empty.
pub fn steps(part: Part, check_in: Option<&CheckIn>, todo: Todo) -> Vec<Step> {
    let passed = |step| check_in.is_some_and(|c| c.passed.contains(&step));
    let hurts = check_in.is_some_and(CheckIn::hurts);
    let all: &[Step] = match part {
        Part::Morning => &[Step::Rating, Step::Pain, Step::Place, Step::Weight],
        Part::Evening => &[
            Step::Rating,
            Step::Tags,
            Step::Avoid,
            Step::Note,
            Step::Open,
        ],
    };
    let applies = |step: &Step| match step {
        Step::Place => hurts,
        Step::Weight => todo.weight_missing || passed(Step::Weight),
        Step::Avoid => todo.anything_to_avoid,
        Step::Open => todo.anything_open || passed(Step::Open),
        Step::Rating | Step::Pain | Step::Tags | Step::Note => true,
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
/// no longer apply.
pub fn after(steps: &[Step], step: Step) -> Next {
    Next::of(steps.iter().copied().find(|other| *other > step))
}

/// The first of `steps` neither answered nor passed. None when the check-in can be finished.
fn next_open(steps: &[Step], check_in: Option<&CheckIn>) -> Option<Step> {
    let Some(check_in) = check_in else {
        return Some(Step::Rating);
    };
    let is_settled = |step: &Step| match step {
        Step::Rating => true,
        Step::Pain if check_in.pain.is_some() => true,
        Step::Place if check_in.place.is_some() => true,
        step => check_in.passed.contains(step),
    };
    steps.iter().copied().find(|step| !is_settled(step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{TODAY, rated, store};
    use crate::{Pain, check_in, finish, pass, set_pain, set_place};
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
        let steps = steps(part, check_in.as_ref(), todo);
        next_open(&steps, check_in.as_ref())
    }

    #[test]
    fn a_morning_without_pain_and_with_a_weight_takes_two_answers() {
        let store = store();
        let next = |todo| next(&store, Part::Morning, todo);
        assert_eq!(next(NOTHING), Some(Step::Rating));
        rated(&store, TODAY, Part::Morning, 4);
        assert_eq!(next(NOTHING), Some(Step::Pain));
        set_pain(&store, 1, TODAY, Pain::None).unwrap();
        assert_eq!(next(NOTHING), None);
        assert_eq!(next(MISSING), Some(Step::Weight));
    }

    #[test]
    fn a_change_of_the_pain_opens_or_drops_the_place() {
        let store = store();
        let next = || next(&store, Part::Morning, MISSING);
        rated(&store, TODAY, Part::Morning, 2);
        set_pain(&store, 1, TODAY, Pain::Minor).unwrap();
        assert_eq!(next(), Some(Step::Place));
        pass(&store, 1, TODAY, Part::Morning, Step::Place).unwrap();
        assert_eq!(next(), Some(Step::Weight));
        pass(&store, 1, TODAY, Part::Morning, Step::Weight).unwrap();
        assert_eq!(next(), None);

        // Going back.
        set_pain(&store, 1, TODAY, Pain::None).unwrap();
        assert_eq!(next(), None);
        set_pain(&store, 1, TODAY, Pain::Noticeable).unwrap();
        assert_eq!(next(), Some(Step::Place));
        set_place(&store, 1, TODAY, "Knee").unwrap();
        // A place stays with another pain, but not without any.
        set_pain(&store, 1, TODAY, Pain::Minor).unwrap();
        assert_eq!(next(), None);
        set_pain(&store, 1, TODAY, Pain::None).unwrap();
        let morning = check_in(&store, TODAY, Part::Morning).unwrap().unwrap();
        assert_eq!(morning.place, None);
        set_place(&store, 1, TODAY, "Knee").unwrap();
        let morning = check_in(&store, TODAY, Part::Morning).unwrap().unwrap();
        assert_eq!(morning.place, None);
    }

    #[test]
    fn an_evening_goes_on_after_what_was_skipped() {
        let store = store();
        rated(&store, TODAY, Part::Evening, 3);
        for step in [Step::Tags, Step::Avoid, Step::Note] {
            assert_eq!(next(&store, Part::Evening, MISSING), Some(step));
            pass(&store, 1, TODAY, Part::Evening, step).unwrap();
        }
        assert_eq!(next(&store, Part::Evening, MISSING), Some(Step::Open));
        assert_eq!(next(&store, Part::Evening, NOTHING), None);
        let evening = steps(Part::Evening, None, NOTHING);
        assert_eq!(evening, [Step::Rating, Step::Tags, Step::Note]);
        // The last habit to avoid went while it was asked about.
        assert_eq!(after(&evening, Step::Avoid), Next::Ask(Step::Note));

        // One that was passed can be returned to when nothing is open any more.
        pass(&store, 1, TODAY, Part::Evening, Step::Open).unwrap();
        let evening = check_in(&store, TODAY, Part::Evening).unwrap();
        let steps = steps(Part::Evening, evening.as_ref(), NOTHING);
        assert_eq!(steps.last(), Some(&Step::Open));
    }

    #[test]
    fn an_answer_leads_to_the_step_after_it_whether_that_is_answered_or_not() {
        let store = store();
        rated(&store, TODAY, Part::Morning, 2);
        set_pain(&store, 1, TODAY, Pain::Minor).unwrap();
        set_place(&store, 1, TODAY, "Knee").unwrap();
        let morning = check_in(&store, TODAY, Part::Morning).unwrap();
        let of = |todo| steps(Part::Morning, morning.as_ref(), todo);
        assert_eq!(after(&of(NOTHING), Step::Rating), Next::Ask(Step::Pain));
        assert_eq!(after(&of(NOTHING), Step::Pain), Next::Ask(Step::Place));
        assert_eq!(after(&of(NOTHING), Step::Place), Next::Finish);
        assert_eq!(after(&of(MISSING), Step::Place), Next::Ask(Step::Weight));
    }

    #[test]
    fn a_finished_morning_opens_at_its_result_and_an_evening_begins_again() {
        let store = store();
        let open = |part| {
            let check_in = check_in(&store, TODAY, part).unwrap();
            // Something new to do does not reopen it.
            let steps = steps(part, check_in.as_ref(), MISSING);
            open_at(part, &steps, check_in.as_ref())
        };
        for (part, second, finished) in [
            (Part::Morning, Step::Pain, Next::Result),
            (Part::Evening, Step::Tags, Next::Ask(Step::Rating)),
        ] {
            assert_eq!(open(part), Next::Ask(Step::Rating));
            rated(&store, TODAY, part, 4);
            assert_eq!(open(part), Next::Ask(second));
            finish(&store, 1, TODAY, part).unwrap();
            assert_eq!(open(part), finished);
        }
    }
}
